import { createContext, useContext, useState, useEffect, ReactNode, useCallback, useRef } from 'react';
import { Theme, PRESETS, DEFAULT_THEME, generateTheme } from '@/lib/theme';

const THEME_STORAGE_KEY = 'orthic_theme';

interface ThemeContextType {
  theme: Theme;
  setPreset: (presetId: string) => void;
  setCustomTheme: (mode: 'light' | 'dark', primaryHue: number, secondaryHue: number) => void;
  previewTheme: (mode: 'light' | 'dark', primaryHue: number, secondaryHue: number) => void;
  commitPreview: () => void;
  cancelPreview: () => void;
  resetToDefault: () => void;
  isPreview: boolean;
}

const ThemeContext = createContext<ThemeContextType | undefined>(undefined);

type StoredTheme = {
  type: 'preset';
  id: string;
} | {
  type: 'custom';
  mode: 'light' | 'dark';
  primaryHue: number;
  secondaryHue: number;
};

function loadTheme(): Theme {
  if (typeof window === 'undefined') return DEFAULT_THEME;

  try {
    const stored = localStorage.getItem(THEME_STORAGE_KEY);
    if (!stored) return DEFAULT_THEME;

    const parsed: StoredTheme = JSON.parse(stored);

    if (parsed.type === 'preset') {
      return PRESETS[parsed.id] || DEFAULT_THEME;
    } else if (parsed.type === 'custom') {
      return generateTheme(parsed.mode, parsed.primaryHue, parsed.secondaryHue);
    }
  } catch {
    // Invalid stored theme, use default
  }

  return DEFAULT_THEME;
}

function saveTheme(stored: StoredTheme) {
  try {
    localStorage.setItem(THEME_STORAGE_KEY, JSON.stringify(stored));
  } catch {
    // Storage unavailable
  }
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [theme, setTheme] = useState<Theme>(DEFAULT_THEME);
  const [isPreview, setIsPreview] = useState(false);
  const savedThemeRef = useRef<Theme | null>(null);
  const previewParamsRef = useRef<{ mode: 'light' | 'dark'; primaryHue: number; secondaryHue: number } | null>(null);

  // Load theme on mount
  useEffect(() => {
    setTheme(loadTheme());
  }, []);

  const setPreset = useCallback((presetId: string) => {
    const preset = PRESETS[presetId];
    if (preset) {
      setTheme(preset);
      saveTheme({ type: 'preset', id: presetId });
      setIsPreview(false);
      savedThemeRef.current = null;
      previewParamsRef.current = null;
    }
  }, []);

  const setCustomTheme = useCallback((mode: 'light' | 'dark', primaryHue: number, secondaryHue: number) => {
    const customTheme = generateTheme(mode, primaryHue, secondaryHue);
    setTheme(customTheme);
    saveTheme({ type: 'custom', mode, primaryHue, secondaryHue });
    setIsPreview(false);
    savedThemeRef.current = null;
    previewParamsRef.current = null;
  }, []);

  // Real-time preview without saving
  const previewTheme = useCallback((mode: 'light' | 'dark', primaryHue: number, secondaryHue: number) => {
    if (!isPreview) {
      savedThemeRef.current = theme;
      setIsPreview(true);
    }
    previewParamsRef.current = { mode, primaryHue, secondaryHue };
    const previewedTheme = generateTheme(mode, primaryHue, secondaryHue);
    setTheme(previewedTheme);
  }, [theme, isPreview]);

  // Commit the preview (save to storage)
  const commitPreview = useCallback(() => {
    if (previewParamsRef.current) {
      const { mode, primaryHue, secondaryHue } = previewParamsRef.current;
      saveTheme({ type: 'custom', mode, primaryHue, secondaryHue });
    }
    setIsPreview(false);
    savedThemeRef.current = null;
    previewParamsRef.current = null;
  }, []);

  // Cancel preview and restore saved theme
  const cancelPreview = useCallback(() => {
    if (savedThemeRef.current) {
      setTheme(savedThemeRef.current);
    }
    setIsPreview(false);
    savedThemeRef.current = null;
    previewParamsRef.current = null;
  }, []);

  const resetToDefault = useCallback(() => {
    setTheme(DEFAULT_THEME);
    localStorage.removeItem(THEME_STORAGE_KEY);
    setIsPreview(false);
    savedThemeRef.current = null;
    previewParamsRef.current = null;
  }, []);

  return (
    <ThemeContext.Provider value={{ theme, setPreset, setCustomTheme, previewTheme, commitPreview, cancelPreview, resetToDefault, isPreview }}>
      {children}
    </ThemeContext.Provider>
  );
}

export function useTheme() {
  const context = useContext(ThemeContext);
  if (!context) {
    throw new Error('useTheme must be used within a ThemeProvider');
  }
  return context;
}

export { ThemeContext };
