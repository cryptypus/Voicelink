import React, { useMemo, useRef, useState } from 'react';
import { PanResponder, StyleSheet, Text, View, type LayoutChangeEvent } from 'react-native';
import type { StudioPalette } from '../theme/palette';

interface ControlSliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  formatValue?: (v: number) => string;
  onChange: (v: number) => void;
  palette: StudioPalette;
  disabled?: boolean;
}

export const ControlSlider: React.FC<ControlSliderProps> = ({
  label,
  value,
  min,
  max,
  step = 0.1,
  formatValue,
  onChange,
  palette,
  disabled = false,
}) => {
  const [width, setWidth] = useState(240);
  const widthRef = useRef(240);
  const minRef = useRef(min);
  const maxRef = useRef(max);
  const stepRef = useRef(step);
  const onChangeRef = useRef(onChange);

  widthRef.current = width;
  minRef.current = min;
  maxRef.current = max;
  stepRef.current = step;
  onChangeRef.current = onChange;

  const updateFromX = (x: number) => {
    const w = Math.max(1, widthRef.current);
    const ratio = Math.min(1, Math.max(0, x / w));
    const raw = minRef.current + ratio * (maxRef.current - minRef.current);
    const s = stepRef.current;
    const snapped = Math.round(raw / s) * s;
    const clamped = Math.min(maxRef.current, Math.max(minRef.current, snapped));
    onChangeRef.current(Number(clamped.toFixed(3)));
  };

  const responder = useMemo(
    () =>
      PanResponder.create({
        onStartShouldSetPanResponder: () => !disabled,
        onMoveShouldSetPanResponder: () => !disabled,
        onPanResponderGrant: (e) => updateFromX(e.nativeEvent.locationX),
        onPanResponderMove: (e) => updateFromX(e.nativeEvent.locationX),
      }),
    [disabled]
  );

  const ratio = max > min ? Math.min(1, Math.max(0, (value - min) / (max - min))) : 0;

  const onLayout = (e: LayoutChangeEvent) => {
    setWidth(e.nativeEvent.layout.width);
  };

  return (
    <View style={[styles.wrap, disabled && styles.disabled]}>
      <View style={styles.row}>
        <Text style={[styles.label, { color: palette.textMuted }]}>{label}</Text>
        <Text style={[styles.val, { color: palette.textPrimary }]}>
          {formatValue ? formatValue(value) : value.toFixed(1)}
        </Text>
      </View>
      <View style={styles.touchArea} onLayout={onLayout} {...responder.panHandlers}>
        <View style={[styles.track, { backgroundColor: palette.surfaceBg, borderColor: palette.border }]}>
          <View style={[styles.fill, { width: `${ratio * 100}%`, backgroundColor: palette.accent }]} />
        </View>
        <View
          style={[
            styles.thumb,
            {
              left: `${ratio * 100}%`,
              backgroundColor: palette.textPrimary,
              borderColor: palette.accent,
            },
          ]}
        />
      </View>
    </View>
  );
};

const styles = StyleSheet.create({
  wrap: {
    gap: 4,
  },
  disabled: {
    opacity: 0.45,
  },
  row: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  label: {
    fontSize: 12,
    fontWeight: '500',
  },
  val: {
    fontSize: 12,
    fontWeight: '600',
    fontVariant: ['tabular-nums'],
  },
  touchArea: {
    height: 28,
    justifyContent: 'center',
    position: 'relative',
  },
  track: {
    height: 6,
    borderRadius: 3,
    borderWidth: 1,
    overflow: 'hidden',
  },
  fill: {
    height: '100%',
    borderRadius: 3,
  },
  thumb: {
    position: 'absolute',
    width: 18,
    height: 18,
    borderRadius: 9,
    marginLeft: -9,
    borderWidth: 2,
  },
});
