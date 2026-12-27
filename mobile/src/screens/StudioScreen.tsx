import React, { useState } from 'react';
import {
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { Ionicons } from '@expo/vector-icons';
import type { IpPreference } from '../../modules/voicelink-native';
import type { StudioPalette } from '../theme/palette';
import { PRESETS, type StudioPage, type VoicePresetId } from '../types/voicelink';
import { useVoiceLink } from '../state/useVoiceLinkStore';
import { WaveformScope } from '../components/WaveformScope';
import { VuMeter } from '../components/VuMeter';
import { ControlSlider } from '../components/ControlSlider';
import { ToggleRow } from '../components/ToggleRow';

const STUDIO_PAGES: { key: StudioPage; label: string; icon: keyof typeof Ionicons.glyphMap }[] = [
  { key: 'mixer', label: 'Mixer', icon: 'stats-chart-outline' },
  { key: 'fx', label: 'Voice FX', icon: 'color-wand-outline' },
  { key: 'audio', label: 'Audio', icon: 'hardware-chip-outline' },
  { key: 'connection', label: 'Network', icon: 'globe-outline' },
  { key: 'security', label: 'Security', icon: 'shield-checkmark-outline' },
  { key: 'diagnostics', label: 'Stats', icon: 'pulse-outline' },
];

export const StudioScreen: React.FC<{ palette: StudioPalette }> = ({ palette }) => {
  const [page, setPage] = useState<StudioPage>('mixer');
  const {
    config,
    inputMuted,
    outputMuted,
    stream,
    peers,
    localNet,
    logs,
    updateConfig,
    applyPreset,
    toggleInputMute,
    toggleOutputMute,
    playTestPing,
    refreshLocalNet,
    clearLogs,
  } = useVoiceLink();

  return (
    <View style={styles.root}>
      {/* Horizontal 6-Page Studio Rail */}
      <ScrollView
        horizontal
        showsHorizontalScrollIndicator={false}
        contentContainerStyle={[styles.rail, { backgroundColor: palette.chromeBg, borderBottomColor: palette.border }]}
      >
        {STUDIO_PAGES.map((p) => {
          const active = page === p.key;
          return (
            <Pressable
              key={p.key}
              onPress={() => setPage(p.key)}
              style={[
                styles.railBtn,
                active && { backgroundColor: palette.accentSoft, borderColor: palette.accent },
              ]}
            >
              <Ionicons name={p.icon} size={14} color={active ? palette.accent : palette.textMuted} />
              <Text style={[styles.railLabel, { color: active ? palette.textPrimary : palette.textMuted }]}>
                {p.label}
              </Text>
            </Pressable>
          );
        })}
      </ScrollView>

      <ScrollView contentContainerStyle={styles.content} showsVerticalScrollIndicator={false}>
        {page === 'mixer' ? (
          <>
            <WaveformScope bins={stream.scope} palette={palette} height={96} />

            {/* DSP Signal Chain Pills */}
            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>DSP SIGNAL CHAIN</Text>
              <View style={styles.chainRow}>
                {[
                  { label: 'HPF', on: config.hpfEnabled },
                  { label: 'Gate', on: config.gateEnabled },
                  { label: '3-EQ', on: config.eqEnabled },
                  { label: 'Comp', on: config.compEnabled },
                  { label: 'Limit', on: config.limiterEnabled },
                ].map((n) => (
                  <Pressable
                    key={n.label}
                    onPress={() => setPage('fx')}
                    style={[
                      styles.chainPill,
                      {
                        backgroundColor: n.on ? palette.emeraldSoft : palette.surfaceBg,
                        borderColor: n.on ? palette.emerald : palette.border,
                      },
                    ]}
                  >
                    <Text style={[styles.chainText, { color: n.on ? palette.emerald : palette.textMuted }]}>
                      {n.label}
                    </Text>
                  </Pressable>
                ))}
              </View>
            </View>

            {/* Channel Strips */}
            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <View style={styles.stripHeader}>
                <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>INPUT STRIP</Text>
                <Pressable onPress={toggleInputMute}>
                  <Text style={{ color: inputMuted ? palette.rose : palette.accent, fontSize: 11, fontWeight: '700' }}>
                    {inputMuted ? 'MUTED' : 'MUTE'}
                  </Text>
                </Pressable>
              </View>
              <VuMeter label="Pre-DSP Level" rms={stream.inRms} peak={stream.inPeak} clip={stream.inClip} palette={palette} />
              <ControlSlider
                label="Input Gain"
                value={config.inputGain}
                min={0}
                max={3}
                step={0.05}
                formatValue={(v) => `${Math.round(v * 100)}%`}
                onChange={(v) => updateConfig({ inputGain: v })}
                palette={palette}
              />
            </View>

            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>PROCESSED / TX STRIP</Text>
              <VuMeter label="Post-DSP TX" rms={stream.txRms} peak={stream.txPeak} clip={stream.txClip} grDb={stream.compGrDb} palette={palette} />
              <ControlSlider
                label="TX Gain"
                value={config.txGain}
                min={0}
                max={3}
                step={0.05}
                formatValue={(v) => `${Math.round(v * 100)}%`}
                onChange={(v) => updateConfig({ txGain: v })}
                palette={palette}
              />
            </View>

            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <View style={styles.stripHeader}>
                <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>OUTPUT STRIP</Text>
                <View style={styles.stripActions}>
                  <Pressable onPress={playTestPing}>
                    <Text style={{ color: palette.accent, fontSize: 11, fontWeight: '700' }}>TEST PING</Text>
                  </Pressable>
                  <Pressable onPress={toggleOutputMute}>
                    <Text style={{ color: outputMuted ? palette.rose : palette.textMuted, fontSize: 11, fontWeight: '700' }}>
                      {outputMuted ? 'MUTED' : 'MUTE'}
                    </Text>
                  </Pressable>
                </View>
              </View>
              <VuMeter label="Playback Level" rms={stream.outRms} peak={stream.outPeak} clip={stream.outClip} palette={palette} />
              <ControlSlider
                label="Output Gain"
                value={config.outputGain}
                min={0}
                max={3}
                step={0.05}
                formatValue={(v) => `${Math.round(v * 100)}%`}
                onChange={(v) => updateConfig({ outputGain: v })}
                palette={palette}
              />
            </View>
          </>
        ) : null}

        {page === 'fx' ? (
          <>
            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>VOICE PRESETS</Text>
              <View style={styles.chipsRow}>
                {(Object.keys(PRESETS) as Exclude<VoicePresetId, 'custom'>[]).map((k) => {
                  const active = config.preset === k;
                  return (
                    <Pressable
                      key={k}
                      onPress={() => applyPreset(k)}
                      style={[
                        styles.chip,
                        {
                          backgroundColor: active ? palette.accentSoft : palette.surfaceBg,
                          borderColor: active ? palette.accent : palette.border,
                        },
                      ]}
                    >
                      <Text style={[styles.chipText, { color: active ? palette.accent : palette.textPrimary }]}>
                        {PRESETS[k].label}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>
            </View>

            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <ToggleRow
                label="High-Pass Filter (HPF)"
                description="Removes desk rumble, AC hum, and plosives"
                value={config.hpfEnabled}
                onValueChange={(v) => updateConfig({ hpfEnabled: v, preset: 'custom' })}
                palette={palette}
              />
              <ControlSlider
                label="Cutoff Frequency"
                value={config.hpfCutoffHz}
                min={60}
                max={150}
                step={1}
                disabled={!config.hpfEnabled}
                formatValue={(v) => `${Math.round(v)} Hz`}
                onChange={(v) => updateConfig({ hpfCutoffHz: v, preset: 'custom' })}
                palette={palette}
              />
            </View>

            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <ToggleRow
                label="Noise Gate"
                description={stream.gateOpen ? 'Gate Status: OPEN' : 'Gate Status: CLOSED'}
                value={config.gateEnabled}
                onValueChange={(v) => updateConfig({ gateEnabled: v, preset: 'custom' })}
                palette={palette}
              />
              <ControlSlider
                label="Threshold"
                value={config.gateThresholdDb}
                min={-65}
                max={-10}
                step={1}
                disabled={!config.gateEnabled}
                formatValue={(v) => `${Math.round(v)} dB`}
                onChange={(v) => updateConfig({ gateThresholdDb: v, preset: 'custom' })}
                palette={palette}
              />
              <ControlSlider
                label="Release"
                value={config.gateReleaseMs}
                min={20}
                max={500}
                step={5}
                disabled={!config.gateEnabled}
                formatValue={(v) => `${Math.round(v)} ms`}
                onChange={(v) => updateConfig({ gateReleaseMs: v, preset: 'custom' })}
                palette={palette}
              />
            </View>

            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <ToggleRow
                label="3-Band Voice EQ"
                description="100 Hz Low Shelf • 1.2 kHz Mid • 6 kHz Air"
                value={config.eqEnabled}
                onValueChange={(v) => updateConfig({ eqEnabled: v, preset: 'custom' })}
                palette={palette}
              />
              <ControlSlider label="Low (100 Hz)" value={config.eqLowDb} min={-12} max={12} step={0.5} disabled={!config.eqEnabled} formatValue={(v) => `${v >= 0 ? '+' : ''}${v.toFixed(1)} dB`} onChange={(v) => updateConfig({ eqLowDb: v, preset: 'custom' })} palette={palette} />
              <ControlSlider label="Mid (1.2 kHz)" value={config.eqMidDb} min={-12} max={12} step={0.5} disabled={!config.eqEnabled} formatValue={(v) => `${v >= 0 ? '+' : ''}${v.toFixed(1)} dB`} onChange={(v) => updateConfig({ eqMidDb: v, preset: 'custom' })} palette={palette} />
              <ControlSlider label="High (6.0 kHz)" value={config.eqHighDb} min={-12} max={12} step={0.5} disabled={!config.eqEnabled} formatValue={(v) => `${v >= 0 ? '+' : ''}${v.toFixed(1)} dB`} onChange={(v) => updateConfig({ eqHighDb: v, preset: 'custom' })} palette={palette} />
            </View>

            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <ToggleRow
                label="Dynamics Compressor"
                description={`Gain Reduction: -${stream.compGrDb.toFixed(1)} dB`}
                value={config.compEnabled}
                onValueChange={(v) => updateConfig({ compEnabled: v, preset: 'custom' })}
                palette={palette}
              />
              <ControlSlider label="Threshold" value={config.compThresholdDb} min={-40} max={0} step={0.5} disabled={!config.compEnabled} formatValue={(v) => `${v.toFixed(1)} dB`} onChange={(v) => updateConfig({ compThresholdDb: v, preset: 'custom' })} palette={palette} />
              <ControlSlider label="Ratio" value={config.compRatio} min={1.2} max={12} step={0.2} disabled={!config.compEnabled} formatValue={(v) => `${v.toFixed(1)}:1`} onChange={(v) => updateConfig({ compRatio: v, preset: 'custom' })} palette={palette} />
              <ControlSlider label="Makeup Gain" value={config.compMakeupDb} min={0} max={18} step={0.5} disabled={!config.compEnabled} formatValue={(v) => `+${v.toFixed(1)} dB`} onChange={(v) => updateConfig({ compMakeupDb: v, preset: 'custom' })} palette={palette} />
              <View style={[styles.divider, { backgroundColor: palette.border }]} />
              <ToggleRow
                label="Soft Limiter (tanh)"
                description="Prevents digital clipping past 0 dBFS"
                value={config.limiterEnabled}
                onValueChange={(v) => updateConfig({ limiterEnabled: v, preset: 'custom' })}
                palette={palette}
              />
            </View>
          </>
        ) : null}

        {page === 'audio' ? (
          <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
            <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>AUDIO ENGINE (48 KHZ)</Text>
            <ToggleRow
              label="Stereo Channels"
              description="Off = Mono (recommended for voice & lower bandwidth)"
              value={config.stereo}
              onValueChange={(v) => updateConfig({ stereo: v })}
              palette={palette}
            />
            <ToggleRow
              label="Push-to-Talk Mode"
              description="Shows a Hold-to-Talk pad on the Simple screen"
              value={config.pttEnabled}
              onValueChange={(v) => updateConfig({ pttEnabled: v })}
              palette={palette}
            />
            <ToggleRow
              label="Local Headphone Monitor"
              description="Hear your processed mic locally while streaming"
              value={config.monitorEnabled}
              onValueChange={(v) => updateConfig({ monitorEnabled: v })}
              palette={palette}
            />

            <Text style={[styles.label, { color: palette.textMuted, marginTop: 4 }]}>Frame Size</Text>
            <View style={styles.chipsRow}>
              {([128, 256, 512] as const).map((fs) => {
                const active = config.frameSamples === fs;
                const ms = ((fs / 48000) * 1000).toFixed(1);
                return (
                  <Pressable
                    key={fs}
                    onPress={() => updateConfig({ frameSamples: fs })}
                    style={[
                      styles.chip,
                      {
                        backgroundColor: active ? palette.accentSoft : palette.surfaceBg,
                        borderColor: active ? palette.accent : palette.border,
                      },
                    ]}
                  >
                    <Text style={[styles.chipText, { color: active ? palette.accent : palette.textPrimary }]}>
                      {fs} smp ({ms} ms)
                    </Text>
                  </Pressable>
                );
              })}
            </View>

            <ControlSlider
              label="Jitter Buffer Target"
              value={config.jitterTargetPackets}
              min={1}
              max={8}
              step={1}
              formatValue={(v) => `${Math.round(v)} pkts`}
              onChange={(v) => updateConfig({ jitterTargetPackets: Math.round(v) })}
              palette={palette}
            />

            <Text style={[styles.hintText, { color: palette.textMuted }]}>
              Wire Codec: Lossless PCM16 (exact compatibility with voicelink.exe v1.1.0 without native C Opus binaries).
            </Text>
          </View>
        ) : null}

        {page === 'connection' ? (
          <>
            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>IP STACK PREFERENCE</Text>
              <View style={styles.chipsRow}>
                {([
                  { key: 'auto', label: 'Auto Dual-Stack' },
                  { key: 'ipv6', label: 'IPv6 Only' },
                  { key: 'ipv4', label: 'IPv4 Only' },
                ] as { key: IpPreference; label: string }[]).map((opt) => {
                  const active = config.ipPreference === opt.key;
                  return (
                    <Pressable
                      key={opt.key}
                      onPress={() => updateConfig({ ipPreference: opt.key })}
                      style={[
                        styles.chip,
                        {
                          backgroundColor: active ? palette.accentSoft : palette.surfaceBg,
                          borderColor: active ? palette.accent : palette.border,
                        },
                      ]}
                    >
                      <Text style={[styles.chipText, { color: active ? palette.accent : palette.textPrimary }]}>
                        {opt.label}
                      </Text>
                    </Pressable>
                  );
                })}
              </View>
            </View>

            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <View style={styles.stripHeader}>
                <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>THIS DEVICE ADDRESSES</Text>
                <Pressable onPress={refreshLocalNet}>
                  <Text style={{ color: palette.accent, fontSize: 11, fontWeight: '700' }}>REFRESH</Text>
                </Pressable>
              </View>
              <InfoRow label="Tailscale (100.64/10)" value={localNet.tailscaleIp ?? 'Not detected'} palette={palette} />
              <InfoRow label="IPv4 LAN" value={localNet.ipv4.join(', ') || 'None'} palette={palette} />
              <InfoRow label="IPv6 Global/ULA" value={localNet.ipv6[0] ?? 'None'} palette={palette} />
            </View>

            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>MDNS LAN PEERS (_voicelink._udp)</Text>
              {peers.length === 0 ? (
                <Text style={[styles.hintText, { color: palette.textMuted }]}>
                  No active VoiceLink receivers discovered yet on this Wi-Fi network.
                </Text>
              ) : (
                peers.map((p) => (
                  <Pressable
                    key={p.fullname}
                    onPress={() => updateConfig({ targetHost: p.ipv4 || p.ipv6 || '', port: p.port })}
                    style={[styles.peerRow, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}
                  >
                    <Text style={[styles.peerName, { color: palette.textPrimary }]}>{p.displayName}</Text>
                    <Text style={[styles.peerAddr, { color: palette.accent }]}>
                      {p.ipv4 || p.ipv6}:{p.port}
                    </Text>
                  </Pressable>
                ))
              )}
            </View>
          </>
        ) : null}

        {page === 'security' ? (
          <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
            <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>VLK1 SECURITY ARCHITECTURE</Text>
            <InfoRow label="Protocol Magic" value="VLK1 (v1.1.0 Compatible)" palette={palette} />
            <InfoRow label="Key Derivation" value="Argon2id (19 MiB, t=2, p=1)" palette={palette} />
            <InfoRow label="AEAD Cipher" value="ChaCha20-Poly1305 (RFC 8439)" palette={palette} />
            <InfoRow label="Handshake" value="Mutual Challenge-Response" palette={palette} />
            <InfoRow label="Anti-Replay" value="128-Packet Sliding Window" palette={palette} />
            <InfoRow label="DoS Rate Limit" value="5 fails / IP → 15s block" palette={palette} />
            <InfoRow label="Active Key FP" value={stream.fingerprint ?? 'Not connected'} accent palette={palette} />
          </View>
        ) : null}

        {page === 'diagnostics' ? (
          <>
            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>LIVE TELEMETRY</Text>
              <InfoRow label="Packets Sent" value={String(stream.packetsSent)} palette={palette} />
              <InfoRow label="Packets Received" value={String(stream.packetsReceived)} palette={palette} />
              <InfoRow label="Packets Lost" value={String(stream.packetsLost)} palette={palette} />
              <InfoRow label="Replay Rejected" value={String(stream.replayRejected)} palette={palette} />
              <InfoRow label="Auth Failures" value={String(stream.authFailures)} palette={palette} />
              <InfoRow label="Underruns" value={String(stream.underruns)} palette={palette} />
              <InfoRow label="Round-Trip (RTT)" value={`${stream.rttMs.toFixed(1)} ms`} palette={palette} />
              <InfoRow label="Est. Latency" value={`${stream.latencyMs.toFixed(1)} ms`} palette={palette} />
              <InfoRow label="Bitrate" value={`${stream.bitrateKbps.toFixed(1)} kbps`} palette={palette} />
            </View>

            <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
              <View style={styles.stripHeader}>
                <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>EVENT & SECURITY LOG</Text>
                <Pressable onPress={clearLogs}>
                  <Text style={{ color: palette.accent, fontSize: 11, fontWeight: '700' }}>CLEAR</Text>
                </Pressable>
              </View>
              {logs.length === 0 ? (
                <Text style={[styles.hintText, { color: palette.textMuted }]}>No events recorded yet.</Text>
              ) : (
                logs.slice(0, 25).map((entry) => (
                  <Text key={entry.id} style={[styles.logLine, { color: palette.textMuted }]}>
                    <Text style={{ color: palette.textPrimary }}>[{entry.timestamp}] </Text>
                    {entry.message}
                  </Text>
                ))
              )}
            </View>
          </>
        ) : null}
      </ScrollView>
    </View>
  );
};

const InfoRow: React.FC<{ label: string; value: string; palette: StudioPalette; accent?: boolean }> = ({
  label,
  value,
  palette,
  accent,
}) => (
  <View style={styles.infoRow}>
    <Text style={[styles.infoLabel, { color: palette.textMuted }]}>{label}</Text>
    <Text style={[styles.infoVal, { color: accent ? palette.emerald : palette.textPrimary }]}>
      {value}
    </Text>
  </View>
);

const styles = StyleSheet.create({
  root: { flex: 1 },
  rail: {
    flexDirection: 'row',
    paddingHorizontal: 12,
    paddingVertical: 8,
    gap: 6,
    borderBottomWidth: 1,
  },
  railBtn: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    paddingHorizontal: 11,
    paddingVertical: 6,
    borderRadius: 18,
    borderWidth: 1,
    borderColor: 'transparent',
  },
  railLabel: { fontSize: 12, fontWeight: '600' },
  content: { padding: 14, gap: 12, paddingBottom: 32 },
  card: { borderRadius: 12, borderWidth: 1, padding: 13, gap: 10 },
  sectionTitle: { fontSize: 10, fontWeight: '700', letterSpacing: 0.9 },
  stripHeader: { flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' },
  stripActions: { flexDirection: 'row', gap: 14 },
  chainRow: { flexDirection: 'row', gap: 6 },
  chainPill: {
    flex: 1,
    alignItems: 'center',
    paddingVertical: 7,
    borderRadius: 8,
    borderWidth: 1,
  },
  chainText: { fontSize: 11, fontWeight: '700' },
  chipsRow: { flexDirection: 'row', flexWrap: 'wrap', gap: 6 },
  chip: { paddingHorizontal: 11, paddingVertical: 7, borderRadius: 8, borderWidth: 1 },
  chipText: { fontSize: 12, fontWeight: '600' },
  label: { fontSize: 11, fontWeight: '600' },
  hintText: { fontSize: 11.5, lineHeight: 16 },
  divider: { height: 1, marginVertical: 2 },
  infoRow: { flexDirection: 'row', justifyContent: 'space-between', gap: 10 },
  infoLabel: { fontSize: 12 },
  infoVal: { fontSize: 12, fontWeight: '600', flexShrink: 1, textAlign: 'right', fontVariant: ['tabular-nums'] },
  peerRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
    padding: 10,
    borderRadius: 8,
    borderWidth: 1,
  },
  peerName: { fontSize: 13, fontWeight: '600' },
  peerAddr: { fontSize: 11.5, fontVariant: ['tabular-nums'] },
  logLine: { fontSize: 11, lineHeight: 16, fontVariant: ['tabular-nums'] },
});
