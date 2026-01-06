import { useState, useEffect, useRef } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { Palette, X, RotateCcw, Sun, Moon, Check } from 'lucide-react';
import { useTheme } from '@/contexts/ThemeContext';
import { PRESETS } from '@/lib/theme';
import { cn } from '@/lib/utils';

type TabMode = 'presets' | 'diy';

interface HueWheelProps {
  value: number;
  onChange: (hue: number) => void;
  size?: number;
  label: string;
}

function HueWheel({ value, onChange, size = 120, label }: HueWheelProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [isDragging, setIsDragging] = useState(false);

  const calculateHue = (clientX: number, clientY: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return value;

    const rect = canvas.getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    const angle = Math.atan2(clientY - cy, clientX - cx);
    let hue = (angle * 180) / Math.PI + 90;
    if (hue < 0) hue += 360;
    return Math.round(hue);
  };

  const handleStart = (e: React.MouseEvent | React.TouchEvent) => {
    setIsDragging(true);
    const point = 'touches' in e ? e.touches[0] : e;
    onChange(calculateHue(point.clientX, point.clientY));
  };

  const handleMove = (e: MouseEvent | TouchEvent) => {
    if (!isDragging) return;
    const point = 'touches' in e ? e.touches[0] : e;
    onChange(calculateHue(point.clientX, point.clientY));
  };

  const handleEnd = () => setIsDragging(false);

  useEffect(() => {
    if (isDragging) {
      window.addEventListener('mousemove', handleMove);
      window.addEventListener('mouseup', handleEnd);
      window.addEventListener('touchmove', handleMove);
      window.addEventListener('touchend', handleEnd);
      return () => {
        window.removeEventListener('mousemove', handleMove);
        window.removeEventListener('mouseup', handleEnd);
        window.removeEventListener('touchmove', handleMove);
        window.removeEventListener('touchend', handleEnd);
      };
    }
  }, [isDragging]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const centerX = size / 2;
    const centerY = size / 2;
    const outerRadius = size / 2 - 4;
    const innerRadius = outerRadius - 16;

    ctx.clearRect(0, 0, size, size);

    // Draw hue ring
    for (let angle = 0; angle < 360; angle++) {
      const rad = ((angle - 90) * Math.PI) / 180;
      ctx.beginPath();
      ctx.moveTo(centerX + Math.cos(rad) * innerRadius, centerY + Math.sin(rad) * innerRadius);
      ctx.lineTo(centerX + Math.cos(rad) * outerRadius, centerY + Math.sin(rad) * outerRadius);
      ctx.strokeStyle = `hsl(${angle}, 85%, 60%)`;
      ctx.lineWidth = 3;
      ctx.stroke();
    }

    // Draw indicator
    const indicatorAngle = ((value - 90) * Math.PI) / 180;
    const indicatorRadius = (innerRadius + outerRadius) / 2;
    const ix = centerX + Math.cos(indicatorAngle) * indicatorRadius;
    const iy = centerY + Math.sin(indicatorAngle) * indicatorRadius;

    // Outer glow
    ctx.beginPath();
    ctx.arc(ix, iy, 10, 0, Math.PI * 2);
    ctx.fillStyle = `hsla(${value}, 85%, 60%, 0.3)`;
    ctx.fill();

    // Main circle
    ctx.beginPath();
    ctx.arc(ix, iy, 7, 0, Math.PI * 2);
    ctx.fillStyle = `hsl(${value}, 85%, 60%)`;
    ctx.fill();
    ctx.strokeStyle = 'white';
    ctx.lineWidth = 2;
    ctx.stroke();

    // Center preview
    ctx.beginPath();
    ctx.arc(centerX, centerY, innerRadius - 8, 0, Math.PI * 2);
    ctx.fillStyle = `hsl(${value}, 70%, 92%)`;
    ctx.fill();
  }, [value, size]);

  return (
    <div className="flex flex-col items-center gap-2">
      <span className="text-xs font-medium text-zinc-500">{label}</span>
      <canvas
        ref={canvasRef}
        width={size}
        height={size}
        className="cursor-pointer touch-none"
        onMouseDown={handleStart}
        onTouchStart={handleStart}
      />
      <span className="text-xs tabular-nums text-zinc-400">{value}°</span>
    </div>
  );
}

export function ThemePalette() {
  const { theme, setPreset, previewTheme, commitPreview, cancelPreview, resetToDefault, isPreview } = useTheme();
  const [isOpen, setIsOpen] = useState(false);
  const [tab, setTab] = useState<TabMode>('presets');
  const [diyMode, setDiyMode] = useState<'light' | 'dark'>(theme.mode);
  const [primaryHue, setPrimaryHue] = useState(theme.primaryHue ?? 210);
  const [secondaryHue, setSecondaryHue] = useState(theme.secondaryHue ?? 220);

  const lightPresets = Object.values(PRESETS).filter((p) => p.mode === 'light');
  const darkPresets = Object.values(PRESETS).filter((p) => p.mode === 'dark');

  // Real-time preview when DIY values change
  const handlePrimaryHueChange = (hue: number) => {
    setPrimaryHue(hue);
    previewTheme(diyMode, hue, secondaryHue);
  };

  const handleSecondaryHueChange = (hue: number) => {
    setSecondaryHue(hue);
    previewTheme(diyMode, primaryHue, hue);
  };

  const handleDiyModeChange = (mode: 'light' | 'dark') => {
    setDiyMode(mode);
    previewTheme(mode, primaryHue, secondaryHue);
  };

  const handleDiyApply = () => {
    commitPreview();
  };

  const handleClose = () => {
    if (isPreview) {
      cancelPreview();
    }
    setIsOpen(false);
  };

  return (
    <>
      {/* Trigger Button - always visible */}
      <motion.button
        onClick={() => setIsOpen(!isOpen)}
        className={cn(
          'fixed bottom-6 right-6 z-50 flex h-12 w-12 items-center justify-center rounded-full shadow-lg',
          'bg-gradient-to-br from-violet-500 to-fuchsia-500 text-white',
          'hover:from-violet-600 hover:to-fuchsia-600 transition-all'
        )}
        whileHover={{ scale: 1.05 }}
        whileTap={{ scale: 0.95 }}
      >
        <Palette className="h-5 w-5" />
      </motion.button>

      {/* Panel - no backdrop, floating panel */}
      <AnimatePresence>
        {isOpen && (
          <motion.div
            initial={{ opacity: 0, y: 20, scale: 0.95 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 20, scale: 0.95 }}
            transition={{ type: 'spring', duration: 0.3 }}
            className="fixed bottom-24 right-6 z-50 w-80 rounded-2xl bg-white shadow-2xl overflow-hidden border border-zinc-200"
          >
            {/* Header */}
            <div className="flex items-center justify-between px-4 py-3 border-b border-zinc-100">
              <div className="flex items-center gap-2">
                <Palette className="h-4 w-4 text-violet-500" />
                <span className="font-medium text-zinc-800">Theme</span>
              </div>
              <div className="flex items-center gap-1">
                <button
                  onClick={resetToDefault}
                  className="p-1.5 rounded-lg hover:bg-zinc-100 text-zinc-400 hover:text-zinc-600 transition-colors"
                  title="Reset to default"
                >
                  <RotateCcw className="h-4 w-4" />
                </button>
                <button
                  onClick={handleClose}
                  className="p-1.5 rounded-lg hover:bg-zinc-100 text-zinc-400 hover:text-zinc-600 transition-colors"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
            </div>

            {/* Tabs */}
            <div className="flex border-b border-zinc-100">
              <button
                onClick={() => setTab('presets')}
                className={cn(
                  'flex-1 py-2.5 text-sm font-medium transition-colors',
                  tab === 'presets'
                    ? 'text-violet-600 border-b-2 border-violet-500'
                    : 'text-zinc-400 hover:text-zinc-600'
                )}
              >
                Presets
              </button>
              <button
                onClick={() => setTab('diy')}
                className={cn(
                  'flex-1 py-2.5 text-sm font-medium transition-colors',
                  tab === 'diy'
                    ? 'text-violet-600 border-b-2 border-violet-500'
                    : 'text-zinc-400 hover:text-zinc-600'
                )}
              >
                DIY
              </button>
            </div>

            {/* Content */}
            <div className="p-4 max-h-80 overflow-y-auto">
              <AnimatePresence mode="wait">
                {tab === 'presets' ? (
                  <motion.div
                    key="presets"
                    initial={{ opacity: 0, x: -20 }}
                    animate={{ opacity: 1, x: 0 }}
                    exit={{ opacity: 0, x: 20 }}
                    className="space-y-4"
                  >
                    {/* Light Themes */}
                    <div>
                      <div className="flex items-center gap-1.5 mb-2">
                        <Sun className="h-3.5 w-3.5 text-amber-500" />
                        <span className="text-xs font-medium text-zinc-500">Light</span>
                      </div>
                      <div className="grid grid-cols-5 gap-2">
                        {lightPresets.map((preset) => (
                          <button
                            key={preset.id}
                            onClick={() => setPreset(preset.id)}
                            className={cn(
                              'relative w-10 h-10 rounded-lg transition-transform hover:scale-105',
                              preset.app_bg,
                              theme.id === preset.id && 'ring-2 ring-violet-500 ring-offset-2'
                            )}
                            title={preset.name}
                          >
                            {theme.id === preset.id && (
                              <div className="absolute inset-0 flex items-center justify-center bg-white/60 rounded-lg">
                                <Check className="h-4 w-4 text-violet-600" />
                              </div>
                            )}
                          </button>
                        ))}
                      </div>
                    </div>

                    {/* Dark Themes */}
                    <div>
                      <div className="flex items-center gap-1.5 mb-2">
                        <Moon className="h-3.5 w-3.5 text-indigo-400" />
                        <span className="text-xs font-medium text-zinc-500">Dark</span>
                      </div>
                      <div className="grid grid-cols-5 gap-2">
                        {darkPresets.map((preset) => (
                          <button
                            key={preset.id}
                            onClick={() => setPreset(preset.id)}
                            className={cn(
                              'relative w-10 h-10 rounded-lg transition-transform hover:scale-105',
                              preset.app_bg,
                              theme.id === preset.id && 'ring-2 ring-violet-500 ring-offset-2'
                            )}
                            title={preset.name}
                          >
                            {theme.id === preset.id && (
                              <div className="absolute inset-0 flex items-center justify-center bg-black/40 rounded-lg">
                                <Check className="h-4 w-4 text-white" />
                              </div>
                            )}
                          </button>
                        ))}
                      </div>
                    </div>
                  </motion.div>
                ) : (
                  <motion.div
                    key="diy"
                    initial={{ opacity: 0, x: 20 }}
                    animate={{ opacity: 1, x: 0 }}
                    exit={{ opacity: 0, x: -20 }}
                    className="space-y-4"
                  >
                    {/* Mode Toggle */}
                    <div className="flex justify-center gap-2 p-1 bg-zinc-100 rounded-lg">
                      <button
                        onClick={() => handleDiyModeChange('light')}
                        className={cn(
                          'flex items-center gap-1.5 px-3 py-1.5 rounded-md text-sm font-medium transition-all',
                          diyMode === 'light'
                            ? 'bg-white shadow text-zinc-800'
                            : 'text-zinc-500 hover:text-zinc-700'
                        )}
                      >
                        <Sun className="h-3.5 w-3.5" />
                        Light
                      </button>
                      <button
                        onClick={() => handleDiyModeChange('dark')}
                        className={cn(
                          'flex items-center gap-1.5 px-3 py-1.5 rounded-md text-sm font-medium transition-all',
                          diyMode === 'dark'
                            ? 'bg-zinc-800 shadow text-white'
                            : 'text-zinc-500 hover:text-zinc-700'
                        )}
                      >
                        <Moon className="h-3.5 w-3.5" />
                        Dark
                      </button>
                    </div>

                    {/* Color Wheels */}
                    <div className="flex justify-center gap-6">
                      <HueWheel value={primaryHue} onChange={handlePrimaryHueChange} size={100} label="Background" />
                      <HueWheel value={secondaryHue} onChange={handleSecondaryHueChange} size={100} label="Accent" />
                    </div>

                    {/* Save Button */}
                    <button
                      onClick={handleDiyApply}
                      disabled={!isPreview}
                      className={cn(
                        "w-full py-2.5 rounded-lg font-medium text-sm transition-all",
                        isPreview
                          ? "bg-gradient-to-r from-violet-500 to-fuchsia-500 text-white hover:from-violet-600 hover:to-fuchsia-600"
                          : "bg-zinc-200 text-zinc-400 cursor-not-allowed"
                      )}
                    >
                      {isPreview ? "Save Theme" : "Adjust colors to preview"}
                    </button>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>

            {/* Current Theme Info */}
            <div className="px-4 py-2.5 bg-zinc-50 border-t border-zinc-100">
              <div className="flex items-center justify-between">
                <span className="text-xs text-zinc-400">Current:</span>
                <span className="text-xs font-medium text-zinc-600">{theme.name}</span>
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </>
  );
}
