import type { CodecId, IpPreference, P2pRole, StreamMode, BannerLevel } from '../../modules/voicelink-native';
import type { ThemeMode } from '../theme/palette';

export type UiTab = 'simple' | 'studio' | 'p2p';
export type StudioPage = 'mixer' | 'fx' | 'audio' | 'connection' | 'security' | 'diagnostics';
export type VoicePresetId = 'default' | 'broadcast' | 'ultraLowLan' | 'gaming' | 'custom';

export interface AppConfig {
  mode: StreamMode;
  uiTab: UiTab;
  theme: ThemeMode;

  targetHost: string;
  port: number;
  ipPreference: IpPreference;
  lanDiscoveryEnabled: boolean;
  rememberPassword: boolean;

  sampleRate: number;
  stereo: boolean;
  codec: CodecId;
  frameSamples: 128 | 256 | 512;
  jitterTargetPackets: number;
  monitorEnabled: boolean;

  inputGain: number;
  txGain: number;
  outputGain: number;
  pttEnabled: boolean;

  hpfEnabled: boolean;
  hpfCutoffHz: number;
  gateEnabled: boolean;
  gateThresholdDb: number;
  gateReleaseMs: number;
  eqEnabled: boolean;
  eqLowDb: number;
  eqMidDb: number;
  eqHighDb: number;
  compEnabled: boolean;
  compThresholdDb: number;
  compRatio: number;
  compMakeupDb: number;
  limiterEnabled: boolean;

  preset: VoicePresetId;

  p2p: {
    role: P2pRole;
    displayName: string;
    targetHost: string;
    port: number;
    pttMode: boolean;
    pttReleaseMs: number;
    vadAuto: boolean;
    vadThresholdDb: number;
    hpfEnabled: boolean;
    gateEnabled: boolean;
    agcLimiterEnabled: boolean;
    callSoundsEnabled: boolean;
    peerVolume: number;
    speakerphone: boolean;
  };
}

export interface LogEntry {
  id: string;
  timestamp: string;
  level: BannerLevel;
  message: string;
}

export const DEFAULT_CONFIG: AppConfig = {
  mode: 'host',
  uiTab: 'simple',
  theme: 'oled',

  targetHost: '192.168.1.100',
  port: 48000,
  ipPreference: 'auto',
  lanDiscoveryEnabled: true,
  rememberPassword: false,

  sampleRate: 48000,
  stereo: false,
  codec: 'pcm16',
  frameSamples: 256,
  jitterTargetPackets: 3,
  monitorEnabled: false,

  inputGain: 1.0,
  txGain: 1.0,
  outputGain: 1.0,
  pttEnabled: false,

  hpfEnabled: true,
  hpfCutoffHz: 85,
  gateEnabled: false,
  gateThresholdDb: -46,
  gateReleaseMs: 140,
  eqEnabled: false,
  eqLowDb: 0,
  eqMidDb: 0,
  eqHighDb: 0,
  compEnabled: false,
  compThresholdDb: -18,
  compRatio: 3.0,
  compMakeupDb: 2.0,
  limiterEnabled: true,

  preset: 'default',

  p2p: {
    role: 'host',
    displayName: 'Android',
    targetHost: '192.168.1.100',
    port: 48001,
    pttMode: false,
    pttReleaseMs: 150,
    vadAuto: true,
    vadThresholdDb: -40,
    hpfEnabled: true,
    gateEnabled: true,
    agcLimiterEnabled: true,
    callSoundsEnabled: true,
    peerVolume: 1.0,
    speakerphone: true,
  },
};

export const PRESETS: Record<Exclude<VoicePresetId, 'custom'>, { label: string; apply: Partial<AppConfig> }> = {
  default: {
    label: 'Default',
    apply: {
      hpfEnabled: true,
      hpfCutoffHz: 85,
      gateEnabled: false,
      eqEnabled: false,
      eqLowDb: 0,
      eqMidDb: 0,
      eqHighDb: 0,
      compEnabled: false,
      limiterEnabled: true,
      frameSamples: 256,
      jitterTargetPackets: 3,
      codec: 'pcm16',
    },
  },
  broadcast: {
    label: 'Broadcast Voice',
    apply: {
      hpfEnabled: true,
      hpfCutoffHz: 95,
      gateEnabled: true,
      gateThresholdDb: -44,
      gateReleaseMs: 180,
      eqEnabled: true,
      eqLowDb: 2.5,
      eqMidDb: 1.5,
      eqHighDb: 3.0,
      compEnabled: true,
      compThresholdDb: -18,
      compRatio: 3.5,
      compMakeupDb: 3.5,
      limiterEnabled: true,
      frameSamples: 256,
      jitterTargetPackets: 3,
      codec: 'pcm16',
    },
  },
  ultraLowLan: {
    label: 'Ultra-Low LAN',
    apply: {
      hpfEnabled: true,
      hpfCutoffHz: 80,
      gateEnabled: false,
      eqEnabled: false,
      compEnabled: false,
      limiterEnabled: true,
      frameSamples: 128,
      jitterTargetPackets: 2,
      codec: 'pcm16',
    },
  },
  gaming: {
    label: 'Gaming / Chat',
    apply: {
      hpfEnabled: true,
      hpfCutoffHz: 100,
      gateEnabled: true,
      gateThresholdDb: -42,
      gateReleaseMs: 120,
      eqEnabled: true,
      eqLowDb: -1.5,
      eqMidDb: 2.0,
      eqHighDb: 2.5,
      compEnabled: true,
      compThresholdDb: -20,
      compRatio: 4.0,
      compMakeupDb: 3.0,
      limiterEnabled: true,
      frameSamples: 256,
      jitterTargetPackets: 3,
      codec: 'pcm16',
    },
  },
};

export function linearToDb(linear: number): number {
  if (linear <= 0.00001) return -100;
  return 20 * Math.log10(linear);
}

export function formatDb(linear: number): string {
  const db = linearToDb(linear);
  if (db <= -90) return '-∞ dB';
  return `${db >= 0 ? '+' : ''}${db.toFixed(1)} dB`;
}

export function generateRoomCode(): string {
  const words = ['ALPHA', 'DELTA', 'ECHO', 'NOVA', 'ORBIT', 'PULSE', 'SOLAR', 'WAVE'];
  const w = words[Math.floor(Math.random() * words.length)];
  const n = Math.floor(1000 + Math.random() * 9000);
  return `${w}-${n}`;
}
