import { useId, type InputHTMLAttributes } from 'react';

interface TextFieldProps extends InputHTMLAttributes<HTMLInputElement> {
  label: string;
  hideLabel?: boolean;
}

export function TextField({
  label,
  hideLabel = false,
  id: providedId,
  className = '',
  style,
  ...rest
}: TextFieldProps) {
  const autoId = useId();
  const id = providedId ?? autoId;

  return (
    <div className="flex flex-col gap-1 w-full">
      <label
        htmlFor={id}
        style={{
          fontSize: 'var(--fs-xs)',
          color: 'var(--fg-secondary)',
        }}
        className={hideLabel ? 'sr-only' : 'font-medium'}
      >
        {label}
      </label>
      <input
        id={id}
        style={{
          minHeight: 'var(--hit-min)',
          padding: '4px var(--space-3)',
          borderRadius: 'var(--control-radius)',
          fontSize: 'var(--fs-sm)',
          backgroundColor: 'var(--bg-surface)',
          color: 'var(--fg-primary)',
          border: '1px solid var(--border-control)',
          ...style,
        }}
        className={`focus-ring w-full ${className}`}
        {...rest}
      />
    </div>
  );
}
