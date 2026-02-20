import React from 'react'
import { cn } from '@/lib/utils'
import { useTheme } from '@/contexts/ThemeContext'

interface PageHeaderProps {
  title: React.ReactNode
  description?: React.ReactNode
  action?: React.ReactNode
  tabs?: React.ReactNode
  gradient?: boolean
  className?: string
}

export function PageHeader({
  title,
  description,
  action,
  tabs,
  gradient = false,
  className,
}: PageHeaderProps) {
  const { theme } = useTheme()

  return (
    <div className={cn('mb-8', className)}>
      <div className="flex items-start justify-between mb-4">
        <div>
          <h1
            className={cn(
              'text-2xl font-bold tracking-tight',
              gradient
                ? `bg-gradient-to-r bg-clip-text text-transparent ${theme.accent_gradient}`
                : theme.text_primary
            )}
          >
            {title}
          </h1>
          {description && <p className={cn('mt-1.5 text-sm max-w-2xl', theme.text_secondary)}>{description}</p>}
        </div>
        {action && <div className="flex items-center gap-3">{action}</div>}
      </div>
      {tabs}
    </div>
  )
}

// Section Header - for smaller sections within a page
interface SectionHeaderProps {
  title: string
  description?: string
  action?: React.ReactNode
  className?: string
}

export function SectionHeader({ title, description, action, className }: SectionHeaderProps) {
  const { theme } = useTheme()

  return (
    <div className={cn('flex items-center justify-between mb-4', className)}>
      <div>
        <h2 className={cn('text-lg font-semibold', theme.text_primary)}>{title}</h2>
        {description && <p className={cn('mt-0.5 text-sm', theme.text_secondary)}>{description}</p>}
      </div>
      {action}
    </div>
  )
}
