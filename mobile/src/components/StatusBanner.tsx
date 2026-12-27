import React from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { Ionicons } from '@expo/vector-icons';
import type { BannerEvent } from '../../modules/voicelink-native';
import type { StudioPalette } from '../theme/palette';

interface StatusBannerProps {
  banner: BannerEvent;
  palette: StudioPalette;
  onDismiss: () => void;
}

export const StatusBanner: React.FC<StatusBannerProps> = ({ banner, palette, onDismiss }) => {
  const color =
    banner.level === 'success'
      ? palette.emerald
      : banner.level === 'warning'
        ? palette.amber
        : banner.level === 'error'
          ? palette.rose
          : palette.accent;
  const bg =
    banner.level === 'success'
      ? palette.emeraldSoft
      : banner.level === 'warning'
        ? palette.amberSoft
        : banner.level === 'error'
          ? palette.roseSoft
          : palette.accentSoft;
  const icon: keyof typeof Ionicons.glyphMap =
    banner.level === 'success'
      ? 'checkmark-circle'
      : banner.level === 'warning'
        ? 'warning'
        : banner.level === 'error'
          ? 'alert-circle'
          : 'information-circle';

  return (
    <View style={[styles.container, { backgroundColor: bg, borderColor: color }]}>
      <Ionicons name={icon} size={16} color={color} style={styles.icon} />
      <Text style={[styles.text, { color: palette.textPrimary }]}>{banner.message}</Text>
      <Pressable onPress={onDismiss} hitSlop={8}>
        <Ionicons name="close" size={16} color={palette.textMuted} />
      </Pressable>
    </View>
  );
};

const styles = StyleSheet.create({
  container: {
    flexDirection: 'row',
    alignItems: 'flex-start',
    marginHorizontal: 14,
    marginTop: 10,
    paddingHorizontal: 11,
    paddingVertical: 9,
    borderRadius: 10,
    borderWidth: 1,
    gap: 8,
  },
  icon: {
    marginTop: 1,
  },
  text: {
    flex: 1,
    fontSize: 12,
    lineHeight: 16,
  },
});
