interface SwitchProps {
  id?: string;
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
  disabled?: boolean;
}

export function Switch({ id, checked, onChange, label, disabled = false }: SwitchProps) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      style={{
        width: 40,
        height: 24,
        padding: 2,
        backgroundColor: checked ? 'var(--switch-on)' : 'var(--switch-off)',
        border: '1px solid var(--border-control)',
        transition: 'background-color var(--motion-fast) ease',
      }}
      className="focus-ring relative inline-flex shrink-0 items-center rounded-full cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
    >
      <span
        style={{
          width: 18,
          height: 18,
          backgroundColor: 'var(--accent-fg)',
          transform: checked ? 'translateX(17px)' : 'translateX(1px)',
          transition: 'transform var(--motion-fast) ease',
        }}
        className="inline-block rounded-full shadow-sm"
      />
    </button>
  );
}
