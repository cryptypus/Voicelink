import React from 'react';
import { StyleSheet, Switch, Text, View } from 'react-native';
import type { StudioPalette } from '../theme/palette';

interface ToggleRowProps {
  label: string;
  description?: string;
  value: boolean;
  onValueChange: (val: boolean) => void;
  palette: StudioPalette;
}

export const ToggleRow: React.FC<ToggleRowProps> = ({
  label,
  description,
  value,
  onValueChange,
  palette,
}) => (
  <View style={styles.row}>
    <View style={styles.textCol}>
      <Text style={[styles.label, { color: palette.textPrimary }]}>{label}</Text>
      {description ? (
        <Text style={[styles.desc, { color: palette.textMuted }]}>{description}</Text>
      ) : null}
    </View>
    <Switch
      value={value}
      onValueChange={onValueChange}
      trackColor={{ false: palette.surfaceBg, true: palette.accent }}
      thumbColor="#FFFFFF"
    />
  </View>
);

const styles = StyleSheet.create({
  row: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 12,
  },
  textCol: {
    flex: 1,
    gap: 2,
  },
  label: {
    fontSize: 13,
    fontWeight: '600',
  },
  desc: {
    fontSize: 11,
    lineHeight: 15,
  },
});
