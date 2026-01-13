import React, { createContext, useContext, useState, useEffect, ReactNode } from 'react'
import { Theme, PRESETS, DEFAULT_THEME, generateTheme } from '@/lib/theme'

interface ThemeContextType {
  theme: Theme
  setTheme: (theme: Theme) => void
  setPreset: (presetId: string) => void
  setCustomTheme: (mode: 'light' | 'dark', primaryHue: number, secondaryHue: number) => void
}

const ThemeContext = createContext<ThemeContextType | undefined>(undefined)

const STORAGE_KEY = 'orthic-theme'

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [theme, setThemeState] = useState<Theme>(DEFAULT_THEME)

  // Load theme from localStorage on mount
  useEffect(() => {
    const stored = localStorage.getItem(STORAGE_KEY)
    if (stored) {
      try {
        const parsed = JSON.parse(stored)
        if (parsed.isCustom && parsed.primaryHue !== undefined) {
          setThemeState(generateTheme(parsed.mode, parsed.primaryHue, parsed.secondaryHue))
        } else if (PRESETS[parsed.id]) {
          setThemeState(PRESETS[parsed.id])
        }
      } catch {
        // Use default
      }
    }
  }, [])

  const setTheme = (newTheme: Theme) => {
    setThemeState(newTheme)
    localStorage.setItem(STORAGE_KEY, JSON.stringify({
      id: newTheme.id,
      mode: newTheme.mode,
      isCustom: newTheme.isCustom,
      primaryHue: newTheme.primaryHue,
      secondaryHue: newTheme.secondaryHue,
    }))
  }

  const setPreset = (presetId: string) => {
    if (PRESETS[presetId]) {
      setTheme(PRESETS[presetId])
    }
  }

  const setCustomTheme = (mode: 'light' | 'dark', primaryHue: number, secondaryHue: number) => {
    setTheme(generateTheme(mode, primaryHue, secondaryHue))
  }

  return (
    <ThemeContext.Provider value={{ theme, setTheme, setPreset, setCustomTheme }}>
      {children}
    </ThemeContext.Provider>
  )
}

export function useTheme() {
  const context = useContext(ThemeContext)
  if (!context) {
    throw new Error('useTheme must be used within a ThemeProvider')
  }
  return context
}
