import type { ButtonHTMLAttributes, ReactNode } from 'react';

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'danger' | 'ghost';
  children: ReactNode;
}

export function Button({
  variant = 'secondary',
  children,
  className = '',
  style,
  type = 'button',
  ...rest
}: ButtonProps) {
  const variantStyle =
    variant === 'primary'
      ? {
          backgroundColor: 'var(--accent)',
          color: 'var(--accent-fg)',
          border: '1px solid transparent',
        }
      : variant === 'danger'
        ? {
            backgroundColor: 'var(--danger-bg)',
            color: 'var(--danger-fg)',
            border: '1px solid var(--danger-border)',
          }
        : variant === 'ghost'
          ? {
              backgroundColor: 'transparent',
              color: 'var(--fg-primary)',
              border: '1px solid transparent',
            }
          : {
              backgroundColor: 'var(--bg-surface)',
              color: 'var(--fg-primary)',
              border: '1px solid var(--border-subtle)',
            };

  return (
    <button
      type={type}
      style={{
        minHeight: 'var(--hit-min)',
        borderRadius: 'var(--control-radius)',
        fontSize: 'var(--fs-sm)',
        padding: '0 var(--space-3)',
        transition: 'opacity var(--motion-fast) ease, background-color var(--motion-fast) ease',
        ...variantStyle,
        ...style,
      }}
      className={`focus-ring inline-flex items-center justify-center gap-1.5 font-medium cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed hover:opacity-90 ${className}`}
      {...rest}
    >
      {children}
    </button>
  );
}
