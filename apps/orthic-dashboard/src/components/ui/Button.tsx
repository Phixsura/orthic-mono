import { forwardRef, ButtonHTMLAttributes } from 'react';
import { cn } from '@/lib/utils';
import { useTheme } from '@/contexts/ThemeContext';
import { Loader2 } from 'lucide-react';

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'link';
  size?: 'sm' | 'md' | 'lg';
  loading?: boolean;
  icon?: React.ReactNode;
  iconPosition?: 'left' | 'right';
}

const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  (
    {
      className,
      variant = 'primary',
      size = 'md',
      loading = false,
      icon,
      iconPosition = 'left',
      disabled,
      children,
      ...props
    },
    ref
  ) => {
    const { theme } = useTheme();

    const getVariantClasses = () => {
      const isLight = theme.mode === 'light';

      switch (variant) {
        case 'primary':
          return cn(
            'text-white',
            `bg-gradient-to-r ${theme.accent_gradient}`,
            'hover:opacity-90 focus:ring-2 focus:ring-offset-2'
          );
        case 'secondary':
          return cn(
            theme.border_base,
            'border',
            isLight
              ? 'bg-white text-zinc-700 hover:bg-zinc-50'
              : 'bg-white/10 text-zinc-200 hover:bg-white/20'
          );
        case 'ghost':
          return cn(
            theme.text_secondary,
            isLight ? 'hover:bg-zinc-100' : 'hover:bg-white/10'
          );
        case 'danger':
          return 'bg-red-500 text-white hover:bg-red-600 focus:ring-red-500';
        case 'link':
          return cn(theme.accent_color, 'underline-offset-4 hover:underline');
        default:
          return '';
      }
    };

    const sizes = {
      sm: 'h-8 px-3 text-xs gap-1.5',
      md: 'h-10 px-4 text-sm gap-2',
      lg: 'h-12 px-6 text-base gap-2.5',
    };

    const isDisabled = disabled || loading;

    return (
      <button
        ref={ref}
        className={cn(
          'inline-flex items-center justify-center rounded-lg font-medium transition-all duration-150',
          'focus:outline-none',
          'disabled:cursor-not-allowed disabled:opacity-50',
          getVariantClasses(),
          sizes[size],
          className
        )}
        disabled={isDisabled}
        {...props}
      >
        {loading && <Loader2 className="h-4 w-4 animate-spin" />}
        {!loading && icon && iconPosition === 'left' && icon}
        {children}
        {!loading && icon && iconPosition === 'right' && icon}
      </button>
    );
  }
);

Button.displayName = 'Button';

export { Button };
