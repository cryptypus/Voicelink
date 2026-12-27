import React, { useState } from 'react';
import {
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import { Ionicons } from '@expo/vector-icons';
import * as Haptics from 'expo-haptics';
import type { StudioPalette } from '../theme/palette';
import { useVoiceLink } from '../state/useVoiceLinkStore';
import { VuMeter } from '../components/VuMeter';
import { WaveformScope } from '../components/WaveformScope';
import { ToggleRow } from '../components/ToggleRow';

export const SimpleScreen: React.FC<{ palette: StudioPalette }> = ({ palette }) => {
  const {
    config,
    password,
    muted,
    stream,
    peers,
    localNet,
    updateConfig,
    setPassword,
    toggleMute,
    setPttPressed,
    startStream,
    stopStream,
    playTestPing,
  } = useVoiceLink();

  const [showPw, setShowPw] = useState(false);
  const [pttActive, setPttActive] = useState(false);
  const isRunning = stream.state !== 'disconnected';
  const isHost = config.mode === 'host';

  return (
    <ScrollView
      contentContainerStyle={styles.content}
      keyboardShouldPersistTaps="handled"
      showsVerticalScrollIndicator={false}
    >
      {/* Mode Switcher */}
      <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
        <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>MODE</Text>
        <View style={[styles.segmented, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}>
          <Pressable
            disabled={isRunning}
            onPress={() => updateConfig({ mode: 'host' })}
            style={[
              styles.segBtn,
              isHost && { backgroundColor: palette.accent },
            ]}
          >
            <Ionicons name="mic-outline" size={15} color={isHost ? '#FFF' : palette.textMuted} />
            <Text style={[styles.segText, { color: isHost ? '#FFF' : palette.textMuted }]}>
              Host (Send Mic)
            </Text>
          </Pressable>
          <Pressable
            disabled={isRunning}
            onPress={() => updateConfig({ mode: 'client' })}
            style={[
              styles.segBtn,
              !isHost && { backgroundColor: palette.accent },
            ]}
          >
            <Ionicons name="headset-outline" size={15} color={!isHost ? '#FFF' : palette.textMuted} />
            <Text style={[styles.segText, { color: !isHost ? '#FFF' : palette.textMuted }]}>
              Client (Receive)
            </Text>
          </Pressable>
        </View>
        <Text style={[styles.hintText, { color: palette.textMuted }]}>
          {isHost
            ? 'Streams your Android mic over encrypted UDP:48000 directly into VoiceLink (Client) + VB-CABLE on your PC.'
            : 'Receives encrypted audio from VoiceLink (Host) on your PC and plays it through your phone speakers or headphones.'}
        </Text>
      </View>

      {/* Connection Form */}
      <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
        <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>
          {isHost ? 'RECEIVER PC (VOICELINK.EXE)' : 'LISTENING ENDPOINT'}
        </Text>

        {isHost ? (
          <>
            <View style={styles.inputRow}>
              <View style={styles.inputFlex}>
                <Text style={[styles.label, { color: palette.textMuted }]}>Target IP / IPv6 / Tailscale</Text>
                <TextInput
                  value={config.targetHost}
                  onChangeText={(t) => updateConfig({ targetHost: t })}
                  placeholder="192.168.1.100 or pc.ts.net"
                  placeholderTextColor={palette.textMuted}
                  autoCapitalize="none"
                  autoCorrect={false}
                  editable={!isRunning}
                  style={[
                    styles.input,
                    { backgroundColor: palette.surfaceBg, borderColor: palette.border, color: palette.textPrimary },
                  ]}
                />
              </View>
              <View style={styles.portCol}>
                <Text style={[styles.label, { color: palette.textMuted }]}>UDP Port</Text>
                <TextInput
                  value={String(config.port)}
                  onChangeText={(t) => {
                    const n = Number(t.replace(/[^0-9]/g, ''));
                    if (n >= 0 && n <= 65535) updateConfig({ port: n || 48000 });
                  }}
                  keyboardType="number-pad"
                  editable={!isRunning}
                  style={[
                    styles.input,
                    { backgroundColor: palette.surfaceBg, borderColor: palette.border, color: palette.textPrimary },
                  ]}
                />
              </View>
            </View>

            {peers.length > 0 ? (
              <View style={styles.chipSection}>
                <Text style={[styles.label, { color: palette.textMuted }]}>DISCOVERED LAN PEERS</Text>
                <View style={styles.chipsRow}>
                  {peers.map((p) => {
                    const addr = p.ipv4 || p.ipv6 || '';
                    return (
                      <Pressable
                        key={p.fullname}
                        onPress={() => updateConfig({ targetHost: addr, port: p.port })}
                        style={[
                          styles.chip,
                          { backgroundColor: palette.emeraldSoft, borderColor: palette.emerald },
                        ]}
                      >
                        <Ionicons name="wifi" size={12} color={palette.emerald} />
                        <Text style={[styles.chipText, { color: palette.textPrimary }]}>
                          {p.displayName} ({addr})
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>
              </View>
            ) : null}
          </>
        ) : (
          <View style={styles.listenBox}>
            <View style={styles.chipsRow}>
              {localNet.tailscaleIp ? (
                <View style={[styles.chip, { backgroundColor: palette.accentSoft, borderColor: palette.accent }]}>
                  <Text style={[styles.chipText, { color: palette.textPrimary }]}>
                    Tailscale: {localNet.tailscaleIp}:{config.port}
                  </Text>
                </View>
              ) : null}
              {localNet.ipv4.map((ip) => (
                <View key={ip} style={[styles.chip, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}>
                  <Text style={[styles.chipText, { color: palette.textPrimary }]}>
                    LAN: {ip}:{config.port}
                  </Text>
                </View>
              ))}
            </View>
            <View style={styles.portRowSingle}>
              <Text style={[styles.label, { color: palette.textMuted }]}>Listen UDP Port</Text>
              <TextInput
                value={String(config.port)}
                onChangeText={(t) => {
                  const n = Number(t.replace(/[^0-9]/g, ''));
                  if (n >= 0 && n <= 65535) updateConfig({ port: n || 48000 });
                }}
                keyboardType="number-pad"
                editable={!isRunning}
                style={[
                  styles.input,
                  { width: 110, backgroundColor: palette.surfaceBg, borderColor: palette.border, color: palette.textPrimary },
                ]}
              />
            </View>
          </View>
        )}

        <View style={styles.field}>
          <Text style={[styles.label, { color: palette.textMuted }]}>Session Passphrase (Argon2id + ChaCha20-Poly1305)</Text>
          <View style={styles.pwRow}>
            <TextInput
              value={password}
              onChangeText={setPassword}
              placeholder="Same passphrase as voicelink.exe"
              placeholderTextColor={palette.textMuted}
              secureTextEntry={!showPw}
              autoCapitalize="none"
              autoCorrect={false}
              editable={!isRunning}
              style={[
                styles.input,
                { flex: 1, backgroundColor: palette.surfaceBg, borderColor: palette.border, color: palette.textPrimary },
              ]}
            />
            <Pressable
              onPress={() => setShowPw((v) => !v)}
              style={[styles.eyeBtn, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}
            >
              <Ionicons name={showPw ? 'eye-off-outline' : 'eye-outline'} size={18} color={palette.textMuted} />
            </Pressable>
          </View>
        </View>

        <ToggleRow
          label="Remember Passphrase"
          description="Stored encrypted via Android Keystore (expo-secure-store)"
          value={config.rememberPassword}
          onValueChange={(v) => updateConfig({ rememberPassword: v })}
          palette={palette}
        />
      </View>

      {/* Primary Action */}
      <Pressable
        onPress={() => {
          Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium).catch(() => {});
          if (isRunning) stopStream();
          else startStream();
        }}
        style={[
          styles.primaryBtn,
          { backgroundColor: isRunning ? palette.rose : palette.accent },
        ]}
      >
        <Ionicons name={isRunning ? 'stop-circle' : 'radio'} size={20} color="#FFF" />
        <Text style={styles.primaryBtnText}>
          {isRunning
            ? isHost
              ? 'Stop Stream'
              : 'Stop Receiver'
            : isHost
              ? 'Start Encrypted Stream'
              : 'Start Receiver'}
        </Text>
      </Pressable>

      {/* Quick Controls */}
      <View style={styles.quickRow}>
        <Pressable
          onPress={toggleMute}
          style={[
            styles.quickBtn,
            {
              backgroundColor: muted ? palette.roseSoft : palette.cardBg,
              borderColor: muted ? palette.rose : palette.border,
            },
          ]}
        >
          <Ionicons
            name={muted ? 'mic-off' : 'mic'}
            size={18}
            color={muted ? palette.rose : palette.textPrimary}
          />
          <Text style={[styles.quickText, { color: muted ? palette.rose : palette.textPrimary }]}>
            {muted ? 'Muted' : 'Mic Live'}
          </Text>
        </Pressable>

        <Pressable
          onPress={playTestPing}
          style={[styles.quickBtn, { backgroundColor: palette.cardBg, borderColor: palette.border }]}
        >
          <Ionicons name="notifications-outline" size={18} color={palette.accent} />
          <Text style={[styles.quickText, { color: palette.textPrimary }]}>Test Ping</Text>
        </Pressable>
      </View>

      {/* Push-to-Talk Hold Pad when enabled */}
      {isHost && config.pttEnabled ? (
        <Pressable
          onPressIn={() => {
            setPttActive(true);
            setPttPressed(true);
            Haptics.selectionAsync().catch(() => {});
          }}
          onPressOut={() => {
            setPttActive(false);
            setPttPressed(false);
          }}
          style={[
            styles.pttPad,
            {
              backgroundColor: pttActive ? palette.emeraldSoft : palette.cardBg,
              borderColor: pttActive ? palette.emerald : palette.border,
            },
          ]}
        >
          <Ionicons name="hand-left" size={20} color={pttActive ? palette.emerald : palette.textMuted} />
          <Text style={[styles.pttText, { color: pttActive ? palette.emerald : palette.textPrimary }]}>
            {pttActive ? 'TRANSMITTING...' : 'HOLD TO TALK (PTT)'}
          </Text>
        </Pressable>
      ) : null}

      {/* Live Waveform & Meters */}
      <WaveformScope bins={stream.scope} palette={palette} />

      <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
        <VuMeter
          label="INPUT (MIC)"
          rms={stream.inRms}
          peak={stream.inPeak}
          clip={stream.inClip}
          palette={palette}
        />
        <VuMeter
          label="PROCESSED / TX"
          rms={stream.txRms}
          peak={stream.txPeak}
          clip={stream.txClip}
          grDb={stream.compGrDb}
          palette={palette}
        />
        <VuMeter
          label="OUTPUT (RX)"
          rms={stream.outRms}
          peak={stream.outPeak}
          clip={stream.outClip}
          palette={palette}
        />
        {stream.state === 'live' ? (
          <View style={[styles.statsRow, { borderTopColor: palette.border }]}>
            <Text style={[styles.statText, { color: palette.textMuted }]}>
              RTT: <Text style={{ color: palette.emerald }}>{stream.rttMs.toFixed(1)} ms</Text>
            </Text>
            <Text style={[styles.statText, { color: palette.textMuted }]}>
              Rate: <Text style={{ color: palette.textPrimary }}>{stream.bitrateKbps.toFixed(0)} kbps</Text>
            </Text>
            <Text style={[styles.statText, { color: palette.textMuted }]}>
              Key: <Text style={{ color: palette.accent }}>{stream.fingerprint ?? '—'}</Text>
            </Text>
          </View>
        ) : null}
      </View>

      {/* Android Platform Note */}
      <View style={[styles.noteCard, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}>
        <Ionicons name="information-circle-outline" size={16} color={palette.accent} />
        <Text style={[styles.noteText, { color: palette.textMuted }]}>
          Android OS does not allow third-party apps to install a system-wide virtual mic driver like VB-CABLE. Use Host mode to send your phone mic to Windows `voicelink.exe` + VB-CABLE, or use the P2P Call tab for two-way encrypted voice calls.
        </Text>
      </View>
    </ScrollView>
  );
};

const styles = StyleSheet.create({
  content: { padding: 14, gap: 12, paddingBottom: 32 },
  card: { borderRadius: 12, borderWidth: 1, padding: 13, gap: 10 },
  sectionTitle: { fontSize: 10, fontWeight: '700', letterSpacing: 0.9 },
  segmented: { flexDirection: 'row', borderRadius: 10, borderWidth: 1, padding: 3, gap: 4 },
  segBtn: {
    flex: 1,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
    paddingVertical: 9,
    borderRadius: 7,
  },
  segText: { fontSize: 12, fontWeight: '600' },
  hintText: { fontSize: 11.5, lineHeight: 16 },
  inputRow: { flexDirection: 'row', gap: 10 },
  inputFlex: { flex: 1, gap: 4 },
  portCol: { width: 88, gap: 4 },
  portRowSingle: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' },
  listenBox: { gap: 8 },
  field: { gap: 4 },
  label: { fontSize: 11, fontWeight: '600' },
  input: {
    borderWidth: 1,
    borderRadius: 9,
    paddingHorizontal: 11,
    paddingVertical: 9,
    fontSize: 13,
  },
  pwRow: { flexDirection: 'row', gap: 8 },
  eyeBtn: {
    width: 42,
    borderRadius: 9,
    borderWidth: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  chipSection: { gap: 6 },
  chipsRow: { flexDirection: 'row', flexWrap: 'wrap', gap: 6 },
  chip: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    paddingHorizontal: 9,
    paddingVertical: 5,
    borderRadius: 20,
    borderWidth: 1,
  },
  chipText: { fontSize: 11, fontWeight: '600' },
  primaryBtn: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 8,
    paddingVertical: 14,
    borderRadius: 12,
  },
  primaryBtnText: { color: '#FFF', fontSize: 15, fontWeight: '700' },
  quickRow: { flexDirection: 'row', gap: 10 },
  quickBtn: {
    flex: 1,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 7,
    paddingVertical: 11,
    borderRadius: 10,
    borderWidth: 1,
  },
  quickText: { fontSize: 13, fontWeight: '600' },
  pttPad: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 8,
    paddingVertical: 18,
    borderRadius: 12,
    borderWidth: 1.5,
    borderStyle: 'dashed',
  },
  pttText: { fontSize: 13, fontWeight: '800', letterSpacing: 0.6 },
  statsRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    paddingTop: 8,
    marginTop: 2,
    borderTopWidth: 1,
  },
  statText: { fontSize: 11, fontWeight: '600', fontVariant: ['tabular-nums'] },
  noteCard: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    gap: 8,
    borderRadius: 10,
    borderWidth: 1,
    padding: 11,
  },
  noteText: { flex: 1, fontSize: 11, lineHeight: 15.5 },
});
