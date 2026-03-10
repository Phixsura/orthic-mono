// TODO: The theme system is vestigial - ThemeProvider always returns AURORA_DARK_THEME.
// Either fully implement theme switching or remove this context and inline the constant.

import { createContext, useContext, ReactNode } from 'react';
import { Theme, AURORA_DARK_THEME } from '@/lib/theme';

// Simplified ThemeContext - Always returns Aurora Dark theme
interface ThemeContextType {
  theme: Theme;
  // Keep these for backward compatibility but they're no-ops now
  setPreset: (presetId: string) => void;
  setCustomTheme: (mode: 'light' | 'dark', primaryHue: number, secondaryHue: number) => void;
  previewTheme: (mode: 'light' | 'dark', primaryHue: number, secondaryHue: number) => void;
  commitPreview: () => void;
  cancelPreview: () => void;
  resetToDefault: () => void;
  isPreview: boolean;
}

const ThemeContext = createContext<ThemeContextType | undefined>(undefined);

// No-op functions for backward compatibility
const noop = () => {};

// Hoisted to module scope: all values are static, so no need to recreate on every render
const contextValue: ThemeContextType = {
  theme: AURORA_DARK_THEME,
  setPreset: noop,
  setCustomTheme: noop,
  previewTheme: noop,
  commitPreview: noop,
  cancelPreview: noop,
  resetToDefault: noop,
  isPreview: false,
};

export function ThemeProvider({ children }: { children: ReactNode }) {
  return (
    <ThemeContext.Provider value={contextValue}>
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
