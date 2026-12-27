import { requireOptionalNativeModule, EventEmitter, type EventSubscription } from 'expo-modules-core';
import type {
  BannerEvent,
  DiscoveredPeer,
  DspParams,
  LocalNetworkInfo,
  P2pLiveUpdate,
  P2pSnapshotEvent,
  P2pStartOptions,
  StreamSnapshotEvent,
  StreamStartOptions,
} from './VoiceLinkNative.types';

interface NativeVoiceLinkSpec {
  startStream(options: StreamStartOptions): Promise<boolean>;
  stopStream(): Promise<void>;
  updateDsp(params: Partial<DspParams>): void;
  setPttPressed(pressed: boolean): void;
  playTestPing(): Promise<boolean>;

  startP2pCall(options: P2pStartOptions): Promise<boolean>;
  stopP2pCall(): Promise<void>;
  updateP2pLive(update: P2pLiveUpdate): void;
  playAudioCue(cue: number): void;
  startMicTest(loopback: boolean): Promise<boolean>;
  stopMicTest(): Promise<void>;
  setSpeakerphone(enabled: boolean): void;

  startLanDiscovery(): Promise<void>;
  stopLanDiscovery(): Promise<void>;
  getLocalNetworkInfo(): Promise<LocalNetworkInfo>;

  addListener(eventName: string, listener: (...args: any[]) => void): EventSubscription;
  removeListeners(count: number): void;
}

const rawModule = requireOptionalNativeModule<NativeVoiceLinkSpec>('VoiceLinkNative');
export const isNativeEngineAvailable = rawModule !== null;

const emitter = rawModule ? new EventEmitter(rawModule as any) : null;

const noopSub: EventSubscription = {
  remove: () => {},
};

const VoiceLinkNativeModule = {
  isAvailable: isNativeEngineAvailable,

  async startStream(options: StreamStartOptions): Promise<boolean> {
    if (!rawModule) {
      throw new Error(
        'Native VoiceLink engine is not compiled in this binary. Build an Android Dev Client (npx expo run:android or EAS Build).'
      );
    }
    return rawModule.startStream(options);
  },

  async stopStream(): Promise<void> {
    if (!rawModule) return;
    return rawModule.stopStream();
  },

  updateDsp(params: Partial<DspParams>): void {
    if (!rawModule) return;
    rawModule.updateDsp(params);
  },

  setPttPressed(pressed: boolean): void {
    if (!rawModule) return;
    rawModule.setPttPressed(pressed);
  },

  async playTestPing(): Promise<boolean> {
    if (!rawModule) return false;
    return rawModule.playTestPing();
  },

  async startP2pCall(options: P2pStartOptions): Promise<boolean> {
    if (!rawModule) {
      throw new Error(
        'Native VoiceLink engine is not compiled in this binary. Build an Android Dev Client (npx expo run:android or EAS Build).'
      );
    }
    return rawModule.startP2pCall(options);
  },

  async stopP2pCall(): Promise<void> {
    if (!rawModule) return;
    return rawModule.stopP2pCall();
  },

  updateP2pLive(update: P2pLiveUpdate): void {
    if (!rawModule) return;
    rawModule.updateP2pLive(update);
  },

  playAudioCue(cue: number): void {
    if (!rawModule) return;
    rawModule.playAudioCue(cue);
  },

  async startMicTest(loopback: boolean): Promise<boolean> {
    if (!rawModule) return false;
    return rawModule.startMicTest(loopback);
  },

  async stopMicTest(): Promise<void> {
    if (!rawModule) return;
    return rawModule.stopMicTest();
  },

  setSpeakerphone(enabled: boolean): void {
    if (!rawModule) return;
    rawModule.setSpeakerphone(enabled);
  },

  async startLanDiscovery(): Promise<void> {
    if (!rawModule) return;
    return rawModule.startLanDiscovery();
  },

  async stopLanDiscovery(): Promise<void> {
    if (!rawModule) return;
    return rawModule.stopLanDiscovery();
  },

  async getLocalNetworkInfo(): Promise<LocalNetworkInfo> {
    if (!rawModule) return { ipv4: [], ipv6: [] };
    return rawModule.getLocalNetworkInfo();
  },

  onStreamSnapshot(cb: (event: StreamSnapshotEvent) => void): EventSubscription {
    if (!emitter) return noopSub;
    return emitter.addListener('onStreamSnapshot' as never, cb as never);
  },

  onP2pSnapshot(cb: (event: P2pSnapshotEvent) => void): EventSubscription {
    if (!emitter) return noopSub;
    return emitter.addListener('onP2pSnapshot' as never, cb as never);
  },

  onBanner(cb: (event: BannerEvent) => void): EventSubscription {
    if (!emitter) return noopSub;
    return emitter.addListener('onBanner' as never, cb as never);
  },

  onPeersUpdated(cb: (event: { peers: DiscoveredPeer[] }) => void): EventSubscription {
    if (!emitter) return noopSub;
    return emitter.addListener('onPeersUpdated' as never, cb as never);
  },
};

export default VoiceLinkNativeModule;
