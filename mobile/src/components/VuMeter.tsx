import React from 'react';
import { StyleSheet, Text, View } from 'react-native';
import type { StudioPalette } from '../theme/palette';
import { formatDb } from '../types/voicelink';

interface VuMeterProps {
  label: string;
  rms: number;
  peak: number;
  clip?: boolean;
  grDb?: number;
  palette: StudioPalette;
}

export const VuMeter: React.FC<VuMeterProps> = ({
  label,
  rms,
  peak,
  clip = false,
  grDb,
  palette,
}) => {
  const rmsPct = Math.min(100, Math.max(0, rms * 100));
  const peakPct = Math.min(100, Math.max(0, peak * 100));
  const barColor = clip ? palette.rose : peak > 0.72 ? palette.amber : palette.emerald;

  return (
    <View style={styles.wrap}>
      <View style={styles.topRow}>
        <Text style={[styles.label, { color: palette.textMuted }]}>{label}</Text>
        <View style={styles.rightMeta}>
          {typeof grDb === 'number' && grDb > 0.2 ? (
            <Text style={[styles.gr, { color: palette.amber }]}>GR -{grDb.toFixed(1)}dB</Text>
          ) : null}
          {clip ? <Text style={[styles.clip, { color: palette.rose }]}>CLIP</Text> : null}
          <Text style={[styles.db, { color: palette.textPrimary }]}>{formatDb(peak)}</Text>
        </View>
      </View>
      <View style={[styles.track, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}>
        <View style={[styles.fill, { width: `${rmsPct}%`, backgroundColor: barColor }]} />
        {peakPct > 1 ? (
          <View
            style={[
              styles.peakMark,
              { left: `${Math.min(98.5, peakPct)}%`, backgroundColor: palette.textPrimary },
            ]}
          />
        ) : null}
      </View>
    </View>
  );
};

const styles = StyleSheet.create({
  wrap: {
    gap: 4,
  },
  topRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  label: {
    fontSize: 11,
    fontWeight: '600',
  },
  rightMeta: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
  },
  gr: {
    fontSize: 10,
    fontWeight: '700',
  },
  clip: {
    fontSize: 10,
    fontWeight: '800',
  },
  db: {
    fontSize: 10,
    fontVariant: ['tabular-nums'],
    fontWeight: '600',
  },
  track: {
    height: 10,
    borderRadius: 5,
    borderWidth: 1,
    overflow: 'hidden',
    position: 'relative',
  },
  fill: {
    height: '100%',
    borderRadius: 4,
  },
  peakMark: {
    position: 'absolute',
    top: 0,
    bottom: 0,
    width: 2,
    opacity: 0.9,
  },
});
