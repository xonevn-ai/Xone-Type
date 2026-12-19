import type { ReactNode } from 'react';
import { Keyboard } from 'lucide-react';
import type { PageId } from '../bridge/types';
import { Button } from './Button';

interface WindowProps {
  title: string;
  activePageId?: PageId;
  sidebar: ReactNode;
  children: ReactNode;
  onOpenTryPad?: () => void;
  showTryPad?: boolean;
}

export function Window({
  title,
  activePageId = 'general',
  sidebar,
  children,
  onOpenTryPad,
  showTryPad = false,
}: WindowProps) {
  return (
    <div
      style={{
        backgroundColor: 'var(--bg-window)',
      }}
      className="h-full w-full flex overflow-hidden min-w-0 min-h-0"
    >
      {sidebar}

      <div className="flex-1 min-w-0 min-h-0 flex flex-col">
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

          {showTryPad && onOpenTryPad && (
            <div className="flex items-center gap-2 shrink-0">
              <Button onClick={onOpenTryPad}>
                <Keyboard className="w-3.5 h-3.5" aria-hidden="true" />
                <span>Gõ thử</span>
              </Button>
            </div>
          )}
        </header>

        <main style={{ padding: 'var(--space-5)' }} className="flex-1 min-h-0 overflow-y-auto">
          <div
            id={`panel-${activePageId}`}
            role="tabpanel"
            aria-labelledby={`tab-${activePageId}`}
            className="flex flex-col gap-5"
          >
            {children}
          </div>
        </main>
      </div>
    </div>
  );
}
