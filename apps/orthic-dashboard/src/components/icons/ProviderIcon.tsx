import { cn } from '@/lib/utils';
import { getProviderConfig } from './providerLogos';

interface ProviderIconProps {
  provider: string;
  size?: 'sm' | 'md' | 'lg';
  className?: string;
}

const sizeClasses = {
  sm: 'h-8 w-8',
  md: 'h-10 w-10',
  lg: 'h-12 w-12',
};

const iconSizes = {
  sm: 'h-4 w-4',
  md: 'h-5 w-5',
  lg: 'h-6 w-6',
};

export function ProviderIcon({ provider, size = 'md', className }: ProviderIconProps) {
  const config = getProviderConfig(provider);
  const IconComponent = config.logo;

  return (
    <div className={cn(
      'flex items-center justify-center rounded-xl',
      config.bgColor,
      sizeClasses[size],
      className
    )}>
      <IconComponent className={cn(iconSizes[size], config.color)} />
    </div>
  );
}

export function getProviderColor(provider: string) {
  const config = getProviderConfig(provider);
  return { color: config.color, bgColor: config.bgColor, label: config.label };
}
