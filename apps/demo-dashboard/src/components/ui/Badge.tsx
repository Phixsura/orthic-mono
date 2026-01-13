import React from 'react'
import { cn } from '@/lib/utils'
import { useTheme } from '@/contexts/ThemeContext'

interface BadgeProps {
  children: React.ReactNode
  variant?: 'success' | 'warning' | 'danger' | 'error' | 'info' | 'neutral' | 'secondary' | 'accent'
  size?: 'sm' | 'md' | 'lg'
  dot?: boolean
  glow?: boolean
  className?: string
}

const variantsLight = {
  success: 'bg-emerald-50 text-emerald-600 border-emerald-100',
  warning: 'bg-amber-50 text-amber-600 border-amber-100',
  danger: 'bg-rose-50 text-rose-600 border-rose-100',
  error: 'bg-rose-50 text-rose-600 border-rose-100',
  info: 'bg-blue-50 text-blue-600 border-blue-100',
  neutral: 'bg-zinc-100 text-zinc-600 border-zinc-200',
  secondary: 'bg-zinc-100 text-zinc-500 border-zinc-200',
  accent: 'bg-violet-50 text-violet-600 border-violet-100',
}

const variantsDark = {
  success: 'bg-emerald-500/20 text-emerald-400 border-emerald-500/30',
  warning: 'bg-amber-500/20 text-amber-400 border-amber-500/30',
  danger: 'bg-rose-500/20 text-rose-400 border-rose-500/30',
  error: 'bg-rose-500/20 text-rose-400 border-rose-500/30',
  info: 'bg-blue-500/20 text-blue-400 border-blue-500/30',
  neutral: 'bg-zinc-700 text-zinc-300 border-zinc-600',
  secondary: 'bg-zinc-700 text-zinc-400 border-zinc-600',
  accent: 'bg-violet-500/20 text-violet-400 border-violet-500/30',
}

const sizes = {
  sm: 'px-2 py-0.5 text-[10px]',
  md: 'px-2.5 py-0.5 text-xs',
  lg: 'px-3 py-1 text-sm',
}

const dotColorsLight = {
  success: 'bg-emerald-500',
  warning: 'bg-amber-500',
  danger: 'bg-rose-500',
  error: 'bg-rose-500',
  info: 'bg-blue-500',
  neutral: 'bg-zinc-400',
  secondary: 'bg-zinc-400',
  accent: 'bg-violet-500',
}

const dotColorsDark = {
  success: 'bg-emerald-400',
  warning: 'bg-amber-400',
  danger: 'bg-rose-400',
  error: 'bg-rose-400',
  info: 'bg-blue-400',
  neutral: 'bg-zinc-400',
  secondary: 'bg-zinc-400',
  accent: 'bg-violet-400',
}

export function Badge({
  children,
  variant = 'neutral',
  size = 'md',
  dot = false,
  glow = false,
  className,
}: BadgeProps) {
  const { theme } = useTheme()
  const variants = theme.mode === 'light' ? variantsLight : variantsDark
  const dotColors = theme.mode === 'light' ? dotColorsLight : dotColorsDark

  return (
    <span
      className={cn(
        'inline-flex items-center gap-1.5 rounded-full font-medium border',
        'transition-colors duration-150',
        variants[variant],
        sizes[size],
        glow && variant === 'accent' && 'shadow-glow',
        className
      )}
    >
      {dot && (
        <span
          className={cn('rounded-full animate-pulse', size === 'sm' ? 'w-1 h-1' : 'w-1.5 h-1.5', dotColors[variant])}
        />
      )}
      {children}
    </span>
  )
}

// Status badge with predefined states
interface StatusBadgeProps {
  status: 'active' | 'inactive' | 'error' | 'pending' | 'success' | 'processing'
  className?: string
  showLabel?: boolean
}

const statusConfig = {
  active: { variant: 'success' as const, label: '活跃', dot: true },
  inactive: { variant: 'neutral' as const, label: '未活跃', dot: true },
  error: { variant: 'danger' as const, label: '错误', dot: true },
  pending: { variant: 'warning' as const, label: '待处理', dot: true },
  success: { variant: 'success' as const, label: '成功', dot: false },
  processing: { variant: 'info' as const, label: '处理中', dot: true },
}

export function StatusBadge({ status, className, showLabel = true }: StatusBadgeProps) {
  const config = statusConfig[status]
  return (
    <Badge variant={config.variant} dot={config.dot} className={className}>
      {showLabel ? config.label : null}
    </Badge>
  )
}

// Count Badge - for showing numbers
interface CountBadgeProps {
  count: number
  max?: number
  variant?: 'accent' | 'error' | 'neutral'
  className?: string
}

export function CountBadge({ count, max = 99, variant = 'accent', className }: CountBadgeProps) {
  const { theme } = useTheme()
  const displayCount = count > max ? `${max}+` : count

  return (
    <span
      className={cn(
        'inline-flex items-center justify-center min-w-[20px] h-5 px-1.5 rounded-full text-xs font-semibold',
        variant === 'accent' && 'bg-violet-500 text-white',
        variant === 'error' && 'bg-rose-500 text-white',
        variant === 'neutral' && (theme.mode === 'light' ? 'bg-zinc-200 text-zinc-600' : 'bg-zinc-700 text-zinc-300'),
        className
      )}
    >
      {displayCount}
    </span>
  )
}

// Tag - for categories and filters
interface TagProps {
  children: React.ReactNode
  onRemove?: () => void
  className?: string
}

export function Tag({ children, onRemove, className }: TagProps) {
  const { theme } = useTheme()

  return (
    <span
      className={cn(
        'inline-flex items-center gap-1 px-2 py-1 rounded-lg text-xs font-medium',
        theme.mode === 'light'
          ? 'bg-zinc-100 text-zinc-700 border border-zinc-200'
          : 'bg-zinc-800 text-zinc-300 border border-zinc-700',
        className
      )}
    >
      {children}
      {onRemove && (
        <button
          onClick={onRemove}
          className={cn(
            'ml-0.5 p-0.5 rounded transition-colors',
            theme.mode === 'light' ? 'hover:bg-zinc-200' : 'hover:bg-zinc-700'
          )}
        >
          <svg className="w-3 h-3" fill="none" viewBox="0 0 24 24" stroke="currentColor">
            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M6 18L18 6M6 6l12 12" />
          </svg>
        </button>
      )}
    </span>
  )
}
