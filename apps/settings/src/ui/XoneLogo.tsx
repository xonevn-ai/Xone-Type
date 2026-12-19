import logoUrl from './xone-logo.svg';

interface XoneLogoProps {
  size?: 'xs' | 'sm' | 'md' | 'lg';
}

const PIXELS = { xs: 16, sm: 24, md: 28, lg: 48 } as const;

/** Logo chuẩn của Xone trên nền trắng. Không vẽ lại, không đổi màu. */
export function XoneLogo({ size = 'md' }: XoneLogoProps) {
  const px = PIXELS[size];

  return (
    <div
      style={{
        width: px,
        height: px,
        backgroundColor: '#ffffff',
        border: '1px solid var(--border-subtle)',
        borderRadius: '24%',
      }}
      className="inline-flex items-center justify-center select-none shrink-0"
      aria-hidden="true"
    >
      <img src={logoUrl} alt="" width={Math.round(px * 0.72)} draggable={false} />
    </div>
  );
}
