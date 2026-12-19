import type { ReactNode } from 'react';

interface EmptyStateProps {
  title: string;
  description: string;
  action?: ReactNode;
}

export function EmptyState({ title, description, action }: EmptyStateProps) {
  return (
    <div
      style={{
        backgroundColor: 'var(--bg-surface)',
        border: '1px solid var(--border-subtle)',
        borderRadius: 'var(--group-radius)',
        padding: 'var(--space-5)',
      }}
      className="flex flex-col items-center justify-center text-center gap-2"
    >
      <div style={{ fontSize: 'var(--fs-md)', color: 'var(--fg-primary)' }} className="font-semibold">
        {title}
      </div>
      <div style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)' }} className="max-w-sm">
        {description}
      </div>
      {action && <div className="mt-2">{action}</div>}
    </div>
  );
}
