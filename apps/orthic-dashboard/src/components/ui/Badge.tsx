import { HTMLAttributes, forwardRef } from 'react';
import { cn } from '@/lib/utils';

export interface BadgeProps extends HTMLAttributes<HTMLSpanElement> {
  variant?: 'default' | 'success' | 'warning' | 'error' | 'info';
  size?: 'sm' | 'md';
}

const Badge = forwardRef<HTMLSpanElement, BadgeProps>(
  ({ className, variant = 'default', size = 'md', children, ...props }, ref) => {
    const variants = {
      default: 'bg-gray-100 text-gray-700 dark:bg-gray-700 dark:text-gray-300',
      success: 'bg-success-50 text-success-600 dark:bg-success-500/10 dark:text-success-500',
      warning: 'bg-warning-50 text-warning-600 dark:bg-warning-500/10 dark:text-warning-500',
      error: 'bg-error-50 text-error-600 dark:bg-error-500/10 dark:text-error-500',
      info: 'bg-primary-50 text-primary-600 dark:bg-primary-500/10 dark:text-primary-400',
    };

    const sizes = {
      sm: 'px-2 py-0.5 text-xs',
      md: 'px-2.5 py-0.5 text-xs',
    };

    return (
      <span
        ref={ref}
        className={cn('inline-flex items-center rounded-full font-medium', variants[variant], sizes[size], className)}
        {...props}
      >
        {children}
      </span>
    );
  }
);

Badge.displayName = 'Badge';

// Status Badge with dot indicator
export interface StatusBadgeProps extends HTMLAttributes<HTMLSpanElement> {
  status: 'active' | 'inactive' | 'pending' | 'error';
}

const StatusBadge = forwardRef<HTMLSpanElement, StatusBadgeProps>(({ className, status, children, ...props }, ref) => {
  const statusConfig = {
    active: {
      dot: 'bg-success-500',
      badge: 'bg-success-50 text-success-600 dark:bg-success-500/10 dark:text-success-500',
    },
    inactive: {
      dot: 'bg-gray-400',
      badge: 'bg-gray-100 text-gray-600 dark:bg-gray-700 dark:text-gray-400',
    },
    pending: {
      dot: 'bg-warning-500',
      badge: 'bg-warning-50 text-warning-600 dark:bg-warning-500/10 dark:text-warning-500',
    },
    error: {
      dot: 'bg-error-500',
      badge: 'bg-error-50 text-error-600 dark:bg-error-500/10 dark:text-error-500',
    },
  };

  const config = statusConfig[status];

  return (
    <span
      ref={ref}
      className={cn(
        'inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium',
        config.badge,
        className
      )}
      {...props}
    >
      <span className={cn('h-1.5 w-1.5 rounded-full', config.dot)} />
      {children}
    </span>
  );
});

StatusBadge.displayName = 'StatusBadge';

export { Badge, StatusBadge };
