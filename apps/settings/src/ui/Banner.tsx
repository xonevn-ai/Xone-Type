import type { ReactNode } from 'react';
import { AlertCircle, Info } from 'lucide-react';

interface BannerProps {
  tone?: 'error' | 'info';
  message: string;
  action?: ReactNode;
}

export function Banner({ tone = 'info', message, action }: BannerProps) {
  const isError = tone === 'error';
  return (
    <div
      role={isError ? 'alert' : 'status'}
      style={{
        backgroundColor: isError ? 'var(--danger-bg)' : 'var(--info-bg)',
        border: `1px solid ${isError ? 'var(--danger-border)' : 'var(--info-border)'}`,
        color: isError ? 'var(--danger-fg)' : 'var(--info-fg)',
        borderRadius: 'var(--control-radius)',
        padding: 'var(--space-2) var(--space-3)',
        fontSize: 'var(--fs-xs)',
      }}
      className="flex items-center justify-between gap-3"
    >
      <div className="flex items-center gap-2 min-w-0">
        {isError ? (
          <AlertCircle className="w-4 h-4 shrink-0" aria-hidden="true" />
        ) : (
          <Info className="w-4 h-4 shrink-0" aria-hidden="true" />
        )}
        <span className="truncate-none">{message}</span>
      </div>
      {action && <div className="shrink-0">{action}</div>}
    </div>
  );
}
