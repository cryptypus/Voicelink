import React from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { Ionicons } from '@expo/vector-icons';
import type { StudioPalette, ThemeMode } from '../theme/palette';
import type { UiTab } from '../types/voicelink';

interface TopBarProps {
  palette: StudioPalette;
  activeTab: UiTab;
  onSelectTab: (tab: UiTab) => void;
  onCycleTheme: (next: ThemeMode) => void;
  statusColor: string;
  statusLabel: string;
}

const NEXT_THEME: Record<ThemeMode, ThemeMode> = {
  oled: 'slate',
  slate: 'light',
  light: 'oled',
};

const THEME_ICON: Record<ThemeMode, keyof typeof Ionicons.glyphMap> = {
  oled: 'moon',
  slate: 'contrast',
  light: 'sunny',
};

export const TopBar: React.FC<TopBarProps> = ({
  palette,
  activeTab,
  onSelectTab,
  onCycleTheme,
  statusColor,
  statusLabel,
}) => {
  const tabs: { key: UiTab; label: string; icon: keyof typeof Ionicons.glyphMap }[] = [
    { key: 'simple', label: 'Simple', icon: 'flash-outline' },
    { key: 'studio', label: 'Studio', icon: 'options-outline' },
    { key: 'p2p', label: 'P2P Call', icon: 'call-outline' },
  ];

  return (
    <View style={[styles.wrap, { backgroundColor: palette.chromeBg, borderBottomColor: palette.border }]}>
      <View style={styles.brandRow}>
        <View style={styles.brandLeft}>
          <View style={[styles.logoDot, { backgroundColor: palette.accent }]}>
            <Ionicons name="mic" size={14} color="#FFFFFF" />
          </View>
          <View>
            <Text style={[styles.title, { color: palette.textPrimary }]}>VoiceLink</Text>
            <View style={styles.statusRow}>
              <View style={[styles.dot, { backgroundColor: statusColor }]} />
              <Text style={[styles.statusText, { color: palette.textMuted }]}>{statusLabel}</Text>
            </View>
          </View>
        </View>
        <Pressable
          onPress={() => onCycleTheme(NEXT_THEME[palette.mode])}
          style={[styles.iconBtn, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}
        >
          <Ionicons name={THEME_ICON[palette.mode]} size={16} color={palette.textPrimary} />
        </Pressable>
      </View>

      <View style={[styles.tabBar, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
        {tabs.map((t) => {
          const active = activeTab === t.key;
          return (
            <Pressable
              key={t.key}
              onPress={() => onSelectTab(t.key)}
              style={[
                styles.tabBtn,
                active && { backgroundColor: palette.accentSoft, borderColor: palette.accent },
              ]}
            >
              <Ionicons
                name={t.icon}
                size={14}
                color={active ? palette.accent : palette.textMuted}
              />
              <Text
                style={[
                  styles.tabLabel,
                  { color: active ? palette.textPrimary : palette.textMuted },
                ]}
              >
                {t.label}
              </Text>
            </Pressable>
          );
        })}
      </View>
    </View>
  );
};

const styles = StyleSheet.create({
  wrap: {
    paddingHorizontal: 14,
    paddingTop: 8,
    paddingBottom: 10,
    borderBottomWidth: 1,
    gap: 10,
  },
  brandRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
  },
  brandLeft: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
  },
  logoDot: {
    width: 30,
    height: 30,
    borderRadius: 9,
    alignItems: 'center',
    justifyContent: 'center',
  },
  title: {
    fontSize: 16,
    fontWeight: '700',
    letterSpacing: -0.2,
  },
  statusRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    marginTop: 1,
  },
  dot: {
    width: 7,
    height: 7,
    borderRadius: 4,
  },
  statusText: {
    fontSize: 11,
    fontWeight: '500',
  },
  iconBtn: {
    width: 34,
    height: 34,
    borderRadius: 9,
    borderWidth: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  tabBar: {
    flexDirection: 'row',
    padding: 3,
    borderRadius: 11,
    borderWidth: 1,
    gap: 4,
  },
  tabBtn: {
    flex: 1,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 5,
    paddingVertical: 7,
    borderRadius: 8,
    borderWidth: 1,
    borderColor: 'transparent',
  },
  tabLabel: {
    fontSize: 12,
    fontWeight: '600',
  },
});
