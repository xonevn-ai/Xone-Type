import type { ReactNode } from 'react';

interface RowProps {
  title: string;
  description?: string;
  htmlFor?: string;
  leading?: ReactNode;
  control: ReactNode;
}

export function Row({ title, description, htmlFor, leading, control }: RowProps) {
  return (
    <div
      style={{
        padding: 'var(--space-3) var(--space-4)',
        minHeight: 46,
      }}
      className="settings-row flex items-center justify-between gap-4"
    >
      {leading && <div className="shrink-0 flex items-center">{leading}</div>}
      <div className="min-w-0 flex-1">
        {htmlFor ? (
          <label
            htmlFor={htmlFor}
            style={{ fontSize: 'var(--fs-sm)', color: 'var(--fg-primary)' }}
            className="font-medium block cursor-pointer"
          >
            {title}
          </label>
        ) : (
          <div style={{ fontSize: 'var(--fs-sm)', color: 'var(--fg-primary)' }} className="font-medium">
            {title}
          </div>
        )}
        {description && (
          <div
            style={{
              fontSize: 'var(--fs-xs)',
              color: 'var(--fg-secondary)',
              marginTop: 2,
            }}
          >
            {description}
          </div>
        )}
      </div>
      <div className="shrink-0 flex items-center gap-2">{control}</div>
    </div>
  );
}
