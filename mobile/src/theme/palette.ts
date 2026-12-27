export type ThemeMode = 'oled' | 'slate' | 'light';

export interface StudioPalette {
  mode: ThemeMode;
  canvasBg: string;
  chromeBg: string;
  cardBg: string;
  surfaceBg: string;
  hoverBg: string;
  border: string;
  borderSubtle: string;
  textPrimary: string;
  textMuted: string;
  accent: string;
  accentHover: string;
  accentSoft: string;
  emerald: string;
  emeraldSoft: string;
  amber: string;
  amberSoft: string;
  rose: string;
  roseSoft: string;
  isDark: boolean;
}

export const PALETTES: Record<ThemeMode, StudioPalette> = {
  oled: {
    mode: 'oled',
    canvasBg: '#09090B',
    chromeBg: '#000000',
    cardBg: '#111114',
    surfaceBg: '#17171C',
    hoverBg: '#1C1C22',
    border: '#1D1D22',
    borderSubtle: '#18181D',
    textPrimary: '#F4F4F5',
    textMuted: '#9CA3AF',
    accent: '#3B82F6',
    accentHover: '#60A5FA',
    accentSoft: 'rgba(59, 130, 246, 0.16)',
    emerald: '#10B981',
    emeraldSoft: 'rgba(16, 185, 129, 0.14)',
    amber: '#F59E0B',
    amberSoft: 'rgba(245, 158, 11, 0.14)',
    rose: '#EF4444',
    roseSoft: 'rgba(239, 68, 68, 0.16)',
    isDark: true,
  },
  slate: {
    mode: 'slate',
    canvasBg: '#14161B',
    chromeBg: '#0F1115',
    cardBg: '#1C1F26',
    surfaceBg: '#23272F',
    hoverBg: '#2A2F39',
    border: '#2F3440',
    borderSubtle: '#262A34',
    textPrimary: '#F4F4F6',
    textMuted: '#9CA3AF',
    accent: '#0078D4',
    accentHover: '#1C8EE6',
    accentSoft: 'rgba(0, 120, 212, 0.18)',
    emerald: '#10B981',
    emeraldSoft: 'rgba(16, 185, 129, 0.14)',
    amber: '#F59E0B',
    amberSoft: 'rgba(245, 158, 11, 0.14)',
    rose: '#EF4444',
    roseSoft: 'rgba(239, 68, 68, 0.16)',
    isDark: true,
  },
  light: {
    mode: 'light',
    canvasBg: '#F4F5F7',
    chromeBg: '#FFFFFF',
    cardBg: '#FFFFFF',
    surfaceBg: '#F6F7F9',
    hoverBg: '#EEF0F4',
    border: '#E2E5EA',
    borderSubtle: '#EBEDF1',
    textPrimary: '#111827',
    textMuted: '#6B7280',
    accent: '#0078D4',
    accentHover: '#0066B8',
    accentSoft: 'rgba(0, 120, 212, 0.12)',
    emerald: '#059669',
    emeraldSoft: 'rgba(5, 150, 105, 0.12)',
    amber: '#D97706',
    amberSoft: 'rgba(217, 119, 6, 0.12)',
    rose: '#DC2626',
    roseSoft: 'rgba(220, 38, 38, 0.12)',
    isDark: false,
  },
};
