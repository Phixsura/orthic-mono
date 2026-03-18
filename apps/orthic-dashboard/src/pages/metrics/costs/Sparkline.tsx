import { cn } from '@/lib/utils';
import { useTranslation } from 'react-i18next';

export function Sparkline({
  data,
  color = '#6366F1',
  height = 20,
  onClick,
}: {
  data: number[];
  color?: string;
  height?: number;
  onClick?: () => void;
}) {
  const { t } = useTranslation();
  if (!data || data.length === 0) return null;

  const max = Math.max(...data);
  const min = Math.min(...data);
  const range = max - min || 1;
  const width = 60;
  const divisor = data.length > 1 ? data.length - 1 : 1;
  const points = data.map((v, i) => {
    const x = (i / divisor) * width;
    const y = height - ((v - min) / range) * (height - 4) - 2;
    return `${x},${y}`;
  }).join(' ');

  return (
    <svg
      width={width}
      height={height}
      className={cn("flex-shrink-0", onClick && "cursor-pointer hover:opacity-70 transition-opacity")}
      onClick={(e) => {
        if (onClick) {
          e.stopPropagation();
          onClick();
        }
      }}
    >
      <polyline
        points={points}
        fill="none"
        stroke={color}
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      {onClick && (
        <title>{t('costs.clickToViewTrend')}</title>
      )}
    </svg>
  );
}
