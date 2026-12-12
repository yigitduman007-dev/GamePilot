// GamePilot Progress Bar Component
import { clsx } from 'clsx';

interface ProgressBarProps {
  value: number;
  max?: number;
  label?: string;
  unit?: string;
  showValue?: boolean;
  color?: 'accent' | 'success' | 'warning' | 'error';
  size?: 'sm' | 'md' | 'lg';
  className?: string;
}

const colorClasses = {
  accent: 'bg-accent',
  success: 'bg-success',
  warning: 'bg-warning',
  error: 'bg-error',
};

const sizeClasses = {
  sm: 'h-1.5',
  md: 'h-2.5',
  lg: 'h-4',
};

export function ProgressBar({
  value,
  max = 100,
  label,
  unit,
  showValue = true,
  color = 'accent',
  size = 'md',
  className,
}: ProgressBarProps) {
  const percentage = Math.min(Math.max((value / max) * 100, 0), 100);

  return (
    <div className={clsx('w-full', className)}>
      {(label || showValue) && (
        <div className="flex items-center justify-between mb-1.5">
          {label && <span className="text-sm font-medium text-text">{label}</span>}
          {showValue && (
            <span className="text-sm font-mono text-text-muted tabular-nums">
              {value.toFixed(value < 10 && value % 1 !== 0 ? 1 : 0)}{unit ? ` ${unit}` : ''}
            </span>
          )}
        </div>
      )}
      <div className={clsx('w-full bg-bg-secondary rounded-full overflow-hidden', sizeClasses[size])}>
        <div
          className={clsx('rounded-full transition-all duration-300 ease-out', colorClasses[color])}
          style={{ width: `${percentage}%` }}
        />
      </div>
    </div>
  );
}

export function CircularProgress({
  value,
  max = 100,
  size = 80,
  strokeWidth = 6,
  color = 'accent',
  showValue = true,
  children,
}: {
  value: number;
  max?: number;
  size?: number;
  strokeWidth?: number;
  color?: 'accent' | 'success' | 'warning' | 'error';
  showValue?: boolean;
  children?: React.ReactNode;
}) {
  const percentage = Math.min(Math.max((value / max) * 100, 0), 100);
  const radius = (size - strokeWidth) / 2;
  const circumference = 2 * Math.PI * radius;
  const offset = circumference - (percentage / 100) * circumference;

  const colorValues = {
    accent: '#00d4ff',
    success: '#00ff88',
    warning: '#ffaa00',
    error: '#ff4444',
  };

  return (
    <div className="relative inline-flex items-center justify-center" style={{ width: size, height: size }}>
      <svg width={size} height={size} className="transform -rotate-90">
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke="currentColor"
          strokeWidth={strokeWidth}
          className="text-border"
        />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke={colorValues[color]}
          strokeWidth={strokeWidth}
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={offset}
          className="transition-all duration-500 ease-out"
          style={{ filter: 'drop-shadow(0 0 4px currentColor)' }}
        />
      </svg>
      <div className="absolute inset-0 flex items-center justify-center">
        {showValue ? (
          <span className="text-lg font-bold text-text tabular-nums">
            {Math.round(percentage)}%
          </span>
        ) : (
          children
        )}
      </div>
    </div>
  );
}