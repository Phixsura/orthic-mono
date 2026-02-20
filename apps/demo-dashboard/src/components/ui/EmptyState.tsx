import React from 'react'
import { cn } from '@/lib/utils'
import { Button } from './Button'
import { Plus } from 'lucide-react'

interface EmptyStateProps {
  icon?: React.ReactNode
  title: string
  description?: string
  actionLabel?: string
  onAction?: () => void
  className?: string
}

export function EmptyState({
  icon,
  title,
  description,
  actionLabel,
  onAction,
  className,
}: EmptyStateProps) {
  return (
    <div className={cn('flex flex-col items-center justify-center py-16 px-4', className)}>
      {icon && (
        <div className="w-16 h-16 rounded-full bg-ink-100 flex items-center justify-center text-ink-400 mb-6">
          {icon}
        </div>
      )}
      <h3 className="text-lg font-semibold text-ink-900 mb-1">{title}</h3>
      {description && (
        <p className="text-sm text-ink-500 text-center max-w-sm mb-6">{description}</p>
      )}
      {actionLabel && onAction && (
        <Button onClick={onAction} icon={<Plus size={18} />}>
          {actionLabel}
        </Button>
      )}
    </div>
  )
}
