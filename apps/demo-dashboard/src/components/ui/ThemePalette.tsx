import React, { useState, useEffect, useRef, useCallback } from 'react'
import { motion, AnimatePresence } from 'framer-motion'
import { Palette, Sun, Moon, Sliders, Grid3X3 } from 'lucide-react'
import { cn } from '@/lib/utils'
import { useTheme } from '@/contexts/ThemeContext'
import { PRESETS, getTailwindColorByHue, generateTheme } from '@/lib/theme'

// Concentric Turntable for custom color selection
function ConcentricTurntable({
  primaryHue,
  secondaryHue,
  onPrimaryChange,
  onSecondaryChange,
}: {
  primaryHue: number
  secondaryHue: number
  onPrimaryChange: (hue: number) => void
  onSecondaryChange: (hue: number) => void
}) {
  const containerRef = useRef<HTMLDivElement>(null)
  const [dragTarget, setDragTarget] = useState<'primary' | 'secondary' | null>(null)
  const [startAngle, setStartAngle] = useState(0)
  const [startHue, setStartHue] = useState(0)
  const [secondaryOffset, setSecondaryOffset] = useState(0)

  const getAngle = (x: number, y: number, rect: DOMRect) => {
    const centerX = rect.left + rect.width / 2
    const centerY = rect.top + rect.height / 2
    let angle = Math.atan2(y - centerY, x - centerX) * (180 / Math.PI)
    angle = angle + 90
    if (angle < 0) angle += 360
    return angle
  }

  const handleMouseDown = (e: React.MouseEvent, target: 'primary' | 'secondary') => {
    if (!containerRef.current) return
    const rect = containerRef.current.getBoundingClientRect()
    const currentAngle = getAngle(e.clientX, e.clientY, rect)

    setDragTarget(target)
    setStartAngle(currentAngle)

    if (target === 'primary') {
      setStartHue(primaryHue)
      setSecondaryOffset(secondaryHue - primaryHue)
    } else {
      setStartHue(secondaryHue)
    }

    e.stopPropagation()
  }

  const handleMouseMove = useCallback(
    (e: MouseEvent) => {
      if (!dragTarget || !containerRef.current) return
      const rect = containerRef.current.getBoundingClientRect()
      const currentAngle = getAngle(e.clientX, e.clientY, rect)

      let delta = currentAngle - startAngle
      if (delta > 180) delta -= 360
      if (delta < -180) delta += 360

      let newHue = Math.round(startHue + delta)
      newHue = ((newHue % 360) + 360) % 360

      if (dragTarget === 'primary') {
        onPrimaryChange(newHue)
        let newSecondary = Math.round(newHue + secondaryOffset)
        newSecondary = ((newSecondary % 360) + 360) % 360
        onSecondaryChange(newSecondary)
      } else {
        onSecondaryChange(newHue)
      }
    },
    [dragTarget, startAngle, startHue, secondaryOffset, onPrimaryChange, onSecondaryChange]
  )

  const handleMouseUp = () => setDragTarget(null)

  useEffect(() => {
    if (dragTarget) {
      window.addEventListener('mousemove', handleMouseMove)
      window.addEventListener('mouseup', handleMouseUp)
    }
    return () => {
      window.removeEventListener('mousemove', handleMouseMove)
      window.removeEventListener('mouseup', handleMouseUp)
    }
  }, [dragTarget, handleMouseMove])

  return (
    <div className="relative w-40 h-40 flex items-center justify-center select-none" ref={containerRef}>
      {/* Outer Ring (Atmosphere) */}
      <div
        className="absolute w-full h-full rounded-full cursor-grab active:cursor-grabbing shadow-xl"
        onMouseDown={(e) => handleMouseDown(e, 'primary')}
        style={{
          background:
            'conic-gradient(from 0deg, #f87171, #fb923c, #fbbf24, #a3e635, #34d399, #22d3ee, #60a5fa, #818cf8, #a78bfa, #f472b6, #f87171)',
          transform: `rotate(${primaryHue}deg)`,
          transition: dragTarget === 'primary' ? 'none' : 'transform 0.3s ease-out',
        }}
      >
        <div className="absolute inset-[20px] bg-white rounded-full"></div>
      </div>

      {/* Outer Thumb */}
      <div
        className="absolute top-1 left-1/2 -translate-x-1/2 w-4 h-4 bg-white rounded-full shadow-md border border-black/10 z-10 pointer-events-none"
        style={{ transform: `rotate(${primaryHue}deg) translateY(-12px) rotate(-${primaryHue}deg)` }}
      >
        <div className="absolute inset-1 rounded-full bg-zinc-100"></div>
      </div>

      {/* Inner Circle (Accent) */}
      <div
        className="absolute w-20 h-20 rounded-full cursor-grab active:cursor-grabbing shadow-[0_0_30px_rgba(0,0,0,0.15)] z-20 ring-4 ring-white"
        onMouseDown={(e) => handleMouseDown(e, 'secondary')}
        style={{
          background:
            'conic-gradient(from 0deg, #f87171, #fb923c, #fbbf24, #a3e635, #34d399, #22d3ee, #60a5fa, #818cf8, #a78bfa, #f472b6, #f87171)',
          transform: `rotate(${secondaryHue}deg)`,
        }}
      >
        <div className="absolute inset-6 bg-white/95 rounded-full shadow-inner flex items-center justify-center">
          <div className={`w-3 h-3 rounded-full ${getTailwindColorByHue(secondaryHue).bg}`}></div>
        </div>
      </div>

      {/* Inner Thumb */}
      <div
        className="absolute w-20 h-20 rounded-full pointer-events-none z-30"
        style={{ transform: `rotate(${secondaryHue}deg)` }}
      >
        <div className="absolute top-0.5 left-1/2 -translate-x-1/2 w-2.5 h-2.5 bg-white rounded-full shadow border border-black/10"></div>
      </div>

      <div className="absolute -bottom-6 flex gap-4 text-[9px] font-bold uppercase tracking-widest text-zinc-400">
        <span className="flex items-center gap-1">
          <Palette size={10} /> 氛围
        </span>
        <span className="flex items-center gap-1">
          <span className="w-1.5 h-1.5 rounded-full bg-gradient-to-r from-violet-500 to-fuchsia-500"></span> 强调
        </span>
      </div>
    </div>
  )
}

interface ThemePaletteProps {
  isOpen: boolean
  onClose: () => void
}

export function ThemePalette({ isOpen, onClose }: ThemePaletteProps) {
  const { theme, setTheme } = useTheme()
  const [showDIY, setShowDIY] = useState(false)
  const [diyMode, setDiyMode] = useState<'light' | 'dark'>('light')
  const [primaryHue, setPrimaryHue] = useState(270)
  const [secondaryHue, setSecondaryHue] = useState(270)

  // Update theme when hues or mode change in DIY mode
  useEffect(() => {
    if (showDIY) {
      setTheme(generateTheme(diyMode, primaryHue, secondaryHue))
    }
  }, [primaryHue, secondaryHue, showDIY, diyMode, setTheme])

  const lightPresets = Object.values(PRESETS).filter((t) => t.mode === 'light')
  const darkPresets = Object.values(PRESETS).filter((t) => t.mode === 'dark')

  return (
    <AnimatePresence>
      {isOpen && (
        <>
          {/* Backdrop */}
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="fixed inset-0 z-40"
            onClick={onClose}
          />

          {/* Palette */}
          <motion.div
            initial={{ opacity: 0, y: 10, scale: 0.95 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 10, scale: 0.95 }}
            transition={{ type: 'spring', stiffness: 400, damping: 30 }}
            className={cn(
              'absolute bottom-16 left-4 w-72 backdrop-blur-[50px] border p-5 rounded-[28px] z-50',
              theme.mode === 'light'
                ? 'bg-white/90 border-white/50 shadow-[0_20px_60px_-10px_rgba(0,0,0,0.1)]'
                : 'bg-black/80 border-white/10 shadow-[0_20px_60px_-10px_rgba(0,0,0,0.4)]'
            )}
          >
            {/* Header */}
            <div className="flex items-center justify-between mb-5">
              <div
                className={cn(
                  'text-[10px] font-bold uppercase tracking-widest',
                  theme.mode === 'light' ? 'text-zinc-400' : 'text-zinc-500'
                )}
              >
                {showDIY ? '自定义调色' : '主题库'}
              </div>
              <button
                onClick={() => setShowDIY(!showDIY)}
                className={cn(
                  'p-2 rounded-full transition-all',
                  theme.mode === 'light'
                    ? 'hover:bg-zinc-100 text-zinc-500 hover:text-zinc-900'
                    : 'hover:bg-white/10 text-zinc-400 hover:text-zinc-100'
                )}
                title={showDIY ? '返回预设' : '自定义调色'}
              >
                {showDIY ? <Grid3X3 size={14} /> : <Sliders size={14} />}
              </button>
            </div>

            {!showDIY ? (
              /* Presets Grid */
              <div className="space-y-4">
                {/* Light Themes */}
                <div>
                  <div
                    className={cn(
                      'text-[9px] font-semibold uppercase tracking-wider mb-2 flex items-center gap-1.5',
                      theme.mode === 'light' ? 'text-zinc-400' : 'text-zinc-500'
                    )}
                  >
                    <Sun size={10} /> 浅色
                  </div>
                  <div className="grid grid-cols-5 gap-2.5">
                    {lightPresets.map((t) => (
                      <button
                        key={t.id}
                        onClick={() => setTheme(t)}
                        className={cn(
                          'group relative w-full aspect-square rounded-full transition-all duration-300',
                          theme.id === t.id
                            ? 'ring-2 ring-offset-2 ring-violet-500 scale-110'
                            : 'hover:scale-110 opacity-80 hover:opacity-100'
                        )}
                        title={t.name}
                      >
                        <div className={`w-full h-full rounded-full ${t.app_bg} border border-black/5 shadow-inner`}></div>
                      </button>
                    ))}
                  </div>
                </div>

                {/* Dark Themes */}
                <div>
                  <div
                    className={cn(
                      'text-[9px] font-semibold uppercase tracking-wider mb-2 flex items-center gap-1.5',
                      theme.mode === 'light' ? 'text-zinc-400' : 'text-zinc-500'
                    )}
                  >
                    <Moon size={10} /> 深色
                  </div>
                  <div className="grid grid-cols-5 gap-2.5">
                    {darkPresets.map((t) => (
                      <button
                        key={t.id}
                        onClick={() => setTheme(t)}
                        className={cn(
                          'group relative w-full aspect-square rounded-full transition-all duration-300',
                          theme.id === t.id
                            ? 'ring-2 ring-offset-2 ring-violet-500 scale-110'
                            : 'hover:scale-110 opacity-80 hover:opacity-100'
                        )}
                        title={t.name}
                      >
                        <div className={`w-full h-full rounded-full ${t.app_bg} border border-white/10 shadow-inner`}></div>
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            ) : (
              /* DIY: Controls */
              <div className="space-y-5">
                {/* Mode Switcher */}
                <div
                  className={cn('flex p-1 rounded-full', theme.mode === 'light' ? 'bg-zinc-100' : 'bg-white/10')}
                >
                  <button
                    onClick={() => setDiyMode('light')}
                    className={cn(
                      'flex-1 flex items-center justify-center py-1.5 rounded-full text-xs font-bold transition-all duration-300',
                      diyMode === 'light'
                        ? 'bg-white shadow-sm text-zinc-900'
                        : 'text-zinc-400 hover:text-zinc-600'
                    )}
                  >
                    <Sun size={12} className="mr-1.5" /> 浅色
                  </button>
                  <button
                    onClick={() => setDiyMode('dark')}
                    className={cn(
                      'flex-1 flex items-center justify-center py-1.5 rounded-full text-xs font-bold transition-all duration-300',
                      diyMode === 'dark'
                        ? 'bg-zinc-800 shadow-sm text-white'
                        : 'text-zinc-400 hover:text-zinc-200'
                    )}
                  >
                    <Moon size={12} className="mr-1.5" /> 深色
                  </button>
                </div>

                {/* Concentric Turntable */}
                <div className="flex justify-center pb-4">
                  <ConcentricTurntable
                    primaryHue={primaryHue}
                    secondaryHue={secondaryHue}
                    onPrimaryChange={setPrimaryHue}
                    onSecondaryChange={setSecondaryHue}
                  />
                </div>
              </div>
            )}
          </motion.div>
        </>
      )}
    </AnimatePresence>
  )
}

// Theme Toggle Button for use in Sidebar
export function ThemeToggleButton() {
  const { theme } = useTheme()
  const [isPaletteOpen, setIsPaletteOpen] = useState(false)

  return (
    <div className="relative">
      <ThemePalette isOpen={isPaletteOpen} onClose={() => setIsPaletteOpen(false)} />

      <button
        onClick={() => setIsPaletteOpen(!isPaletteOpen)}
        className={cn(
          'w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-xs font-medium transition-all duration-300',
          isPaletteOpen ? 'bg-black/5' : '',
          theme.text_secondary,
          theme.sidebar_item_hover
        )}
      >
        <div className="flex items-center gap-2">
          <Palette size={14} />
          <span>主题</span>
        </div>
        {/* Active Theme Dot */}
        <div
          className={`w-3 h-3 rounded-full bg-gradient-to-br ${theme.accent_gradient} shadow-sm ring-2 ring-white/20`}
        ></div>
      </button>
    </div>
  )
}
