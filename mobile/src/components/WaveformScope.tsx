import React from 'react';
import { StyleSheet, Text, View } from 'react-native';
import Svg, { Line, Rect } from 'react-native-svg';
import type { StudioPalette } from '../theme/palette';

interface WaveformScopeProps {
  bins: number[];
  palette: StudioPalette;
  height?: number;
  label?: string;
}

export const WaveformScope: React.FC<WaveformScopeProps> = ({
  bins,
  palette,
  height = 84,
  label = 'LIVE WAVEFORM SCOPE',
}) => {
  const count = bins.length || 48;
  const viewW = 320;
  const midY = height / 2;
  const step = viewW / count;
  const barW = Math.max(1.5, step * 0.62);

  return (
    <View style={[styles.card, { backgroundColor: palette.cardBg, borderColor: palette.border }]}>
      <View style={styles.header}>
        <Text style={[styles.label, { color: palette.textMuted }]}>{label}</Text>
        <Text style={[styles.meta, { color: palette.accent }]}>48 kHz</Text>
      </View>
      <Svg width="100%" height={height} viewBox={`0 0 ${viewW} ${height}`} preserveAspectRatio="none">
        <Line x1="0" y1={midY} x2={viewW} y2={midY} stroke={palette.border} strokeWidth="1" />
        {bins.map((raw, i) => {
          const v = Math.min(1, Math.max(0, raw));
          const halfH = Math.max(1.2, v * (midY - 6));
          const x = i * step + (step - barW) / 2;
          const color = v > 0.9 ? palette.rose : v > 0.65 ? palette.amber : palette.accent;
          return (
            <Rect
              key={i}
              x={x}
              y={midY - halfH}
              width={barW}
              height={halfH * 2}
              rx={barW / 2}
              fill={color}
              opacity={0.35 + v * 0.65}
            />
          );
        })}
      </Svg>
    </View>
  );
};

const styles = StyleSheet.create({
  card: {
    borderRadius: 12,
    borderWidth: 1,
    padding: 12,
    gap: 8,
  },
  header: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  label: {
    fontSize: 10,
    fontWeight: '700',
    letterSpacing: 0.9,
  },
  meta: {
    fontSize: 10,
    fontWeight: '600',
  },
});
