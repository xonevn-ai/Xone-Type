import { useEffect, useRef, type ReactNode } from 'react';
import { X } from 'lucide-react';
import { Button } from './Button';

interface DialogProps {
  open: boolean;
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
}

export function Dialog({ open, title, onClose, children, footer }: DialogProps) {
  const panelRef = useRef<HTMLDivElement | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    if (!open) return;
    previousFocusRef.current = document.activeElement as HTMLElement | null;

    const panel = panelRef.current;
    if (panel) {
      const formField = panel.querySelector<HTMLElement>(
        'input:not(:disabled), select:not(:disabled), textarea:not(:disabled)',
      );
      const focusable = panel.querySelectorAll<HTMLElement>(
        'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
      );
      if (formField) {
        formField.focus();
      } else if (focusable.length > 0) {
        focusable[0].focus();
      } else {
        panel.focus();
      }
    }

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onCloseRef.current();
        return;
      }
      if (e.key === 'Tab' && panel) {
        const focusable = Array.from(
          panel.querySelectorAll<HTMLElement>(
            'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
          ),
        );
        if (focusable.length === 0) return;
        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };

    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('keydown', onKeyDown);
      previousFocusRef.current?.focus();
    };
  }, [open]);

  if (!open) return null;

  return (
    <div
      style={{ backgroundColor: 'rgba(0, 0, 0, 0.45)' }}
      className="fixed inset-0 z-50 flex items-center justify-center p-4"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="xone-dialog-title"
        tabIndex={-1}
        style={{
          backgroundColor: 'var(--bg-window)',
          borderRadius: 'var(--window-radius)',
          border: '1px solid var(--border-subtle)',
          boxShadow: 'var(--shadow-window)',
          padding: 'var(--space-4)',
        }}
        className="w-full max-w-md flex flex-col gap-4 focus:outline-none"
      >
        <div className="flex items-center justify-between gap-2">
          <h3
            id="xone-dialog-title"
            style={{ fontSize: 'var(--fs-lg)', color: 'var(--fg-primary)' }}
            className="font-semibold m-0"
          >
            {title}
          </h3>
          <Button variant="ghost" onClick={onClose} aria-label="Đóng hộp thoại">
            <X className="w-4 h-4" aria-hidden="true" />
          </Button>
        </div>
        <div>{children}</div>
        {footer && <div className="flex items-center justify-end gap-2">{footer}</div>}
      </div>
    </div>
  );
}
