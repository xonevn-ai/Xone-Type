import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from 'react';
import { Eraser, Search, X } from 'lucide-react';
import type {
  OsKind,
  PickerState,
  SettingsBridge,
  SymbolItem,
  ThemeMode,
} from '../bridge/types';
import { Banner } from '../ui/Banner';
import { Button } from '../ui/Button';
import { EmptyState } from '../ui/EmptyState';

interface PickerWindowProps {
  bridge: SettingsBridge;
  initialOs?: OsKind;
  initialTheme?: ThemeMode;
}

const SKIN_TONES = [
  { tone: 0, swatch: '👋', label: 'Mặc định' },
  { tone: 1, swatch: '👋🏻', label: 'Sáng' },
  { tone: 2, swatch: '👋🏼', label: 'Trung bình sáng' },
  { tone: 3, swatch: '👋🏽', label: 'Trung bình' },
  { tone: 4, swatch: '👋🏾', label: 'Trung bình tối' },
  { tone: 5, swatch: '👋🏿', label: 'Tối' },
] as const;

const COLS = 8;
const MAX_RESULTS = 200;
// Lướt theo nhóm phải thấy đủ biểu tượng; nhóm lớn nhất hiện có 374 mục.
const MAX_GROUP_ITEMS = 2500;

function detectSystemTheme(): ThemeMode {
  if (
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-color-scheme: dark)').matches
  ) {
    return 'dark';
  }
  return 'light';
}

export function PickerWindow({
  bridge,
  initialOs = 'macos',
  initialTheme,
}: PickerWindowProps) {
  const [pickerState, setPickerState] = useState<PickerState | null>(null);
  const [activeGroup, setActiveGroup] = useState<string>('smileys');
  const [query, setQuery] = useState('');
  const [items, setItems] = useState<SymbolItem[]>([]);
  const [skinTone, setSkinTone] = useState<number>(0);
  const [selectedIndex, setSelectedIndex] = useState<number>(0);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [theme, setTheme] = useState<ThemeMode>(() => initialTheme ?? detectSystemTheme());

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const gridButtonRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const hasAutoSelectedGroup = useRef(false);

  const focusSearch = useCallback(() => {
    requestAnimationFrame(() => {
      searchInputRef.current?.focus();
    });
  }, []);

  const refreshState = useCallback(async () => {
    try {
      const st = await bridge.getPickerState();
      setPickerState(st);
      setSkinTone(st.skin_tone);
      if (!hasAutoSelectedGroup.current) {
        hasAutoSelectedGroup.current = true;
        setActiveGroup(st.recent.length > 0 ? 'recent' : 'smileys');
      }
      setErrorMsg(null);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : 'Không thể tải danh mục biểu tượng.');
    }
  }, [bridge]);

  useEffect(() => {
    if (initialTheme) {
      setTheme(initialTheme);
    }
  }, [initialTheme]);

  useLayoutEffect(() => {
    const os = pickerState?.os ?? initialOs;
    document.documentElement.dataset.os = os;
    document.documentElement.dataset.theme = theme;
  }, [pickerState?.os, initialOs, theme]);

  useEffect(() => {
    if (initialTheme) return;
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = (e: MediaQueryListEvent) => setTheme(e.matches ? 'dark' : 'light');
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, [initialTheme]);

  useEffect(() => {
    void refreshState();
    focusSearch();
    const unsubSnapshot = bridge.subscribe(() => {
      void refreshState();
    });
    const unsubOpened = bridge.onPickerOpened(() => {
      setQuery('');
      setErrorMsg(null);
      void refreshState();
      focusSearch();
    });
    return () => {
      unsubSnapshot();
      unsubOpened();
    };
  }, [bridge, refreshState, focusSearch]);

  useEffect(() => {
    let cancelled = false;
    const runSearch = async () => {
      try {
        const groupFilter = query.trim().length > 0 ? null : activeGroup;
        const found = await bridge.searchSymbols(
          query,
          groupFilter,
          skinTone,
          groupFilter ? MAX_GROUP_ITEMS : MAX_RESULTS,
        );
        if (!cancelled) {
          setItems(found);
          setSelectedIndex(0);
        }
      } catch (err) {
        if (!cancelled) {
          setErrorMsg(err instanceof Error ? err.message : 'Lỗi tìm kiếm biểu tượng.');
        }
      }
    };
    void runSearch();
    return () => {
      cancelled = true;
    };
  }, [bridge, query, activeGroup, skinTone, pickerState?.recent]);

  const handleInsert = useCallback(
    async (item: SymbolItem | undefined) => {
      if (!item) return;
      setErrorMsg(null);
      try {
        await bridge.insertSymbol(item.id, skinTone);
        setQuery('');
        await refreshState();
      } catch (err) {
        setErrorMsg(err instanceof Error ? err.message : 'Không thể chèn biểu tượng.');
        focusSearch();
      }
    },
    [bridge, skinTone, refreshState, focusSearch],
  );

  const handleDismiss = useCallback(async () => {
    setErrorMsg(null);
    try {
      await bridge.dismissPicker();
    } catch {
      // Bỏ qua lỗi dismiss nếu agent không chạy
    }
  }, [bridge]);

  // Esc phải đóng bảng dù tiêu điểm đang ở nút nhóm hay màu da, không chỉ ở ô tìm và lưới.
  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key === 'Escape' && !e.defaultPrevented) {
        e.preventDefault();
        void handleDismiss();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [handleDismiss]);

  const handleSkinToneChange = async (nextTone: number) => {
    setSkinTone(nextTone);
    try {
      await bridge.setSkinTone(nextTone);
    } catch {
      // Giữ trạng thái cục bộ nếu không ghi được
    }
  };

  const handleClearRecent = async () => {
    setErrorMsg(null);
    try {
      await bridge.clearRecentSymbols();
      await refreshState();
      focusSearch();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : 'Không thể xoá mục Hay dùng.');
    }
  };

  const moveSelection = (delta: number, moveFocusToGrid: boolean) => {
    if (items.length === 0) return;
    const next = Math.max(0, Math.min(items.length - 1, selectedIndex + delta));
    setSelectedIndex(next);
    if (moveFocusToGrid) {
      gridButtonRefs.current[next]?.focus();
    } else {
      gridButtonRefs.current[next]?.scrollIntoView?.({ block: 'nearest' });
    }
  };

  const handleSearchKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      void handleDismiss();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      void handleInsert(items[selectedIndex]);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      moveSelection(COLS, false);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      moveSelection(-COLS, false);
    }
  };

  const handleGridKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      void handleDismiss();
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      moveSelection(1, true);
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      moveSelection(-1, true);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      moveSelection(COLS, true);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (selectedIndex < COLS) {
        searchInputRef.current?.focus();
      } else {
        moveSelection(-COLS, true);
      }
    }
  };

  const activeItem = items[selectedIndex];
  const groups = pickerState?.groups ?? [];
  const warningText =
    errorMsg ??
    (pickerState && !pickerState.status.agent_running
      ? 'XONE Type (tiến trình nền) chưa chạy — không thể chèn vào ứng dụng khác.'
      : pickerState?.status.secure_input
        ? 'Đang ở ô nhập liệu bảo mật (Secure Input), tạm thời không thể chèn.'
        : pickerState && !pickerState.has_target
          ? 'Chưa xác định được ứng dụng đích để chèn.'
          : null);

  return (
    <div
      style={{
        backgroundColor: 'var(--bg-window)',
        color: 'var(--fg-primary)',
      }}
      className="h-screen w-screen overflow-hidden flex flex-col"
    >
      {/* Thanh tìm kiếm & chọn màu da */}
      <header
        style={{
          padding: 'var(--space-2) var(--space-3)',
          borderBottom: '1px solid var(--border-subtle)',
          backgroundColor: 'var(--bg-sidebar)',
        }}
        className="flex flex-col gap-2 shrink-0"
      >
        <h1 className="sr-only">Biểu tượng và ký hiệu XONE Type</h1>
        <div className="flex items-center gap-2">
          <div className="relative flex-1 min-w-0">
            <Search
              style={{ color: 'var(--fg-secondary)' }}
              className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none"
              aria-hidden="true"
            />
            <input
              ref={searchInputRef}
              type="text"
              aria-label="Tìm emoji và ký hiệu"
              autoCorrect="off"
              autoCapitalize="off"
              spellCheck={false}
              placeholder="Tìm: phở, pho, love, :tim..."
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={handleSearchKeyDown}
              style={{
                width: '100%',
                minHeight: 'var(--hit-min)',
                paddingLeft: 28,
                paddingRight: query ? 26 : 8,
                fontSize: 'var(--fs-sm)',
                color: 'var(--fg-primary)',
                backgroundColor: 'var(--bg-surface)',
                border: '1px solid var(--border-control)',
                borderRadius: 'var(--control-radius)',
              }}
              className="focus-ring"
            />
            {query && (
              <button
                type="button"
                aria-label="Xoá từ khoá tìm kiếm"
                onClick={() => {
                  setQuery('');
                  focusSearch();
                }}
                style={{ color: 'var(--fg-secondary)' }}
                className="focus-ring absolute right-1.5 top-1/2 -translate-y-1/2 p-0.5 rounded cursor-pointer bg-transparent border-0"
              >
                <X className="w-3.5 h-3.5" aria-hidden="true" />
              </button>
            )}
          </div>

          <div
            role="radiogroup"
            aria-label="Chọn màu da emoji"
            style={{
              backgroundColor: 'var(--bg-subtle)',
              borderRadius: 'var(--control-radius)',
              padding: 2,
            }}
            className="flex items-center gap-0.5 shrink-0"
          >
            {SKIN_TONES.map((st) => {
              const active = skinTone === st.tone;
              return (
                <button
                  key={st.tone}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  aria-label={`Màu da ${st.label}`}
                  onClick={() => void handleSkinToneChange(st.tone)}
                  style={{
                    width: 24,
                    height: 24,
                    fontSize: 'var(--fs-xs)',
                    borderRadius: 'var(--control-radius)',
                    backgroundColor: active ? 'var(--segmented-active-bg)' : 'transparent',
                    boxShadow: active ? 'var(--segmented-active-shadow)' : 'none',
                  }}
                  className="focus-ring inline-flex items-center justify-center border-0 cursor-pointer"
                >
                  {st.swatch}
                </button>
              );
            })}
          </div>
        </div>

        {/* Thanh nhóm biểu tượng */}
        <div
          role="tablist"
          aria-label="Nhóm biểu tượng"
          className="flex items-center gap-1 overflow-x-auto pb-0.5"
        >
          {groups.map((grp) => {
            const active = activeGroup === grp.id && query.trim().length === 0;
            return (
              <button
                key={grp.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => {
                  setQuery('');
                  setActiveGroup(grp.id);
                }}
                style={{
                  minHeight: 28,
                  padding: '2px var(--space-2)',
                  fontSize: 'var(--fs-xs)',
                  borderRadius: 'var(--control-radius)',
                  backgroundColor: active ? 'var(--accent)' : 'transparent',
                  color: active ? 'var(--accent-fg)' : 'var(--fg-secondary)',
                  border: '1px solid transparent',
                }}
                className="focus-ring shrink-0 font-medium whitespace-nowrap cursor-pointer hover:opacity-90"
              >
                {grp.name_vi}
              </button>
            );
          })}
        </div>
      </header>

      {/* Lưới biểu tượng cuộn độc lập */}
      <main
        style={{ padding: 'var(--space-2) var(--space-3)' }}
        className="flex-1 min-h-0 overflow-y-auto flex flex-col gap-2"
      >
        {warningText && <Banner tone="error" message={warningText} />}

        {activeGroup === 'recent' && query.trim().length === 0 && items.length > 0 && (
          <div className="flex items-center justify-between">
            <span style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)' }}>
              Đã dùng gần đây ({items.length}/32)
            </span>
            <Button variant="ghost" onClick={() => void handleClearRecent()}>
              <Eraser className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Xoá hay dùng</span>
            </Button>
          </div>
        )}

        {items.length === 0 ? (
          <EmptyState
            title={
              activeGroup === 'recent' && query.trim().length === 0
                ? 'Chưa có biểu tượng hay dùng'
                : 'Không tìm thấy biểu tượng phù hợp'
            }
            description={
              activeGroup === 'recent' && query.trim().length === 0
                ? 'Biểu tượng bạn chèn từ bảng này sẽ tự động xuất hiện ở đây (tối đa 32 mục).'
                : 'Thử từ khoá khác bằng tiếng Việt có dấu, không dấu hoặc tiếng Anh.'
            }
          />
        ) : (
          <div
            role="group"
            aria-label="Danh sách biểu tượng"
            onKeyDown={handleGridKeyDown}
            className="grid grid-cols-8 gap-1"
          >
            {items.map((item, idx) => {
              const isSelected = idx === selectedIndex;
              return (
                <button
                  key={item.id}
                  ref={(el) => {
                    gridButtonRefs.current[idx] = el;
                  }}
                  type="button"
                  aria-label={`${item.name_vi}${item.shortcode ? ` (:${item.shortcode})` : ''}`}
                  aria-pressed={isSelected}
                  onFocus={() => setSelectedIndex(idx)}
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onClick={() => void handleInsert(item)}
                  style={{
                    height: 36,
                    fontSize: 'var(--fs-xl)',
                    borderRadius: 'var(--control-radius)',
                    backgroundColor: isSelected ? 'var(--bg-hover)' : 'transparent',
                    border: isSelected ? '1px solid var(--accent)' : '1px solid transparent',
                  }}
                  className="focus-ring flex items-center justify-center cursor-pointer select-none leading-none"
                >
                  {item.glyph}
                </button>
              );
            })}
          </div>
        )}
      </main>

      {/* Thanh mô tả mục đang chọn & phím hướng dẫn */}
      <footer
        style={{
          padding: 'var(--space-2) var(--space-3)',
          borderTop: '1px solid var(--border-subtle)',
          backgroundColor: 'var(--bg-sidebar)',
          fontSize: 'var(--fs-xs)',
          color: 'var(--fg-secondary)',
        }}
        className="flex items-center justify-between gap-2 shrink-0"
      >
        <span className="truncate min-w-0">
          {activeItem
            ? `${activeItem.glyph} ${activeItem.name_vi}${activeItem.shortcode ? ` · :${activeItem.shortcode}` : ''}`
            : 'Nhập để tìm hoặc chọn nhóm'}
        </span>
        <span className="shrink-0">Enter chèn · Esc đóng</span>
      </footer>
    </div>
  );
}
