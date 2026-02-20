import { HTMLAttributes, forwardRef } from 'react';
import { cn } from '@/lib/utils';

export interface GlassCardProps extends HTMLAttributes<HTMLDivElement> {
  /** No padding inside the card */
  noPadding?: boolean;
  /** Hover effects enabled */
  hover?: boolean;
}

/**
 * Glassmorphism card component with aurora-style effects
 */
const GlassCard = forwardRef<HTMLDivElement, GlassCardProps>(
  ({ className, noPadding = false, hover = true, children, ...props }, ref) => {
    return (
      <div
        ref={ref}
        className={cn(
          'relative overflow-hidden rounded-3xl',
          'border border-white/10 bg-white/[0.03] backdrop-blur-xl',
          'shadow-2xl transition-all duration-500',
          hover && 'group hover:bg-white/[0.06] hover:border-white/20',
          className
        )}
        {...props}
      >
        {/* Hover shine effect */}
        {hover && (
          <div className="absolute -inset-full top-0 block h-full w-1/2 -skew-x-12 bg-gradient-to-r from-transparent to-white opacity-0 transition-all duration-500 group-hover:animate-shine group-hover:opacity-[0.03] pointer-events-none" />
        )}
        <div className={cn('relative z-10', noPadding ? '' : 'p-6')}>
          {children}
        </div>
      </div>
    );
  }
);

GlassCard.displayName = 'GlassCard';

/**
 * Glass card header component
 */
interface GlassCardHeaderProps extends HTMLAttributes<HTMLDivElement> {
  title: string;
  description?: string;
  action?: React.ReactNode;
}

const GlassCardHeader = forwardRef<HTMLDivElement, GlassCardHeaderProps>(
  ({ className, title, description, action, ...props }, ref) => {
    return (
      <div
        ref={ref}
        className={cn('flex items-start justify-between mb-6', className)}
        {...props}
      >
        <div>
          <h3 className="text-lg font-semibold text-white">{title}</h3>
          {description && (
            <p className="mt-1 text-sm text-slate-500">{description}</p>
          )}
        </div>
        {action && <div>{action}</div>}
      </div>
    );
  }
);

GlassCardHeader.displayName = 'GlassCardHeader';

export { GlassCard, GlassCardHeader };
