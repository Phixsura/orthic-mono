import React from 'react'
import { cn } from '@/lib/utils'

interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  label?: string
  error?: string
  hint?: string
  icon?: React.ReactNode
  iconPosition?: 'left' | 'right'
  variant?: 'default' | 'filled' | 'ghost'
}

const Input = React.forwardRef<HTMLInputElement, InputProps>(
  ({ className, label, error, hint, icon, iconPosition = 'left', variant = 'default', type, ...props }, ref) => {
    const variantStyles = {
      default: cn(
        'border border-ink-200 bg-white',
        'focus:border-accent-500 focus:ring-2 focus:ring-accent-500/20'
      ),
      filled: cn(
        'border-transparent bg-ink-100',
        'focus:bg-white focus:border-accent-500 focus:ring-2 focus:ring-accent-500/20'
      ),
      ghost: cn(
        'border-transparent bg-transparent',
        'focus:bg-ink-50 focus:ring-2 focus:ring-accent-500/20'
      ),
    }

    return (
      <div className="w-full">
        {label && (
          <label className="block text-sm font-medium text-ink-700 mb-1.5">
            {label}
          </label>
        )}
        <div className="relative">
          {icon && iconPosition === 'left' && (
            <div className="absolute left-3 top-1/2 -translate-y-1/2 text-ink-400">
              {icon}
            </div>
          )}
          <input
            ref={ref}
            type={type}
            className={cn(
              'w-full rounded-lg px-4 py-2.5 text-sm text-ink-900',
              'placeholder:text-ink-400',
              'transition-all duration-200 ease-apple',
              'focus:outline-none',
              'disabled:opacity-50 disabled:cursor-not-allowed',
              error
                ? 'border-error-500 focus:ring-error-500/20 focus:border-error-500'
                : variantStyles[variant],
              icon && iconPosition === 'left' && 'pl-10',
              icon && iconPosition === 'right' && 'pr-10',
              className
            )}
            {...props}
          />
          {icon && iconPosition === 'right' && (
            <div className="absolute right-3 top-1/2 -translate-y-1/2 text-ink-400">
              {icon}
            </div>
          )}
        </div>
        {error && <p className="mt-1.5 text-xs text-error-500">{error}</p>}
        {hint && !error && <p className="mt-1.5 text-xs text-ink-500">{hint}</p>}
      </div>
    )
  }
)

Input.displayName = 'Input'

interface TextareaProps extends React.TextareaHTMLAttributes<HTMLTextAreaElement> {
  label?: string
  error?: string
  hint?: string
  variant?: 'default' | 'filled'
}

const Textarea = React.forwardRef<HTMLTextAreaElement, TextareaProps>(
  ({ className, label, error, hint, variant = 'default', ...props }, ref) => {
    const variantStyles = {
      default: cn(
        'border border-ink-200 bg-white',
        'focus:border-accent-500 focus:ring-2 focus:ring-accent-500/20'
      ),
      filled: cn(
        'border-transparent bg-ink-100',
        'focus:bg-white focus:border-accent-500 focus:ring-2 focus:ring-accent-500/20'
      ),
    }

    return (
      <div className="w-full">
        {label && (
          <label className="block text-sm font-medium text-ink-700 mb-1.5">
            {label}
          </label>
        )}
        <textarea
          ref={ref}
          className={cn(
            'w-full rounded-lg px-4 py-3 text-sm text-ink-900',
            'placeholder:text-ink-400',
            'transition-all duration-200 ease-apple resize-none',
            'focus:outline-none',
            'disabled:opacity-50 disabled:cursor-not-allowed',
            error
              ? 'border-error-500 focus:ring-error-500/20 focus:border-error-500'
              : variantStyles[variant],
            className
          )}
          {...props}
        />
        {error && <p className="mt-1.5 text-xs text-error-500">{error}</p>}
        {hint && !error && <p className="mt-1.5 text-xs text-ink-500">{hint}</p>}
      </div>
    )
  }
)

Textarea.displayName = 'Textarea'

interface SelectProps extends React.SelectHTMLAttributes<HTMLSelectElement> {
  label?: string
  error?: string
  options: { value: string; label: string }[]
}

const Select = React.forwardRef<HTMLSelectElement, SelectProps>(
  ({ className, label, error, options, ...props }, ref) => {
    return (
      <div className="w-full">
        {label && (
          <label className="block text-sm font-medium text-ink-700 mb-1.5">
            {label}
          </label>
        )}
        <div className="relative">
          <select
            ref={ref}
            className={cn(
              'w-full rounded-lg border bg-white px-4 py-2.5 text-sm text-ink-900',
              'transition-all duration-200 ease-apple appearance-none cursor-pointer',
              'focus:outline-none focus:ring-2 focus:border-transparent',
              'pr-10',
              error
                ? 'border-error-500 focus:ring-error-500/20'
                : 'border-ink-200 focus:ring-accent-500/20 focus:border-accent-500',
              className
            )}
            {...props}
          >
            {options.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
          <div className="absolute right-3 top-1/2 -translate-y-1/2 pointer-events-none">
            <svg className="w-4 h-4 text-ink-400" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M19 9l-7 7-7-7" />
            </svg>
          </div>
        </div>
        {error && <p className="mt-1.5 text-xs text-error-500">{error}</p>}
      </div>
    )
  }
)

Select.displayName = 'Select'

// Search Input - specialized for search
interface SearchInputProps extends Omit<InputProps, 'icon' | 'iconPosition'> {
  onSearch?: (value: string) => void
}

const SearchInput = React.forwardRef<HTMLInputElement, SearchInputProps>(
  ({ className, onSearch, ...props }, ref) => {
    return (
      <Input
        ref={ref}
        type="search"
        variant="filled"
        icon={
          <svg className="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
          </svg>
        }
        iconPosition="left"
        className={cn('bg-ink-100', className)}
        {...props}
      />
    )
  }
)

SearchInput.displayName = 'SearchInput'

export { Input, Textarea, Select, SearchInput }
