import type { ReactNode } from 'react';

interface GroupProps {
  title?: string;
  children: ReactNode;
}

export function Group({ title, children }: GroupProps) {
  return (
    <section className="flex flex-col gap-2">
      {title && (
        <h2
          style={{
            fontSize: 'var(--fs-xs)',
            color: 'var(--fg-secondary)',
            paddingLeft: 'var(--space-1)',
          }}
          className="font-semibold uppercase tracking-wide"
        >
          {title}
        </h2>
      )}
      <div className="settings-group-list">{children}</div>
    </section>
  );
}
