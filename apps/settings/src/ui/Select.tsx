import type { SelectHTMLAttributes } from 'react';

export interface SelectOption {
  value: string;
  label: string;
}

interface SelectProps extends Omit<SelectHTMLAttributes<HTMLSelectElement>, 'onChange'> {
  label: string;
  value: string;
  options: SelectOption[];
  onChange: (next: string) => void;
}

export function Select({ label, value, options, onChange, className = '', ...rest }: SelectProps) {
  return (
    <select
      aria-label={label}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      style={{
        minHeight: 'var(--hit-min)',
        padding: '0 var(--space-2)',
        borderRadius: 'var(--control-radius)',
        fontSize: 'var(--fs-sm)',
        backgroundColor: 'var(--bg-surface)',
        color: 'var(--fg-primary)',
        border: '1px solid var(--border-control)',
      }}
      className={`focus-ring cursor-pointer ${className}`}
      {...rest}
    >
      {options.map((opt) => (
        <option key={opt.value} value={opt.value}>
          {opt.label}
        </option>
      ))}
    </select>
  );
}
