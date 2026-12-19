import { useRef, type KeyboardEvent, type ReactNode } from 'react';
import type { PageId } from '../bridge/types';
import { XoneLogo } from './XoneLogo';

export interface SidebarItem {
  id: PageId;
  label: string;
  icon: ReactNode;
  iconTintVar: string;
}

interface SidebarProps {
  items: SidebarItem[];
  activeId: PageId;
  onSelect: (id: PageId) => void;
  statusLabel: string;
}

export function Sidebar({ items, activeId, onSelect, statusLabel }: SidebarProps) {
  const buttonRefs = useRef<(HTMLButtonElement | null)[]>([]);

  const selectAt = (nextIdx: number) => {
    const target = items[nextIdx];
    if (!target) return;
    onSelect(target.id);
    buttonRefs.current[nextIdx]?.focus();
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const idx = items.findIndex((item) => item.id === activeId);
    if (idx < 0) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      selectAt((idx + 1) % items.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      selectAt((idx - 1 + items.length) % items.length);
    } else if (e.key === 'Home') {
      e.preventDefault();
      selectAt(0);
    } else if (e.key === 'End') {
      e.preventDefault();
      selectAt(items.length - 1);
    }
  };

  return (
    <aside
      style={{
        width: 'var(--sidebar-width)',
        backgroundColor: 'var(--bg-sidebar)',
        borderRight: '1px solid var(--border-subtle)',
        padding: 'var(--space-3)',
      }}
      className="shrink-0 flex flex-col justify-between gap-4 select-none overflow-y-auto min-h-0"
    >
      <div className="flex flex-col gap-3">
        {/* Nhận diện ứng dụng */}
        <div className="flex items-center gap-2.5 px-1.5 py-1">
          <XoneLogo size="sm" />
          <div className="min-w-0">
            <div style={{ fontSize: 'var(--fs-sm)', color: 'var(--fg-primary)' }} className="font-semibold truncate">
              XONE Type
            </div>
            <div style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)' }} className="truncate">
              {statusLabel}
            </div>
          </div>
        </div>

        {/* Danh sách màn hình */}
        <div
          role="tablist"
          aria-orientation="vertical"
          aria-label="Mục cài đặt"
          onKeyDown={handleKeyDown}
          className="flex flex-col gap-1"
        >
          {items.map((item, idx) => {
            const selected = item.id === activeId;
            return (
              <button
                key={item.id}
                id={`tab-${item.id}`}
                ref={(el) => {
                  buttonRefs.current[idx] = el;
                }}
                type="button"
                role="tab"
                aria-selected={selected}
                aria-controls={`panel-${item.id}`}
                tabIndex={selected ? 0 : -1}
                onClick={() => onSelect(item.id)}
                className="sidebar-item focus-ring"
              >
                <span className="sidebar-win-pill" aria-hidden="true" />
                <span
                  className="sidebar-icon-box"
                  style={{ '--icon-tint': `var(${item.iconTintVar})` } as React.CSSProperties}
                  aria-hidden="true"
                >
                  {item.icon}
                </span>
                <span className="truncate">{item.label}</span>
              </button>
            );
          })}
        </div>
      </div>
    </aside>
  );
}
