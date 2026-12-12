import { forwardRef, InputHTMLAttributes } from 'react';
import { clsx } from 'clsx';

interface ToggleProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'type'> {
  label?: string;
  description?: string;
}

export const Toggle = forwardRef<HTMLInputElement, ToggleProps>(
  ({ className, label, description, id, ...props }, ref) => {
    const toggleId = id || label?.toLowerCase().replace(/\s+/g, '-');

    return (
      <div className={clsx('flex items-start gap-3', className)}>
        <div className="relative mt-1">
          <input
            ref={ref}
            type="checkbox"
            id={toggleId}
            className="toggle-input"
            {...props}
          />
          <label
            htmlFor={toggleId}
            className="toggle toggle-bg"
            aria-label={label}
          >
            <span className="toggle-thumb" />
          </label>
        </div>
        {(label || description) && (
          <div className="flex-1 min-w-0">
            {label && (
              <label htmlFor={toggleId} className="font-medium text-text cursor-pointer">
                {label}
              </label>
            )}
            {description && (
              <p className="text-sm text-text-muted mt-0.5">{description}</p>
            )}
          </div>
        )}
      </div>
    );
  }
);

Toggle.displayName = 'Toggle';