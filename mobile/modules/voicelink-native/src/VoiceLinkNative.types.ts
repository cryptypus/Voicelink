export type StreamMode = 'host' | 'client';
export type IpPreference = 'auto' | 'ipv6' | 'ipv4';
export type CodecId = 'pcm16' | 'opus';
export type P2pRole = 'host' | 'join';
export type BannerLevel = 'info' | 'success' | 'warning' | 'error';

export interface StreamStartOptions {
  mode: StreamMode;
  targetHost: string;
  port: number;
  password: string;
  ipPreference: IpPreference;
  sampleRate: number;
  stereo: boolean;
  frameSamples: number;
  codec: CodecId;
  jitterTargetPackets: number;
  monitorEnabled: boolean;
}

export interface DspParams {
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
  inputGain: number;
  txGain: number;
  outputGain: number;
  muted: boolean;
  inputMuted: boolean;
  outputMuted: boolean;
  pttEnabled: boolean;
  pttPressed: boolean;
  monitorEnabled: boolean;
}

export interface P2pStartOptions {
  role: P2pRole;
  displayName: string;
  targetHost: string;
  port: number;
  passphrase: string;
  ipPreference: IpPreference;
  useOpus: boolean;
  muted: boolean;
  deafened: boolean;
  pttMode: boolean;
  pttReleaseMs: number;
  vadAuto: boolean;
  vadThresholdDb: number;
  hpfEnabled: boolean;
  gateEnabled: boolean;
  agcLimiterEnabled: boolean;
  callSoundsEnabled: boolean;
  peerVolume: number;
}

export interface P2pLiveUpdate {
  muted?: boolean;
  deafened?: boolean;
  pttMode?: boolean;
  pttPressed?: boolean;
  pttReleaseMs?: number;
  vadAuto?: boolean;
  vadThresholdDb?: number;
  hpfEnabled?: boolean;
  gateEnabled?: boolean;
  agcLimiterEnabled?: boolean;
  callSoundsEnabled?: boolean;
  peerVolume?: number;
  speakerphone?: boolean;
}

export interface StreamSnapshotEvent {
  state: 'disconnected' | 'starting' | 'listening' | 'handshaking' | 'live';
  detail?: string;
  peer?: string;
  fingerprint?: string;
  port?: number;
  dualStack?: boolean;
  sampleRate?: number;
  frameSamples?: number;
  channels?: number;
  codec?: CodecId;
  packetsSent: number;
  packetsReceived: number;
  packetsLost: number;
  replayRejected: number;
  authFailures: number;
  underruns: number;
  overflowDrops: number;
  rttMs: number;
  bitrateKbps: number;
  latencyMs: number;
  jitterFillPackets: number;
  jitterTargetPackets: number;
  inRms: number;
  inPeak: number;
  inClip: boolean;
  txRms: number;
  txPeak: number;
  txClip: boolean;
  outRms: number;
  outPeak: number;
  outClip: boolean;
  compGrDb: number;
  gateOpen: boolean;
  scope: number[];
}

export interface P2pSnapshotEvent {
  state: 'idle' | 'listening' | 'connecting' | 'in_call';
  detail?: string;
  peerAddr?: string;
  fingerprint?: string;
  codec?: CodecId;
  peerName: string;
  peerMuted: boolean;
  peerDeafened: boolean;
  peerPttMode: boolean;
  peerSpeaking: boolean;
  localSpeaking: boolean;
  localVu: number;
  peerVu: number;
  rttMs: number;
  packetsSent: number;
  packetsReceived: number;
  packetsLost: number;
  underruns: number;
  connectedSeconds: number;
}

export interface BannerEvent {
  scope: 'stream' | 'p2p';
  level: BannerLevel;
  message: string;
}

export interface DiscoveredPeer {
  displayName: string;
  fullname: string;
  ipv4?: string;
  ipv6?: string;
  port: number;
}

export interface LocalNetworkInfo {
  ipv4: string[];
  ipv6: string[];
  tailscaleIp?: string;
}
