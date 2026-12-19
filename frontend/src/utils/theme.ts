/**
 * Chairbook UI Theme Registry (5 curated high-contrast themes).
 * Persists user preference in localStorage and applies `data-theme` to <html>.
 * Note: @media print always overrides to crisp black-on-white paper.
 */

export type ThemeId = 'linen' | 'sage' | 'slate' | 'sand' | 'night';

export interface ThemeDef {
  id: ThemeId;
  label: string;
  description: string;
  swatchBg: string;
  swatchAccent: string;
}

export const THEME_STORAGE_KEY = 'chairbook.theme';

export const THEMES: ThemeDef[] = [
  { id: 'linen', label: 'Linen', description: 'Warm linen & muted indigo (Default)', swatchBg: '#f7f4ee', swatchAccent: '#3f4e7a' },
  { id: 'sage', label: 'Sage', description: 'Mint stone & deep eucalyptus', swatchBg: '#eef4f0', swatchAccent: '#2b6150' },
  { id: 'slate', label: 'Ocean', description: 'Cool cloud mist & steel blue', swatchBg: '#eef3f8', swatchAccent: '#27547d' },
  { id: 'sand', label: 'Sand', description: 'Soft sandstone & warm terracotta', swatchBg: '#f8f2ea', swatchAccent: '#8a4b29' },
  { id: 'night', label: 'Night', description: 'Calm charcoal dark & periwinkle', swatchBg: '#1c222b', swatchAccent: '#7c93d6' },
];

export function isValidTheme(value: string | null | undefined): value is ThemeId {
  return THEMES.some((t) => t.id === value);
}

export function getSavedTheme(): ThemeId {
  try {
    const raw = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (isValidTheme(raw)) return raw;
  } catch {
    // Ignore storage access errors in restricted browsers.
  }
  return 'linen';
}

export function applyTheme(theme: ThemeId): void {
  document.documentElement.setAttribute('data-theme', theme);
  try {
    window.localStorage.setItem(THEME_STORAGE_KEY, theme);
  } catch {
    // Ignore storage write errors.
  }
}
