import React from 'react';
import { StyleSheet, View } from 'react-native';
import { SafeAreaProvider, SafeAreaView } from 'react-native-safe-area-context';
import { StatusBar } from 'expo-status-bar';
import { useKeepAwake } from 'expo-keep-awake';
import { PALETTES } from './src/theme/palette';
import { VoiceLinkProvider, useVoiceLink } from './src/state/useVoiceLinkStore';
import { TopBar } from './src/components/TopBar';
import { StatusBanner } from './src/components/StatusBanner';
import { SimpleScreen } from './src/screens/SimpleScreen';
import { StudioScreen } from './src/screens/StudioScreen';
import { P2pCallScreen } from './src/screens/P2pCallScreen';

const VoiceLinkShell: React.FC = () => {
  useKeepAwake();
  const { config, stream, p2p, banner, updateConfig, clearBanner } = useVoiceLink();
  const palette = PALETTES[config.theme];

  let statusColor = palette.textMuted;
  let statusLabel = 'Disconnected';
  if (p2p.state === 'in_call') {
    statusColor = palette.emerald;
    statusLabel = `P2P Call Live • ${p2p.rttMs.toFixed(0)} ms`;
  } else if (stream.state === 'live') {
    statusColor = palette.emerald;
    statusLabel = `Encrypted Live • ${stream.rttMs.toFixed(0)} ms`;
  } else if (stream.state === 'listening' || p2p.state === 'listening') {
    statusColor = palette.accent;
    statusLabel = 'Listening (UDP)';
  } else if (stream.state === 'handshaking' || p2p.state === 'connecting') {
    statusColor = palette.amber;
    statusLabel = 'Handshaking...';
  }

  return (
    <SafeAreaView style={[styles.safe, { backgroundColor: palette.chromeBg }]} edges={['top', 'bottom']}>
      <StatusBar style={palette.isDark ? 'light' : 'dark'} backgroundColor={palette.chromeBg} />
      <TopBar
        palette={palette}
        activeTab={config.uiTab}
        onSelectTab={(uiTab) => updateConfig({ uiTab })}
        onCycleTheme={(theme) => updateConfig({ theme })}
        statusColor={statusColor}
        statusLabel={statusLabel}
      />
      <View style={[styles.body, { backgroundColor: palette.canvasBg }]}>
        {banner ? <StatusBanner banner={banner} palette={palette} onDismiss={clearBanner} /> : null}
        {config.uiTab === 'simple' ? <SimpleScreen palette={palette} /> : null}
        {config.uiTab === 'studio' ? <StudioScreen palette={palette} /> : null}
        {config.uiTab === 'p2p' ? <P2pCallScreen palette={palette} /> : null}
      </View>
    </SafeAreaView>
  );
};

export default function App() {
  return (
    <SafeAreaProvider>
      <VoiceLinkProvider>
        <VoiceLinkShell />
      </VoiceLinkProvider>
    </SafeAreaProvider>
  );
}

const styles = StyleSheet.create({
  safe: { flex: 1 },
  body: { flex: 1 },
});
