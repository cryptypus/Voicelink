import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { PermissionsAndroid, Platform } from 'react-native';
import AsyncStorage from '@react-native-async-storage/async-storage';
import * as SecureStore from 'expo-secure-store';
import * as Linking from 'expo-linking';
import VoiceLinkNative, {
  isNativeEngineAvailable,
  type BannerEvent,
  type DiscoveredPeer,
  type LocalNetworkInfo,
  type P2pSnapshotEvent,
  type StreamSnapshotEvent,
} from '../../modules/voicelink-native';
import {
  DEFAULT_CONFIG,
  PRESETS,
  type AppConfig,
  type LogEntry,
  type VoicePresetId,
} from '../types/voicelink';
import { parseInviteLink } from '../utils/invite';

const STORAGE_CONFIG_KEY = 'voicelink.config.v1';
const SECURE_PASSWORD_KEY = 'voicelink.passphrase';
const SECURE_P2P_PASS_KEY = 'voicelink.p2p.passphrase';

const INITIAL_STREAM: StreamSnapshotEvent = {
  state: 'disconnected',
  packetsSent: 0,
  packetsReceived: 0,
  packetsLost: 0,
  replayRejected: 0,
  authFailures: 0,
  underruns: 0,
  overflowDrops: 0,
  rttMs: 0,
  bitrateKbps: 0,
  latencyMs: 0,
  jitterFillPackets: 0,
  jitterTargetPackets: 3,
  inRms: 0,
  inPeak: 0,
  inClip: false,
  txRms: 0,
  txPeak: 0,
  txClip: false,
  outRms: 0,
  outPeak: 0,
  outClip: false,
  compGrDb: 0,
  gateOpen: true,
  scope: new Array(96).fill(0),
};

const INITIAL_P2P: P2pSnapshotEvent = {
  state: 'idle',
  peerName: 'Peer',
  peerMuted: false,
  peerDeafened: false,
  peerPttMode: false,
  peerSpeaking: false,
  localSpeaking: false,
  localVu: 0,
  peerVu: 0,
  rttMs: 0,
  packetsSent: 0,
  packetsReceived: 0,
  packetsLost: 0,
  underruns: 0,
  connectedSeconds: 0,
};

interface VoiceLinkContextValue {
  config: AppConfig;
  password: string;
  p2pPassphrase: string;
  muted: boolean;
  inputMuted: boolean;
  outputMuted: boolean;
  p2pMuted: boolean;
  p2pDeafened: boolean;
  micTesting: boolean;
  micLoopback: boolean;
  stream: StreamSnapshotEvent;
  p2p: P2pSnapshotEvent;
  banner: BannerEvent | null;
  logs: LogEntry[];
  peers: DiscoveredPeer[];
  localNet: LocalNetworkInfo;
  nativeAvailable: boolean;

  updateConfig: (patch: Partial<AppConfig>) => void;
  updateP2pConfig: (patch: Partial<AppConfig['p2p']>) => void;
  applyPreset: (preset: Exclude<VoicePresetId, 'custom'>) => void;
  setPassword: (pw: string) => void;
  setP2pPassphrase: (pw: string) => void;
  toggleMute: () => void;
  toggleInputMute: () => void;
  toggleOutputMute: () => void;
  setPttPressed: (pressed: boolean) => void;
  startStream: () => Promise<void>;
  stopStream: () => Promise<void>;
  playTestPing: () => Promise<void>;

  startP2pCall: () => Promise<void>;
  stopP2pCall: () => Promise<void>;
  toggleP2pMute: () => void;
  toggleP2pDeafen: () => void;
  toggleMicTest: () => Promise<void>;
  toggleMicLoopback: () => void;
  clearBanner: () => void;
  clearLogs: () => void;
  refreshLocalNet: () => Promise<void>;
}

const VoiceLinkContext = createContext<VoiceLinkContextValue | null>(null);

function nowLabel(): string {
  const d = new Date();
  return d.toTimeString().slice(0, 8);
}

async function ensureMicPermission(): Promise<boolean> {
  if (Platform.OS !== 'android') return true;
  try {
    const perms = [PermissionsAndroid.PERMISSIONS.RECORD_AUDIO];
    if (Platform.Version >= 33) {
      perms.push(PermissionsAndroid.PERMISSIONS.POST_NOTIFICATIONS);
    }
    const res = await PermissionsAndroid.requestMultiple(perms);
    return res[PermissionsAndroid.PERMISSIONS.RECORD_AUDIO] === PermissionsAndroid.RESULTS.GRANTED;
  } catch {
    return false;
  }
}

export const VoiceLinkProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [password, setPasswordState] = useState('');
  const [p2pPassphrase, setP2pPassphraseState] = useState('');
  const [muted, setMuted] = useState(false);
  const [inputMuted, setInputMuted] = useState(false);
  const [outputMuted, setOutputMuted] = useState(false);
  const [p2pMuted, setP2pMuted] = useState(false);
  const [p2pDeafened, setP2pDeafened] = useState(false);
  const prevMuteBeforeDeafen = useRef(false);
  const [micTesting, setMicTesting] = useState(false);
  const [micLoopback, setMicLoopback] = useState(false);

  const [stream, setStream] = useState<StreamSnapshotEvent>(INITIAL_STREAM);
  const [p2p, setP2p] = useState<P2pSnapshotEvent>(INITIAL_P2P);
  const [banner, setBanner] = useState<BannerEvent | null>(
    isNativeEngineAvailable
      ? null
      : {
          scope: 'stream',
          level: 'warning',
          message:
            'Running in UI preview mode (Expo Go). Build an Android Dev Client (npx expo run:android or EAS Build) to enable live encrypted UDP & audio.',
        }
  );
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [peers, setPeers] = useState<DiscoveredPeer[]>([]);
  const [localNet, setLocalNet] = useState<LocalNetworkInfo>({ ipv4: [], ipv6: [] });

  const pushLog = useCallback((level: BannerEvent['level'], message: string) => {
    setLogs((prev) => [
      { id: `${Date.now()}-${Math.random()}`, timestamp: nowLabel(), level, message },
      ...prev.slice(0, 79),
    ]);
  }, []);

  const showBanner = useCallback(
    (scope: BannerEvent['scope'], level: BannerEvent['level'], message: string) => {
      setBanner({ scope, level, message });
      pushLog(level, message);
    },
    [pushLog]
  );

  // Load persisted config & optional SecureStore passphrases
  useEffect(() => {
    (async () => {
      try {
        const raw = await AsyncStorage.getItem(STORAGE_CONFIG_KEY);
        if (raw) {
          const parsed = JSON.parse(raw);
          setConfig((prev) => ({
            ...prev,
            ...parsed,
            p2p: { ...prev.p2p, ...(parsed.p2p || {}) },
          }));
        }
        const savedPw = await SecureStore.getItemAsync(SECURE_PASSWORD_KEY);
        if (savedPw) setPasswordState(savedPw);
        const savedP2p = await SecureStore.getItemAsync(SECURE_P2P_PASS_KEY);
        if (savedP2p) setP2pPassphraseState(savedP2p);
      } catch {
        // Ignore storage errors gracefully
      }
    })();
  }, []);

  // Persist config
  useEffect(() => {
    AsyncStorage.setItem(STORAGE_CONFIG_KEY, JSON.stringify(config)).catch(() => {});
  }, [config]);

  // Subscribe to native events & LAN discovery
  const refreshLocalNet = useCallback(async () => {
    const info = await VoiceLinkNative.getLocalNetworkInfo();
    setLocalNet(info);
  }, []);

  useEffect(() => {
    const s1 = VoiceLinkNative.onStreamSnapshot((ev) => setStream(ev));
    const s2 = VoiceLinkNative.onP2pSnapshot((ev) => setP2p(ev));
    const s3 = VoiceLinkNative.onBanner((ev) => {
      setBanner(ev);
      pushLog(ev.level, ev.message);
    });
    const s4 = VoiceLinkNative.onPeersUpdated((ev) => setPeers(ev.peers));

    refreshLocalNet();
    if (isNativeEngineAvailable && config.lanDiscoveryEnabled) {
      VoiceLinkNative.startLanDiscovery().catch(() => {});
    }

    return () => {
      s1.remove();
      s2.remove();
      s3.remove();
      s4.remove();
      VoiceLinkNative.stopLanDiscovery().catch(() => {});
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Handle incoming `voicelink://host:port` deep links
  useEffect(() => {
    const handleUrl = (url: string | null) => {
      if (!url || !url.toLowerCase().startsWith('voicelink://')) return;
      const parsed = parseInviteLink(url);
      if ('error' in parsed) {
        showBanner('p2p', 'error', parsed.error);
        return;
      }
      setConfig((prev) => ({
        ...prev,
        uiTab: 'p2p',
        p2p: {
          ...prev.p2p,
          role: 'join',
          targetHost: parsed.host,
          port: parsed.port ?? prev.p2p.port,
        },
      }));
      showBanner('p2p', 'info', `Loaded invite for ${parsed.host}:${parsed.port ?? 48001}. Enter the Room Secret Code to join.`);
    };
    Linking.getInitialURL().then(handleUrl).catch(() => {});
    const sub = Linking.addEventListener('url', (e) => handleUrl(e.url));
    return () => sub.remove();
  }, [showBanner]);

  const syncDspToNative = useCallback((cfg: AppConfig, m: boolean, im: boolean, om: boolean) => {
    VoiceLinkNative.updateDsp({
      hpfEnabled: cfg.hpfEnabled,
      hpfCutoffHz: cfg.hpfCutoffHz,
      gateEnabled: cfg.gateEnabled,
      gateThresholdDb: cfg.gateThresholdDb,
      gateReleaseMs: cfg.gateReleaseMs,
      eqEnabled: cfg.eqEnabled,
      eqLowDb: cfg.eqLowDb,
      eqMidDb: cfg.eqMidDb,
      eqHighDb: cfg.eqHighDb,
      compEnabled: cfg.compEnabled,
      compThresholdDb: cfg.compThresholdDb,
      compRatio: cfg.compRatio,
      compMakeupDb: cfg.compMakeupDb,
      limiterEnabled: cfg.limiterEnabled,
      inputGain: cfg.inputGain,
      txGain: cfg.txGain,
      outputGain: cfg.outputGain,
      muted: m,
      inputMuted: im,
      outputMuted: om,
      pttEnabled: cfg.pttEnabled,
      monitorEnabled: cfg.monitorEnabled,
    });
  }, []);

  const updateConfig = useCallback(
    (patch: Partial<AppConfig>) => {
      setConfig((prev) => {
        const next: AppConfig = { ...prev, ...patch };
        syncDspToNative(next, muted, inputMuted, outputMuted);
        if (patch.rememberPassword === false) {
          SecureStore.deleteItemAsync(SECURE_PASSWORD_KEY).catch(() => {});
        } else if (patch.rememberPassword === true && password) {
          SecureStore.setItemAsync(SECURE_PASSWORD_KEY, password).catch(() => {});
        }
        return next;
      });
    },
    [muted, inputMuted, outputMuted, password, syncDspToNative]
  );

  const updateP2pConfig = useCallback((patch: Partial<AppConfig['p2p']>) => {
    setConfig((prev) => {
      const nextP2p = { ...prev.p2p, ...patch };
      VoiceLinkNative.updateP2pLive({
        pttMode: nextP2p.pttMode,
        pttReleaseMs: nextP2p.pttReleaseMs,
        vadAuto: nextP2p.vadAuto,
        vadThresholdDb: nextP2p.vadThresholdDb,
        hpfEnabled: nextP2p.hpfEnabled,
        gateEnabled: nextP2p.gateEnabled,
        agcLimiterEnabled: nextP2p.agcLimiterEnabled,
        callSoundsEnabled: nextP2p.callSoundsEnabled,
        peerVolume: nextP2p.peerVolume,
        speakerphone: nextP2p.speakerphone,
      });
      return { ...prev, p2p: nextP2p };
    });
  }, []);

  const applyPreset = useCallback(
    (preset: Exclude<VoicePresetId, 'custom'>) => {
      const p = PRESETS[preset];
      updateConfig({ ...p.apply, preset });
      pushLog('info', `Applied preset: ${p.label}`);
    },
    [updateConfig, pushLog]
  );

  const setPassword = useCallback(
    (pw: string) => {
      setPasswordState(pw);
      if (config.rememberPassword) {
        SecureStore.setItemAsync(SECURE_PASSWORD_KEY, pw).catch(() => {});
      }
    },
    [config.rememberPassword]
  );

  const setP2pPassphrase = useCallback((pw: string) => {
    setP2pPassphraseState(pw);
    SecureStore.setItemAsync(SECURE_P2P_PASS_KEY, pw).catch(() => {});
  }, []);

  const toggleMute = useCallback(() => {
    setMuted((prev) => {
      const next = !prev;
      VoiceLinkNative.updateDsp({ muted: next });
      return next;
    });
  }, []);

  const toggleInputMute = useCallback(() => {
    setInputMuted((prev) => {
      const next = !prev;
      VoiceLinkNative.updateDsp({ inputMuted: next });
      return next;
    });
  }, []);

  const toggleOutputMute = useCallback(() => {
    setOutputMuted((prev) => {
      const next = !prev;
      VoiceLinkNative.updateDsp({ outputMuted: next });
      return next;
    });
  }, []);

  const setPttPressed = useCallback((pressed: boolean) => {
    VoiceLinkNative.setPttPressed(pressed);
  }, []);

  const startStream = useCallback(async () => {
    // Needed in both modes: the foreground service is of type "microphone".
    const granted = await ensureMicPermission();
    if (!granted) {
      showBanner('stream', 'error', 'Microphone permission is required to start VoiceLink.');
      return;
    }
    syncDspToNative(config, muted, inputMuted, outputMuted);
    try {
      await VoiceLinkNative.startStream({
        mode: config.mode,
        targetHost: config.targetHost,
        port: config.port,
        password,
        ipPreference: config.ipPreference,
        sampleRate: config.sampleRate,
        stereo: config.stereo,
        frameSamples: config.frameSamples,
        codec: config.codec,
        jitterTargetPackets: config.jitterTargetPackets,
        monitorEnabled: config.monitorEnabled,
      });
    } catch (err: any) {
      showBanner('stream', 'error', err?.message ?? String(err));
    }
  }, [config, password, muted, inputMuted, outputMuted, syncDspToNative, showBanner]);

  const stopStream = useCallback(async () => {
    await VoiceLinkNative.stopStream();
  }, []);

  const playTestPing = useCallback(async () => {
    if (!isNativeEngineAvailable) {
      showBanner('stream', 'info', 'Test ping requires the Android Dev Client native build.');
      return;
    }
    const ok = await VoiceLinkNative.playTestPing();
    showBanner(
      'stream',
      ok ? 'success' : 'error',
      ok ? 'Played 48 kHz test chime (C5 → G5).' : 'Could not play test chime on this device.'
    );
  }, [showBanner]);

  const startP2pCall = useCallback(async () => {
    const granted = await ensureMicPermission();
    if (!granted) {
      showBanner('p2p', 'error', 'Microphone permission is required for P2P calls.');
      return;
    }
    if (micTesting) {
      await VoiceLinkNative.stopMicTest();
      setMicTesting(false);
    }
    try {
      await VoiceLinkNative.startP2pCall({
        role: config.p2p.role,
        displayName: config.p2p.displayName || 'Android',
        targetHost: config.p2p.targetHost,
        port: config.p2p.port,
        passphrase: p2pPassphrase,
        ipPreference: config.ipPreference,
        useOpus: false,
        muted: p2pMuted,
        deafened: p2pDeafened,
        pttMode: config.p2p.pttMode,
        pttReleaseMs: config.p2p.pttReleaseMs,
        vadAuto: config.p2p.vadAuto,
        vadThresholdDb: config.p2p.vadThresholdDb,
        hpfEnabled: config.p2p.hpfEnabled,
        gateEnabled: config.p2p.gateEnabled,
        agcLimiterEnabled: config.p2p.agcLimiterEnabled,
        callSoundsEnabled: config.p2p.callSoundsEnabled,
        peerVolume: config.p2p.peerVolume,
      });
      VoiceLinkNative.setSpeakerphone(config.p2p.speakerphone);
    } catch (err: any) {
      showBanner('p2p', 'error', err?.message ?? String(err));
    }
  }, [config.p2p, config.ipPreference, p2pPassphrase, p2pMuted, p2pDeafened, micTesting, showBanner]);

  const stopP2pCall = useCallback(async () => {
    await VoiceLinkNative.stopP2pCall();
  }, []);

  const toggleP2pMute = useCallback(() => {
    setP2pMuted((prev) => {
      const next = !prev;
      VoiceLinkNative.updateP2pLive({ muted: next });
      VoiceLinkNative.playAudioCue(next ? 3 : 4);
      return next;
    });
  }, []);

  const toggleP2pDeafen = useCallback(() => {
    setP2pDeafened((prev) => {
      const next = !prev;
      if (next) {
        prevMuteBeforeDeafen.current = p2pMuted;
        setP2pMuted(true);
        VoiceLinkNative.updateP2pLive({ deafened: true, muted: true });
        VoiceLinkNative.playAudioCue(5);
      } else {
        const restoreMute = prevMuteBeforeDeafen.current;
        setP2pMuted(restoreMute);
        VoiceLinkNative.updateP2pLive({ deafened: false, muted: restoreMute });
        VoiceLinkNative.playAudioCue(6);
      }
      return next;
    });
  }, [p2pMuted]);

  const toggleMicTest = useCallback(async () => {
    if (micTesting) {
      await VoiceLinkNative.stopMicTest();
      setMicTesting(false);
    } else {
      const granted = await ensureMicPermission();
      if (!granted) {
        showBanner('p2p', 'error', 'Microphone permission is required for mic test.');
        return;
      }
      const ok = await VoiceLinkNative.startMicTest(micLoopback);
      setMicTesting(ok);
    }
  }, [micTesting, micLoopback, showBanner]);

  const toggleMicLoopback = useCallback(() => {
    setMicLoopback((prev) => {
      const next = !prev;
      if (micTesting) {
        VoiceLinkNative.startMicTest(next).catch(() => {});
      }
      return next;
    });
  }, [micTesting]);

  const value = useMemo<VoiceLinkContextValue>(
    () => ({
      config,
      password,
      p2pPassphrase,
      muted,
      inputMuted,
      outputMuted,
      p2pMuted,
      p2pDeafened,
      micTesting,
      micLoopback,
      stream,
      p2p,
      banner,
      logs,
      peers,
      localNet,
      nativeAvailable: isNativeEngineAvailable,
      updateConfig,
      updateP2pConfig,
      applyPreset,
      setPassword,
      setP2pPassphrase,
      toggleMute,
      toggleInputMute,
      toggleOutputMute,
      setPttPressed,
      startStream,
      stopStream,
      playTestPing,
      startP2pCall,
      stopP2pCall,
      toggleP2pMute,
      toggleP2pDeafen,
      toggleMicTest,
      toggleMicLoopback,
      clearBanner: () => setBanner(null),
      clearLogs: () => setLogs([]),
      refreshLocalNet,
    }),
    [
      config,
      password,
      p2pPassphrase,
      muted,
      inputMuted,
      outputMuted,
      p2pMuted,
      p2pDeafened,
      micTesting,
      micLoopback,
      stream,
      p2p,
      banner,
      logs,
      peers,
      localNet,
      updateConfig,
      updateP2pConfig,
      applyPreset,
      setPassword,
      setP2pPassphrase,
      toggleMute,
      toggleInputMute,
      toggleOutputMute,
      setPttPressed,
      startStream,
      stopStream,
      playTestPing,
      startP2pCall,
      stopP2pCall,
      toggleP2pMute,
      toggleP2pDeafen,
      toggleMicTest,
      toggleMicLoopback,
      refreshLocalNet,
    ]
  );

  return React.createElement(VoiceLinkContext.Provider, { value }, children);
};

export function useVoiceLink(): VoiceLinkContextValue {
  const ctx = useContext(VoiceLinkContext);
  if (!ctx) throw new Error('useVoiceLink must be used inside VoiceLinkProvider');
  return ctx;
}
