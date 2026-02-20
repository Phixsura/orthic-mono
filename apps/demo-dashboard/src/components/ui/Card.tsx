import React from 'react'
import { cn } from '@/lib/utils'
import { useTheme } from '@/contexts/ThemeContext'

interface CardProps {
  children: React.ReactNode
  className?: string
  hover?: boolean
  elevated?: boolean
  accent?: boolean
  glass?: boolean
  onClick?: () => void
}

export function Card({
  children,
  className,
  hover = false,
  elevated = false,
  accent = false,
  glass = false,
  onClick,
}: CardProps) {
  const { theme } = useTheme()

  return (
    <div
      className={cn(
        'rounded-xl border transition-colors duration-300',
        // Base styles - now theme-aware
        glass
          ? theme.mode === 'light'
            ? 'bg-white/70 backdrop-blur-xl border-white/20'
            : 'bg-white/5 backdrop-blur-xl border-white/10'
          : accent
          ? theme.mode === 'light'
            ? 'bg-gradient-to-br from-violet-50/50 to-white border-violet-200/60'
            : 'bg-gradient-to-br from-violet-500/10 to-transparent border-violet-500/20'
          : theme.mode === 'light'
          ? 'bg-white border-zinc-200/60'
          : 'bg-zinc-900/40 backdrop-blur-xl border-white/5',
        // Shadow
        elevated
          ? theme.mode === 'light' ? 'shadow-md' : 'shadow-2xl shadow-black/20'
          : theme.mode === 'light' ? 'shadow-xs' : 'shadow-none',
        // Hover effect
        hover && cn(
          'transition-all duration-300 ease-apple cursor-pointer',
          theme.mode === 'light'
            ? 'hover:border-zinc-300/60 hover:shadow-lg hover:-translate-y-0.5'
            : 'hover:border-white/10 hover:bg-white/10 hover:-translate-y-0.5',
          'active:scale-[0.99] active:translate-y-0'
        ),
        onClick && !hover && 'cursor-pointer',
        className
      )}
      onClick={onClick}
    >
      {children}
    </div>
  )
}

interface CardHeaderProps {
  children: React.ReactNode
  className?: string
  action?: React.ReactNode
  bordered?: boolean
}

export function CardHeader({ children, className, action, bordered = false }: CardHeaderProps) {
  const { theme } = useTheme()

  return (
    <div
      className={cn(
        'flex items-center justify-between px-6 py-4',
        bordered && (theme.mode === 'light' ? 'border-b border-zinc-100' : 'border-b border-white/5'),
        className
      )}
    >
      <div className="flex-1 min-w-0">{children}</div>
      {action && <div className="ml-4 flex-shrink-0">{action}</div>}
    </div>
  )
}

interface CardTitleProps {
  children: React.ReactNode
  className?: string
  gradient?: boolean
}

export function CardTitle({ children, className, gradient = false }: CardTitleProps) {
  const { theme } = useTheme()

  return (
    <h3
      className={cn(
        'text-lg font-semibold tracking-tight',
        gradient
          ? `bg-gradient-to-r bg-clip-text text-transparent ${theme.accent_gradient}`
          : theme.text_primary,
        className
      )}
    >
      {children}
    </h3>
  )
}

interface CardDescriptionProps {
  children: React.ReactNode
  className?: string
}

export function CardDescription({ children, className }: CardDescriptionProps) {
  const { theme } = useTheme()
  return <p className={cn('text-sm mt-0.5', theme.text_secondary, className)}>{children}</p>
}

interface CardContentProps {
  children: React.ReactNode
  className?: string
}

export function CardContent({ children, className }: CardContentProps) {
  return <div className={cn('px-6 pb-6', className)}>{children}</div>
}

interface CardFooterProps {
  children: React.ReactNode
  className?: string
}

export function CardFooter({ children, className }: CardFooterProps) {
  const { theme } = useTheme()

  return (
    <div
      className={cn(
        'px-6 py-4 rounded-b-xl',
        theme.mode === 'light'
          ? 'bg-zinc-50/50 border-t border-zinc-100'
          : 'bg-white/5 border-t border-white/5',
        className
      )}
    >
      {children}
    </div>
  )
}

// Stat Card for metrics display
interface StatCardProps {
  title: string
  value: string | number
  trend?: {
    value: string
    direction: 'up' | 'down' | 'neutral'
  }
  subtitle?: string
  icon?: React.ReactNode
  iconColor?: 'accent' | 'success' | 'warning' | 'error' | 'info'
  className?: string
}

const iconColorStylesLight = {
  accent: 'bg-violet-100 text-violet-600',
  success: 'bg-emerald-100 text-emerald-600',
  warning: 'bg-amber-100 text-amber-600',
  error: 'bg-rose-100 text-rose-600',
  info: 'bg-blue-100 text-blue-600',
}

const iconColorStylesDark = {
  accent: 'bg-violet-500/20 text-violet-400',
  success: 'bg-emerald-500/20 text-emerald-400',
  warning: 'bg-amber-500/20 text-amber-400',
  error: 'bg-rose-500/20 text-rose-400',
  info: 'bg-blue-500/20 text-blue-400',
}

const trendColorsLight = {
  up: 'text-emerald-600',
  down: 'text-rose-500',
  neutral: 'text-zinc-500',
}

const trendColorsDark = {
  up: 'text-emerald-400',
  down: 'text-rose-400',
  neutral: 'text-zinc-400',
}

const trendIcons = {
  up: '↑',
  down: '↓',
  neutral: '→',
}

export function StatCard({
  title,
  value,
  trend,
  subtitle,
  icon,
  iconColor = 'accent',
  className,
}: StatCardProps) {
  const { theme } = useTheme()
  const iconStyles = theme.mode === 'light' ? iconColorStylesLight : iconColorStylesDark
  const trendColors = theme.mode === 'light' ? trendColorsLight : trendColorsDark

  return (
    <Card elevated className={cn('p-6', className)}>
      <div className="flex items-start justify-between">
        <div className="flex-1 min-w-0">
          <p className={cn('text-sm font-medium', theme.text_secondary)}>{title}</p>
          <p className={cn('mt-2 text-3xl font-bold tracking-tight', theme.text_primary)}>{value}</p>
          <div className="mt-2 flex items-center gap-2">
            {trend && (
              <span className={cn('text-sm font-medium flex items-center gap-0.5', trendColors[trend.direction])}>
                <span>{trendIcons[trend.direction]}</span>
                <span>{trend.value}</span>
              </span>
            )}
            {subtitle && <span className={cn('text-xs', theme.text_tertiary)}>{subtitle}</span>}
          </div>
        </div>
        {icon && <div className={cn('p-3 rounded-xl', iconStyles[iconColor])}>{icon}</div>}
      </div>
    </Card>
  )
}

// Feature Card - for showcasing features
interface FeatureCardProps {
  icon: React.ReactNode
  title: string
  description: string
  className?: string
}

export function FeatureCard({ icon, title, description, className }: FeatureCardProps) {
  const { theme } = useTheme()

  return (
    <Card hover className={cn('p-6', className)}>
      <div
        className={cn(
          'p-3 w-fit rounded-xl mb-4',
          theme.mode === 'light'
            ? 'bg-gradient-to-br from-violet-100 to-violet-50 text-violet-600'
            : 'bg-gradient-to-br from-violet-500/20 to-violet-500/10 text-violet-400'
        )}
      >
        {icon}
      </div>
      <h3 className={cn('font-semibold mb-1', theme.text_primary)}>{title}</h3>
      <p className={cn('text-sm', theme.text_secondary)}>{description}</p>
    </Card>
  )
}
