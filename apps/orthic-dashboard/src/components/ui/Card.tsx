import { HTMLAttributes, forwardRef } from 'react';
import { cn } from '@/lib/utils';
import { useTheme } from '@/contexts/ThemeContext';

export interface CardProps extends HTMLAttributes<HTMLDivElement> {
  padding?: 'none' | 'sm' | 'md' | 'lg';
}

const Card = forwardRef<HTMLDivElement, CardProps>(({ className, padding = 'md', children, ...props }, ref) => {
  const { theme } = useTheme();

  const paddings = {
    none: '',
    sm: 'p-4',
    md: 'p-6',
    lg: 'p-8',
  };

  return (
    <div
      ref={ref}
      className={cn(
        'rounded-xl border transition-colors duration-300',
        theme.border_base,
        theme.mode === 'light'
          ? 'bg-white/90 backdrop-blur-sm shadow-sm'
          : 'bg-white/5 backdrop-blur-sm',
        paddings[padding],
        className
      )}
      {...props}
    >
      {children}
    </div>
  );
});

Card.displayName = 'Card';

// Card Header
interface CardHeaderProps extends HTMLAttributes<HTMLDivElement> {
  title: string;
  description?: string;
  action?: React.ReactNode;
}

const CardHeader = forwardRef<HTMLDivElement, CardHeaderProps>(
  ({ className, title, description, action, ...props }, ref) => {
    const { theme } = useTheme();

    return (
      <div ref={ref} className={cn('flex items-start justify-between', className)} {...props}>
        <div>
          <h3 className={cn('text-lg font-semibold', theme.text_primary)}>{title}</h3>
          {description && <p className={cn('mt-1 text-sm', theme.text_secondary)}>{description}</p>}
        </div>
        {action && <div>{action}</div>}
      </div>
    );
  }
);

CardHeader.displayName = 'CardHeader';

export { Card, CardHeader };
