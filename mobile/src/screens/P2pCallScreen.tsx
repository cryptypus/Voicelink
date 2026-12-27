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
import * as Clipboard from 'expo-clipboard';
import * as Haptics from 'expo-haptics';
import type { StudioPalette } from '../theme/palette';
import { useVoiceLink } from '../state/useVoiceLinkStore';
import { buildInviteLink, parseInviteLink } from '../utils/invite';
import { generateRoomCode } from '../types/voicelink';
import { ControlSlider } from '../components/ControlSlider';
import { ToggleRow } from '../components/ToggleRow';

function formatDuration(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${String(m).padStart(2, '0')}:${String(r).padStart(2, '0')}`;
}

export const P2pCallScreen: React.FC<{ palette: StudioPalette }> = ({ palette }) => {
  const {
    config,
    p2pPassphrase,
    p2pMuted,
    p2pDeafened,
    p2p,
    localNet,
    micTesting,
    micLoopback,
    updateP2pConfig,
    setP2pPassphrase,
    setPttPressed,
    startP2pCall,
    stopP2pCall,
    toggleP2pMute,
    toggleP2pDeafen,
    toggleMicTest,
    toggleMicLoopback,
  } = useVoiceLink();

  const [showCode, setShowCode] = useState(false);
  const [pttHeld, setPttHeld] = useState(false);
  const [copiedMsg, setCopiedMsg] = useState<string | null>(null);

  const active = p2p.state !== 'idle';
  const inCall = p2p.state === 'in_call';
  const isHost = config.p2p.role === 'host';
  const advertiseHost = localNet.tailscaleIp || localNet.ipv4[0] || localNet.ipv6[0] || '127.0.0.1';
  const inviteLink = buildInviteLink(advertiseHost, config.p2p.port);

  const handleCopyInvite = async () => {
    await Clipboard.setStringAsync(inviteLink);
    Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success).catch(() => {});
    setCopiedMsg('Copied!');
    setTimeout(() => setCopiedMsg(null), 1800);
  };

  const handlePasteInvite = async () => {
    const raw = await Clipboard.getStringAsync();
    const parsed = parseInviteLink(raw);
    if (!('error' in parsed)) {
      updateP2pConfig({ targetHost: parsed.host, port: parsed.port ?? config.p2p.port });
      Haptics.selectionAsync().catch(() => {});
    }
  };

  if (active) {
    return (
      <ScrollView contentContainerStyle={styles.content} showsVerticalScrollIndicator={false}>
        {/* Call Header */}
        <View style={[styles.statusHeader, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
          <View style={styles.statusLeft}>
            <View style={[styles.liveDot, { backgroundColor: inCall ? palette.emerald : palette.amber }]} />
            <Text style={[styles.callTitle, { color: palette.textPrimary }]}>
              {inCall ? 'Encrypted Call Live' : p2p.state === 'listening' ? 'Waiting for Friend...' : 'Connecting...'}
            </Text>
          </View>
          <Text style={[styles.timer, { color: palette.textMuted }]}>
            {inCall ? formatDuration(p2p.connectedSeconds) : `UDP:${config.p2p.port}`}
          </Text>
        </View>

        {/* Discord-style Stage Tiles */}
        <View style={styles.stageGrid}>
          {/* Local Tile */}
          <View
            style={[
              styles.tile,
              {
                backgroundColor: palette.cardBg,
                borderColor: p2p.localSpeaking && !p2pMuted ? palette.emerald : palette.border,
                borderWidth: p2p.localSpeaking && !p2pMuted ? 2 : 1,
              },
            ]}
          >
            <View style={[styles.avatar, { backgroundColor: palette.accentSoft }]}>
              <Text style={[styles.avatarLetter, { color: palette.accent }]}>
                {(config.p2p.displayName || 'A')[0].toUpperCase()}
              </Text>
            </View>
            <Text style={[styles.tileName, { color: palette.textPrimary }]}>
              {config.p2p.displayName || 'You'} (You)
            </Text>
            <View style={styles.tileBadges}>
              {p2pMuted ? <Ionicons name="mic-off" size={14} color={palette.rose} /> : null}
              {p2pDeafened ? <Ionicons name="volume-mute" size={14} color={palette.rose} /> : null}
              {config.p2p.pttMode ? (
                <Text style={[styles.badgeText, { color: palette.amber }]}>PTT</Text>
              ) : null}
            </View>
          </View>

          {/* Remote Peer Tile */}
          <View
            style={[
              styles.tile,
              {
                backgroundColor: palette.cardBg,
                borderColor: p2p.peerSpeaking && !p2p.peerMuted ? palette.emerald : palette.border,
                borderWidth: p2p.peerSpeaking && !p2p.peerMuted ? 2 : 1,
              },
            ]}
          >
            <View style={[styles.avatar, { backgroundColor: palette.emeraldSoft }]}>
              <Text style={[styles.avatarLetter, { color: palette.emerald }]}>
                {(p2p.peerName || 'P')[0].toUpperCase()}
              </Text>
            </View>
            <Text style={[styles.tileName, { color: palette.textPrimary }]}>
              {inCall ? p2p.peerName : 'Waiting...'}
            </Text>
            <View style={styles.tileBadges}>
              {p2p.peerMuted ? <Ionicons name="mic-off" size={14} color={palette.rose} /> : null}
              {p2p.peerDeafened ? <Ionicons name="volume-mute" size={14} color={palette.rose} /> : null}
              {inCall ? (
                <Text style={[styles.badgeText, { color: palette.emerald }]}>
                  {p2p.rttMs.toFixed(0)} ms
                </Text>
              ) : null}
            </View>
          </View>
        </View>

        {p2p.fingerprint ? (
          <View style={[styles.fpBanner, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}>
            <Ionicons name="shield-checkmark" size={14} color={palette.emerald} />
            <Text style={[styles.fpText, { color: palette.textMuted }]}>
              Key Fingerprint: <Text style={{ color: palette.emerald, fontWeight: '700' }}>{p2p.fingerprint}</Text>
            </Text>
          </View>
        ) : null}

        {/* Push-to-Talk Hold Button */}
        {config.p2p.pttMode ? (
          <Pressable
            onPressIn={() => {
              setPttHeld(true);
              setPttPressed(true);
              Haptics.selectionAsync().catch(() => {});
            }}
            onPressOut={() => {
              setPttHeld(false);
              setPttPressed(false);
            }}
            style={[
              styles.pttPad,
              {
                backgroundColor: pttHeld ? palette.emeraldSoft : palette.cardBg,
                borderColor: pttHeld ? palette.emerald : palette.border,
              },
            ]}
          >
            <Ionicons name="mic" size={22} color={pttHeld ? palette.emerald : palette.textPrimary} />
            <Text style={[styles.pttText, { color: pttHeld ? palette.emerald : palette.textPrimary }]}>
              {pttHeld ? 'TRANSMITTING...' : 'HOLD TO TALK'}
            </Text>
          </Pressable>
        ) : null}

        {/* Circular Call Dock */}
        <View style={[styles.dock, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
          <Pressable
            onPress={toggleP2pMute}
            style={[styles.dockBtn, { backgroundColor: p2pMuted ? palette.rose : palette.surfaceBg }]}
          >
            <Ionicons name={p2pMuted ? 'mic-off' : 'mic'} size={22} color="#FFF" />
          </Pressable>
          <Pressable
            onPress={toggleP2pDeafen}
            style={[styles.dockBtn, { backgroundColor: p2pDeafened ? palette.rose : palette.surfaceBg }]}
          >
            <Ionicons name={p2pDeafened ? 'volume-mute' : 'headset'} size={22} color="#FFF" />
          </Pressable>
          <Pressable
            onPress={() => updateP2pConfig({ speakerphone: !config.p2p.speakerphone })}
            style={[
              styles.dockBtn,
              { backgroundColor: config.p2p.speakerphone ? palette.accent : palette.surfaceBg },
            ]}
          >
            <Ionicons name="volume-high" size={22} color="#FFF" />
          </Pressable>
          <Pressable onPress={stopP2pCall} style={[styles.dockBtn, { backgroundColor: palette.rose }]}>
            <Ionicons name="call" size={22} color="#FFF" style={{ transform: [{ rotate: '135deg' }] }} />
          </Pressable>
        </View>

        {/* Live Voice Settings */}
        <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
          <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>VOICE & SENSITIVITY</Text>
          <ControlSlider
            label="Friend Volume"
            value={config.p2p.peerVolume}
            min={0}
            max={2}
            step={0.05}
            formatValue={(v) => `${Math.round(v * 100)}%`}
            onChange={(v) => updateP2pConfig({ peerVolume: v })}
            palette={palette}
          />
          <ToggleRow
            label="Push-to-Talk Mode"
            value={config.p2p.pttMode}
            onValueChange={(v) => updateP2pConfig({ pttMode: v })}
            palette={palette}
          />
          <ToggleRow
            label="Auto VAD Sensitivity"
            value={config.p2p.vadAuto}
            onValueChange={(v) => updateP2pConfig({ vadAuto: v })}
            palette={palette}
          />
          {!config.p2p.vadAuto && !config.p2p.pttMode ? (
            <ControlSlider
              label="Manual VAD Threshold"
              value={config.p2p.vadThresholdDb}
              min={-65}
              max={-15}
              step={1}
              formatValue={(v) => `${Math.round(v)} dB`}
              onChange={(v) => updateP2pConfig({ vadThresholdDb: v })}
              palette={palette}
            />
          ) : null}
          <ToggleRow
            label="Reduce Rumble (80 Hz HPF)"
            value={config.p2p.hpfEnabled}
            onValueChange={(v) => updateP2pConfig({ hpfEnabled: v })}
            palette={palette}
          />
          <ToggleRow
            label="Noise Gate"
            value={config.p2p.gateEnabled}
            onValueChange={(v) => updateP2pConfig({ gateEnabled: v })}
            palette={palette}
          />
          <ToggleRow
            label="Auto Volume & Limiter"
            value={config.p2p.agcLimiterEnabled}
            onValueChange={(v) => updateP2pConfig({ agcLimiterEnabled: v })}
            palette={palette}
          />
          <ToggleRow
            label="Call Sounds & Chimes"
            value={config.p2p.callSoundsEnabled}
            onValueChange={(v) => updateP2pConfig({ callSoundsEnabled: v })}
            palette={palette}
          />
        </View>
      </ScrollView>
    );
  }

  return (
    <ScrollView contentContainerStyle={styles.content} keyboardShouldPersistTaps="handled" showsVerticalScrollIndicator={false}>
      {/* Lobby Role Picker */}
      <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
        <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>P2P ENCRYPTED VOICE CALL (UDP:48001)</Text>
        <View style={[styles.segmented, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}>
          <Pressable
            onPress={() => updateP2pConfig({ role: 'host' })}
            style={[styles.segBtn, isHost && { backgroundColor: palette.accent }]}
          >
            <Text style={[styles.segText, { color: isHost ? '#FFF' : palette.textMuted }]}>Start a Call</Text>
          </Pressable>
          <Pressable
            onPress={() => updateP2pConfig({ role: 'join' })}
            style={[styles.segBtn, !isHost && { backgroundColor: palette.accent }]}
          >
            <Text style={[styles.segText, { color: !isHost ? '#FFF' : palette.textMuted }]}>Join a Call</Text>
          </Pressable>
        </View>

        <View style={styles.field}>
          <Text style={[styles.label, { color: palette.textMuted }]}>Display Name</Text>
          <TextInput
            value={config.p2p.displayName}
            onChangeText={(t) => updateP2pConfig({ displayName: t })}
            placeholder="Your name"
            placeholderTextColor={palette.textMuted}
            style={[styles.input, { backgroundColor: palette.surfaceBg, borderColor: palette.border, color: palette.textPrimary }]}
          />
        </View>

        {isHost ? (
          <View style={styles.field}>
            <Text style={[styles.label, { color: palette.textMuted }]}>Shareable Invite Link</Text>
            <View style={styles.inlineRow}>
              <TextInput
                value={inviteLink}
                editable={false}
                style={[styles.input, { flex: 1, backgroundColor: palette.surfaceBg, borderColor: palette.border, color: palette.accent }]}
              />
              <Pressable
                onPress={handleCopyInvite}
                style={[styles.actionChipBtn, { backgroundColor: palette.accentSoft, borderColor: palette.accent }]}
              >
                <Ionicons name="copy-outline" size={16} color={palette.accent} />
                <Text style={[styles.actionChipText, { color: palette.accent }]}>{copiedMsg ?? 'Copy'}</Text>
              </Pressable>
            </View>
          </View>
        ) : (
          <View style={styles.field}>
            <Text style={[styles.label, { color: palette.textMuted }]}>Friend Address or Invite Link</Text>
            <View style={styles.inlineRow}>
              <TextInput
                value={config.p2p.targetHost}
                onChangeText={(t) => {
                  const p = parseInviteLink(t);
                  if (!('error' in p) && p.port) {
                    updateP2pConfig({ targetHost: p.host, port: p.port });
                  } else {
                    updateP2pConfig({ targetHost: t });
                  }
                }}
                placeholder="voicelink://host:48001"
                placeholderTextColor={palette.textMuted}
                autoCapitalize="none"
                style={[styles.input, { flex: 1, backgroundColor: palette.surfaceBg, borderColor: palette.border, color: palette.textPrimary }]}
              />
              <Pressable
                onPress={handlePasteInvite}
                style={[styles.actionChipBtn, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}
              >
                <Ionicons name="clipboard-outline" size={16} color={palette.textPrimary} />
                <Text style={[styles.actionChipText, { color: palette.textPrimary }]}>Paste</Text>
              </Pressable>
            </View>
          </View>
        )}

        <View style={styles.field}>
          <Text style={[styles.label, { color: palette.textMuted }]}>Shared Room Secret Code</Text>
          <View style={styles.inlineRow}>
            <TextInput
              value={p2pPassphrase}
              onChangeText={setP2pPassphrase}
              placeholder="e.g. PULSE-4821"
              placeholderTextColor={palette.textMuted}
              secureTextEntry={!showCode}
              autoCapitalize="none"
              style={[styles.input, { flex: 1, backgroundColor: palette.surfaceBg, borderColor: palette.border, color: palette.textPrimary }]}
            />
            <Pressable
              onPress={() => setShowCode((v) => !v)}
              style={[styles.iconSquare, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}
            >
              <Ionicons name={showCode ? 'eye-off-outline' : 'eye-outline'} size={17} color={palette.textMuted} />
            </Pressable>
            {isHost ? (
              <Pressable
                onPress={() => {
                  setP2pPassphrase(generateRoomCode());
                  setShowCode(true);
                }}
                style={[styles.actionChipBtn, { backgroundColor: palette.emeraldSoft, borderColor: palette.emerald }]}
              >
                <Text style={[styles.actionChipText, { color: palette.emerald }]}>Gen</Text>
              </Pressable>
            ) : null}
          </View>
        </View>
      </View>

      <Pressable
        onPress={() => {
          Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium).catch(() => {});
          startP2pCall();
        }}
        style={[styles.primaryBtn, { backgroundColor: palette.emerald }]}
      >
        <Ionicons name="call" size={20} color="#FFF" />
        <Text style={styles.primaryBtnText}>{isHost ? 'Start Call' : 'Join Call'}</Text>
      </Pressable>

      {/* Pre-Call Mic Test */}
      <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
        <Text style={[styles.sectionTitle, { color: palette.textMuted }]}>MIC CHECK</Text>
        <View style={[styles.micTrack, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}>
          <View
            style={[
              styles.micFill,
              {
                width: `${Math.min(100, Math.max(0, p2p.localVu * 100))}%`,
                backgroundColor: p2p.localSpeaking ? palette.emerald : palette.accent,
              },
            ]}
          />
        </View>
        <View style={styles.inlineRow}>
          <Pressable
            onPress={toggleMicTest}
            style={[
              styles.secondaryBtn,
              {
                backgroundColor: micTesting ? palette.roseSoft : palette.surfaceBg,
                borderColor: micTesting ? palette.rose : palette.border,
              },
            ]}
          >
            <Text style={{ color: micTesting ? palette.rose : palette.textPrimary, fontWeight: '600', fontSize: 13 }}>
              {micTesting ? 'Stop Test' : "Let's Check Mic"}
            </Text>
          </Pressable>
          <Pressable
            onPress={toggleMicLoopback}
            style={[
              styles.secondaryBtn,
              {
                backgroundColor: micLoopback ? palette.accentSoft : palette.surfaceBg,
                borderColor: micLoopback ? palette.accent : palette.border,
              },
            ]}
          >
            <Text style={{ color: micLoopback ? palette.accent : palette.textMuted, fontWeight: '600', fontSize: 13 }}>
              Loopback: {micLoopback ? 'ON' : 'OFF'}
            </Text>
          </Pressable>
        </View>
      </View>
    </ScrollView>
  );
};

const styles = StyleSheet.create({
  content: { padding: 14, gap: 12, paddingBottom: 32 },
  card: { borderRadius: 12, borderWidth: 1, padding: 13, gap: 10 },
  sectionTitle: { fontSize: 10, fontWeight: '700', letterSpacing: 0.9 },
  segmented: { flexDirection: 'row', borderRadius: 10, borderWidth: 1, padding: 3, gap: 4 },
  segBtn: { flex: 1, alignItems: 'center', paddingVertical: 9, borderRadius: 7 },
  segText: { fontSize: 13, fontWeight: '600' },
  field: { gap: 4 },
  label: { fontSize: 11, fontWeight: '600' },
  inlineRow: { flexDirection: 'row', gap: 8, alignItems: 'center' },
  input: { borderWidth: 1, borderRadius: 9, paddingHorizontal: 11, paddingVertical: 9, fontSize: 13 },
  actionChipBtn: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 4,
    paddingHorizontal: 11,
    paddingVertical: 10,
    borderRadius: 9,
    borderWidth: 1,
  },
  actionChipText: { fontSize: 12, fontWeight: '700' },
  iconSquare: { width: 40, height: 40, borderRadius: 9, borderWidth: 1, alignItems: 'center', justifyContent: 'center' },
  primaryBtn: { flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 8, paddingVertical: 14, borderRadius: 12 },
  primaryBtnText: { color: '#FFF', fontSize: 15, fontWeight: '700' },
  micTrack: { height: 10, borderRadius: 5, borderWidth: 1, overflow: 'hidden' },
  micFill: { height: '100%', borderRadius: 4 },
  secondaryBtn: { flex: 1, alignItems: 'center', paddingVertical: 10, borderRadius: 9, borderWidth: 1 },
  statusHeader: { flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center', padding: 12, borderRadius: 12, borderWidth: 1 },
  statusLeft: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  liveDot: { width: 9, height: 9, borderRadius: 5 },
  callTitle: { fontSize: 14, fontWeight: '700' },
  timer: { fontSize: 12, fontWeight: '600', fontVariant: ['tabular-nums'] },
  stageGrid: { flexDirection: 'row', gap: 10 },
  tile: { flex: 1, alignItems: 'center', justifyContent: 'center', paddingVertical: 22, paddingHorizontal: 10, borderRadius: 14, gap: 10 },
  avatar: { width: 62, height: 62, borderRadius: 31, alignItems: 'center', justifyContent: 'center' },
  avatarLetter: { fontSize: 26, fontWeight: '800' },
  tileName: { fontSize: 13, fontWeight: '700' },
  tileBadges: { flexDirection: 'row', alignItems: 'center', gap: 6, minHeight: 18 },
  badgeText: { fontSize: 11, fontWeight: '700' },
  fpBanner: { flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 6, paddingVertical: 8, borderRadius: 9, borderWidth: 1 },
  fpText: { fontSize: 11.5 },
  pttPad: { flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 8, paddingVertical: 20, borderRadius: 12, borderWidth: 1.5, borderStyle: 'dashed' },
  pttText: { fontSize: 14, fontWeight: '800', letterSpacing: 0.5 },
  dock: { flexDirection: 'row', justifyContent: 'space-evenly', alignItems: 'center', paddingVertical: 14, borderRadius: 18, borderWidth: 1 },
  dockBtn: { width: 52, height: 52, borderRadius: 26, alignItems: 'center', justifyContent: 'center' },
});
