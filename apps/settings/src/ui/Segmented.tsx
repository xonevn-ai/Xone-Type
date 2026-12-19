import { useRef, type KeyboardEvent } from 'react';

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
  const buttonRefs = useRef<(HTMLButtonElement | null)[]>([]);

  const selectAt = (nextIdx: number) => {
    const opt = options[nextIdx];
    if (!opt) return;
    onChange(opt.value);
    buttonRefs.current[nextIdx]?.focus();
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const idx = options.findIndex((o) => o.value === value);
    if (idx < 0) return;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
      e.preventDefault();
      selectAt((idx + 1) % options.length);
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
      e.preventDefault();
      selectAt((idx - 1 + options.length) % options.length);
    } else if (e.key === 'Home') {
      e.preventDefault();
      selectAt(0);
    } else if (e.key === 'End') {
      e.preventDefault();
      selectAt(options.length - 1);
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
      {options.map((opt, idx) => {
        const selected = opt.value === value;
        return (
          <button
            key={opt.value}
            ref={(el) => {
              buttonRefs.current[idx] = el;
            }}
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
              backgroundColor: selected ? 'var(--segmented-active-bg)' : 'transparent',
              color: selected ? 'var(--segmented-active-fg)' : 'var(--fg-primary)',
              boxShadow: selected ? 'var(--segmented-active-shadow)' : 'none',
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
