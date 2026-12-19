import type { ReactNode } from 'react';
import { Keyboard, Minus, Square, X } from 'lucide-react';
import { Button } from './Button';

interface WindowProps {
  title: string;
  sidebar: ReactNode;
  children: ReactNode;
  onOpenTryPad: () => void;
}

export function Window({ title, sidebar, children, onOpenTryPad }: WindowProps) {
  return (
    <div
      style={{
        minWidth: 720,
        minHeight: 520,
        maxWidth: 920,
        width: '100%',
        backgroundColor: 'var(--bg-window)',
        borderRadius: 'var(--window-radius)',
        boxShadow: 'var(--shadow-window)',
      }}
      className="flex overflow-hidden mx-auto"
    >
      {sidebar}

      <div className="flex-1 min-w-0 flex flex-col">
        <header
          style={{
            height: 'var(--header-height)',
            borderBottom: '1px solid var(--border-subtle)',
            padding: '0 var(--space-4)',
          }}
          className="flex items-center justify-between gap-3 shrink-0"
        >
          <h1
            style={{ fontSize: 'var(--fs-lg)', color: 'var(--fg-primary)' }}
            className="font-semibold m-0 truncate"
          >
            {title}
          </h1>

          <div className="flex items-center gap-2 shrink-0">
            <Button onClick={onOpenTryPad}>
              <Keyboard className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Gõ thử</span>
            </Button>

            {/* Nút cửa sổ Windows */}
            <div className="os-controls-windows gap-1 ml-1" aria-hidden="true">
              <span
                style={{ color: 'var(--fg-secondary)' }}
                className="w-7 h-7 inline-flex items-center justify-center rounded"
              >
                <Minus className="w-3.5 h-3.5" />
              </span>
              <span
                style={{ color: 'var(--fg-secondary)' }}
                className="w-7 h-7 inline-flex items-center justify-center rounded"
              >
                <Square className="w-3 h-3" />
              </span>
              <span
                style={{ color: 'var(--fg-secondary)' }}
                className="w-7 h-7 inline-flex items-center justify-center rounded"
              >
                <X className="w-3.5 h-3.5" />
              </span>
            </div>

            {/* Nút đóng tròn Ubuntu */}
            <div className="os-controls-ubuntu ml-1" aria-hidden="true">
              <span
                style={{
                  backgroundColor: 'var(--bg-subtle)',
                  color: 'var(--fg-primary)',
                }}
                className="w-6 h-6 inline-flex items-center justify-center rounded-full"
              >
                <X className="w-3.5 h-3.5" />
              </span>
            </div>
          </div>
        </header>

        <main
          role="tabpanel"
          style={{ padding: 'var(--space-5)' }}
          className="flex-1 overflow-y-auto flex flex-col gap-5"
        >
          {children}
        </main>
      </div>
    </div>
  );
}
