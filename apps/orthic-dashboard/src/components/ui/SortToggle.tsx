import { ArrowUp, ArrowDown } from 'lucide-react';
import { cn } from '@/lib/utils';

export type SortOrder = 'asc' | 'desc';

export interface SortToggleProps {
  order: SortOrder;
  onChange: (order: SortOrder) => void;
  label?: string;
  className?: string;
}

export function SortToggle({ order, onChange, label = 'Sort', className }: SortToggleProps) {
  const toggle = () => {
    onChange(order === 'desc' ? 'asc' : 'desc');
  };

  return (
    <button
      onClick={toggle}
      className={cn(
        'group flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-sm font-medium transition-all',
        'text-gray-600 hover:text-gray-900 dark:text-gray-400 dark:hover:text-gray-200',
        'hover:bg-gray-100 dark:hover:bg-gray-800',
        'border border-transparent hover:border-gray-200 dark:hover:border-gray-700',
        className
      )}
      title={order === 'desc' ? 'Newest first (click for oldest first)' : 'Oldest first (click for newest first)'}
    >
      <span className="text-xs uppercase tracking-wider opacity-60">{label}</span>
      <div className="relative flex h-4 w-4 items-center justify-center">
        {order === 'desc' ? (
          <ArrowDown className="h-3.5 w-3.5" />
        ) : (
          <ArrowUp className="h-3.5 w-3.5" />
        )}
      </div>
      <span className="text-xs">
        {order === 'desc' ? 'Newest' : 'Oldest'}
      </span>
    </button>
  );
}

// Compact version for tight spaces
export function SortToggleCompact({ order, onChange, className }: Omit<SortToggleProps, 'label'>) {
  const toggle = () => {
    onChange(order === 'desc' ? 'asc' : 'desc');
  };

  return (
    <button
      onClick={toggle}
      className={cn(
        'flex items-center justify-center rounded-md p-1.5 transition-colors',
        'text-gray-500 hover:text-gray-700 dark:text-gray-400 dark:hover:text-gray-200',
        'hover:bg-gray-100 dark:hover:bg-gray-800',
        className
      )}
      title={order === 'desc' ? 'Newest first (click for oldest first)' : 'Oldest first (click for newest first)'}
    >
      {order === 'desc' ? (
        <ArrowDown className="h-4 w-4" />
      ) : (
        <ArrowUp className="h-4 w-4" />
      )}
    </button>
  );
}
