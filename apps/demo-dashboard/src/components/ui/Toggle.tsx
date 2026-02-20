import React from 'react'
import { motion } from 'framer-motion'
import { cn } from '@/lib/utils'

interface ToggleProps {
  checked: boolean
  onChange: (checked: boolean) => void
  disabled?: boolean
  size?: 'sm' | 'md'
  className?: string
}

const sizes = {
  sm: {
    track: 'w-9 h-5',
    thumb: 'w-4 h-4',
    translate: 16,
  },
  md: {
    track: 'w-11 h-6',
    thumb: 'w-5 h-5',
    translate: 20,
  },
}

export function Toggle({
  checked,
  onChange,
  disabled = false,
  size = 'md',
  className,
}: ToggleProps) {
  const sizeConfig = sizes[size]

  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cn(
        'relative inline-flex flex-shrink-0 cursor-pointer rounded-full border-2 border-transparent',
        'transition-colors duration-200 ease-apple',
        'focus:outline-none focus:ring-2 focus:ring-accent-500/40 focus:ring-offset-2',
        sizeConfig.track,
        checked ? 'bg-accent-500' : 'bg-ink-200',
        disabled && 'opacity-50 cursor-not-allowed',
        className
      )}
    >
      <motion.span
        aria-hidden="true"
        animate={{ x: checked ? sizeConfig.translate : 0 }}
        transition={{ type: 'spring', stiffness: 500, damping: 30 }}
        className={cn(
          'pointer-events-none inline-block transform rounded-full bg-white shadow-sm',
          sizeConfig.thumb
        )}
      />
    </button>
  )
}

// Toggle with label
interface LabeledToggleProps extends ToggleProps {
  label: string
  description?: string
}

export function LabeledToggle({
  label,
  description,
  ...props
}: LabeledToggleProps) {
  return (
    <div className="flex items-start justify-between py-3">
      <div className="flex-1 mr-4">
        <p className="text-sm font-medium text-ink-900">{label}</p>
        {description && (
          <p className="text-sm text-ink-500 mt-0.5">{description}</p>
        )}
      </div>
      <Toggle {...props} />
    </div>
  )
}
