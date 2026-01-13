import React from 'react'
import { cn } from '@/lib/utils'
import { Loader2 } from 'lucide-react'

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'accent'
  size?: 'sm' | 'md' | 'lg'
  loading?: boolean
  icon?: React.ReactNode
  iconPosition?: 'left' | 'right'
  glow?: boolean
}

const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  (
    {
      className,
      children,
      variant = 'primary',
      size = 'md',
      loading = false,
      disabled,
      icon,
      iconPosition = 'left',
      glow = false,
      ...props
    },
    ref
  ) => {
    const variants = {
      primary: cn(
        'bg-gradient-to-b from-accent-500 to-accent-600 text-white',
        'shadow-sm hover:shadow-md',
        'hover:from-accent-600 hover:to-accent-700',
        'focus:ring-accent-500/40',
        'active:from-accent-700 active:to-accent-800'
      ),
      secondary: cn(
        'bg-white text-ink-700 border border-ink-200',
        'hover:bg-ink-50 hover:border-ink-300',
        'focus:ring-ink-200'
      ),
      ghost: cn(
        'bg-transparent text-ink-600',
        'hover:bg-ink-100/80 hover:text-ink-900',
        'focus:ring-ink-200'
      ),
      danger: cn(
        'bg-gradient-to-b from-error-500 to-error-600 text-white',
        'shadow-sm hover:shadow-md',
        'hover:from-error-600 hover:to-error-600',
        'focus:ring-error-500/40'
      ),
      accent: cn(
        'bg-gradient-to-r from-accent-500 via-accent-600 to-accent-700 text-white',
        'shadow-md hover:shadow-lg',
        'focus:ring-accent-500/40'
      ),
    }

    const sizes = {
      sm: 'px-3 py-1.5 text-xs gap-1.5 rounded-md',
      md: 'px-4 py-2.5 text-sm gap-2 rounded-lg',
      lg: 'px-6 py-3 text-base gap-2.5 rounded-xl',
    }

    const iconSizes = {
      sm: 14,
      md: 16,
      lg: 18,
    }

    return (
      <button
        ref={ref}
        className={cn(
          'inline-flex items-center justify-center font-medium',
          'transition-all duration-200 ease-apple',
          'focus:outline-none focus:ring-2 focus:ring-offset-2',
          'disabled:opacity-50 disabled:cursor-not-allowed disabled:pointer-events-none',
          'active:scale-[0.98]',
          variants[variant],
          sizes[size],
          glow && 'shadow-glow hover:shadow-glow-lg',
          className
        )}
        disabled={disabled || loading}
        {...props}
      >
        {loading && (
          <Loader2
            className="animate-spin"
            size={iconSizes[size]}
          />
        )}
        {!loading && icon && iconPosition === 'left' && icon}
        {children}
        {!loading && icon && iconPosition === 'right' && icon}
      </button>
    )
  }
)

Button.displayName = 'Button'

// Icon Button - compact version for toolbars
interface IconButtonProps extends Omit<ButtonProps, 'icon' | 'iconPosition' | 'children'> {
  icon: React.ReactNode
  label?: string
}

const IconButton = React.forwardRef<HTMLButtonElement, IconButtonProps>(
  ({ className, variant = 'ghost', size = 'md', label, icon, ...props }, ref) => {
    const sizes = {
      sm: 'p-1.5',
      md: 'p-2',
      lg: 'p-2.5',
    }

    return (
      <button
        ref={ref}
        aria-label={label}
        className={cn(
          'inline-flex items-center justify-center rounded-lg',
          'transition-all duration-200 ease-apple',
          'focus:outline-none focus:ring-2 focus:ring-offset-2',
          'disabled:opacity-50 disabled:cursor-not-allowed',
          'active:scale-95',
          variant === 'ghost' && 'text-ink-500 hover:text-ink-900 hover:bg-ink-100/80',
          variant === 'secondary' && 'text-ink-600 bg-white border border-ink-200 hover:bg-ink-50',
          variant === 'primary' && 'text-white bg-accent-500 hover:bg-accent-600',
          variant === 'danger' && 'text-ink-500 hover:text-error-600 hover:bg-error-50',
          sizes[size],
          className
        )}
        {...props}
      >
        {icon}
      </button>
    )
  }
)

IconButton.displayName = 'IconButton'

export { Button, IconButton }
