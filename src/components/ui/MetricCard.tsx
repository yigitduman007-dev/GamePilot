// GamePilot Metric Card Component
import { clsx } from 'clsx';
import type { ReactNode } from 'react';

interface MetricCardProps {
  label: string;
  value: string | number;
  unit?: string;
  icon?: ReactNode;
  trend?: 'up' | 'down' | 'neutral';
  trendValue?: string;
  detail?: ReactNode;
  className?: string;
  onClick?: () => void;
}

export function MetricCard({
  label,
  value,
  unit,
  icon,
  trend,
  trendValue,
  detail,
  className,
  onClick,
}: MetricCardProps) {
  return (
    <div
      className={clsx(
        'metric-card',
        onClick && 'cursor-pointer hover:shadow-glow-lg',
        className
      )}
      onClick={onClick}
    >
      <div className="flex items-start justify-between">
        <div className="flex-1 min-w-0">
          <p className="metric-label truncate">{label}</p>
          <div className="flex items-baseline gap-1">
            <span className="metric-value">{value}</span>
            {unit && <span className="metric-unit">{unit}</span>}
          </div>
          {detail && <div className="mt-2">{detail}</div>}
          {trend && trendValue && (
            <div className="flex items-center gap-1 mt-2">
              {trend === 'up' && (
                <span className="text-xs font-medium text-success flex items-center gap-0.5">
                  ↑ {trendValue}
                </span>
              )}
              {trend === 'down' && (
                <span className="text-xs font-medium text-error flex items-center gap-0.5">
                  ↓ {trendValue}
                </span>
              )}
              {trend === 'neutral' && (
                <span className="text-xs font-medium text-text-muted flex items-center gap-0.5">
                  → {trendValue}
                </span>
              )}
            </div>
          )}
        </div>
        {icon && <div className="text-accent/50 ml-4">{icon}</div>}
      </div>
    </div>
  );
}