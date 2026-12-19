interface XoneLogoProps {
  size?: 'sm' | 'md' | 'lg';
}

const PIXELS = { sm: 24, md: 28, lg: 48 } as const;

export function XoneLogo({ size = 'md' }: XoneLogoProps) {
  const px = PIXELS[size];
  const iconPx = Math.round(px * 0.62);

  return (
    <div
      style={{
        width: px,
        height: px,
        backgroundColor: 'var(--logo-bg)',
        color: 'var(--accent-fg)',
        borderRadius: '24%',
      }}
      className="inline-flex items-center justify-center select-none shrink-0"
      aria-hidden="true"
    >
      <svg
        width={iconPx}
        height={iconPx}
        viewBox="0 0 24 24"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
      >
        <path
          d="M4.5 5.5L10.8 12L4.5 18.5"
          stroke="currentColor"
          strokeWidth="2.6"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <path
          d="M19.5 5.5L13.2 12L19.5 18.5"
          stroke="currentColor"
          strokeWidth="2.6"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <path
          d="M9.5 3.5H14.5"
          stroke="currentColor"
          strokeWidth="2.2"
          strokeLinecap="round"
        />
      </svg>
    </div>
  );
}
