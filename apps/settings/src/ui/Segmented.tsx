import type { KeyboardEvent } from 'react';

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
}

interface SegmentedProps<T extends string> {
  label: string;
  value: T;
  options: SegmentedOption<T>[];
  onChange: (next: T) => void;
}

export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
}: SegmentedProps<T>) {
  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const idx = options.findIndex((o) => o.value === value);
    if (idx < 0) return;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
      e.preventDefault();
      const next = options[(idx + 1) % options.length];
      onChange(next.value);
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
      e.preventDefault();
      const prev = options[(idx - 1 + options.length) % options.length];
      onChange(prev.value);
    }
  };

  return (
    <div
      role="radiogroup"
      aria-label={label}
      onKeyDown={handleKeyDown}
      style={{
        backgroundColor: 'var(--bg-subtle)',
        borderRadius: 'var(--control-radius)',
        padding: 2,
      }}
      className="inline-flex items-center gap-0.5 shrink-0"
    >
      {options.map((opt) => {
        const selected = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            role="radio"
            aria-checked={selected}
            tabIndex={selected ? 0 : -1}
            onClick={() => onChange(opt.value)}
            style={{
              minHeight: 'var(--hit-min)',
              padding: '0 var(--space-3)',
              borderRadius: 'var(--control-radius)',
              fontSize: 'var(--fs-xs)',
              backgroundColor: selected ? 'var(--accent)' : 'transparent',
              color: selected ? 'var(--accent-fg)' : 'var(--fg-primary)',
              transition: 'background-color var(--motion-fast) ease, color var(--motion-fast) ease',
            }}
            className="focus-ring font-medium cursor-pointer border-0"
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}
