import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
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
import { XoneLogo } from '../ui/XoneLogo';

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

const GROUP_ICONS: Record<string, string> = {
  recent: '🕒',
  smileys: '😊',
  people: '👋',
  animals: '🐾',
  food: '🍜',
  travel: '✈️',
  activities: '⚽',
  objects: '💡',
  symbols: '🔣',
  flags: '🏳️',
  math_symbols: '∑',
};

const EMOJI_COLS = 8;
const STICKER_COLS = 4;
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

function detectReducedMotion(): boolean {
  if (
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  ) {
    return true;
  }
  return false;
}

interface StickerTileProps {
  item: SymbolItem;
  index: number;
  isSelected: boolean;
  shouldAnimate: boolean;
  bridge: SettingsBridge;
  assetCache: React.MutableRefObject<Map<string, string>>;
  buttonRef: (el: HTMLButtonElement | null) => void;
  onFocusItem: (stickerId: string, index: number) => void;
  onBlurItem: (stickerId: string) => void;
  onHoverChange: (stickerId: string | null, index?: number) => void;
  onSelect: (item: SymbolItem) => void;
}

function StickerTile({
  item,
  index,
  isSelected,
  shouldAnimate,
  bridge,
  assetCache,
  buttonRef,
  onFocusItem,
  onBlurItem,
  onHoverChange,
  onSelect,
}: StickerTileProps) {
  const [webpUrl, setWebpUrl] = useState<string | null>(
    () => assetCache.current.get(`${item.id}:webp`) ?? null,
  );
  const [gifUrl, setGifUrl] = useState<string | null>(
    () => assetCache.current.get(`${item.id}:gif`) ?? null,
  );

  useEffect(() => {
    const key = `${item.id}:webp`;
    const cached = assetCache.current.get(key);
    if (cached) {
      setWebpUrl(cached);
      return;
    }
    let cancelled = false;
    void bridge
      .getStickerAsset(item.id, 'webp')
      .then((url) => {
        assetCache.current.set(key, url);
        if (!cancelled) setWebpUrl(url);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [bridge, item.id, assetCache]);

  useEffect(() => {
    if (!shouldAnimate) return;
    const key = `${item.id}:gif`;
    const cached = assetCache.current.get(key);
    if (cached) {
      setGifUrl(cached);
      return;
    }
    let cancelled = false;
    void bridge
      .getStickerAsset(item.id, 'gif')
      .then((url) => {
        assetCache.current.set(key, url);
        if (!cancelled) setGifUrl(url);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [bridge, item.id, shouldAnimate, assetCache]);

  const activeSrc = shouldAnimate && gifUrl ? gifUrl : webpUrl;

  return (
    <button
      ref={buttonRef}
      type="button"
      aria-label={item.name_vi}
      title={item.name_vi}
      aria-pressed={isSelected}
      onFocus={() => onFocusItem(item.id, index)}
      onBlur={() => onBlurItem(item.id)}
      onMouseEnter={() => onHoverChange(item.id, index)}
      onMouseLeave={() => onHoverChange(null)}
      onClick={() => onSelect(item)}
      style={{
        height: 76,
        padding: 'var(--space-1)',
        borderRadius: 'var(--control-radius)',
        backgroundColor: isSelected ? 'var(--bg-hover)' : 'var(--bg-surface)',
        border: isSelected ? '1px solid var(--accent)' : '1px solid var(--border-subtle)',
      }}
      className="focus-ring flex items-center justify-center cursor-pointer select-none overflow-hidden"
    >
      {activeSrc ? (
        <img
          src={activeSrc}
          alt=""
          className="w-full h-full object-contain pointer-events-none"
          draggable={false}
        />
      ) : (
        <span
          style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)' }}
          className="truncate px-1"
        >
          {item.name_vi}
        </span>
      )}
    </button>
  );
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
  const [stickerAnimated, setStickerAnimated] = useState<boolean>(true);
  const [selectedIndex, setSelectedIndex] = useState<number>(0);
  const [hoveredStickerId, setHoveredStickerId] = useState<string | null>(null);
  const [focusedStickerId, setFocusedStickerId] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [theme, setTheme] = useState<ThemeMode>(() => initialTheme ?? detectSystemTheme());
  const [prefersReducedMotion, setPrefersReducedMotion] = useState<boolean>(() =>
    detectReducedMotion(),
  );

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const tabRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const gridButtonRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const assetCacheRef = useRef<Map<string, string>>(new Map());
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
      setStickerAnimated(st.sticker_animated);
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
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    const onChange = (e: MediaQueryListEvent) => setPrefersReducedMotion(e.matches);
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);

  useEffect(() => {
    void refreshState();
    focusSearch();
    const unsubSnapshot = bridge.subscribe(() => {
      void refreshState();
    });
    const unsubOpened = bridge.onPickerOpened(() => {
      setQuery('');
      setErrorMsg(null);
      setHoveredStickerId(null);
      setFocusedStickerId(null);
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
          setHoveredStickerId(null);
          setFocusedStickerId(null);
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
        if (item.kind === 'sticker') {
          await bridge.insertSticker(item.id, stickerAnimated);
        } else {
          await bridge.insertSymbol(item.id, skinTone);
        }
        setQuery('');
        setHoveredStickerId(null);
        setFocusedStickerId(null);
        await refreshState();
      } catch (err) {
        setErrorMsg(err instanceof Error ? err.message : 'Không thể chèn biểu tượng.');
        focusSearch();
      }
    },
    [bridge, skinTone, stickerAnimated, refreshState, focusSearch],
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

  const handleStickerAnimatedChange = async (nextAnimated: boolean) => {
    setStickerAnimated(nextAnimated);
    try {
      await bridge.setStickerAnimated(nextAnimated);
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

  const colsForIndex = useCallback(
    (idx: number) => (items[idx]?.kind === 'sticker' ? STICKER_COLS : EMOJI_COLS),
    [items],
  );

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
      moveSelection(colsForIndex(selectedIndex), false);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      moveSelection(-colsForIndex(selectedIndex), false);
    }
  };

  const handleGridKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = colsForIndex(selectedIndex);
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
      moveSelection(step, true);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (selectedIndex < step) {
        searchInputRef.current?.focus();
      } else {
        moveSelection(-step, true);
      }
    }
  };

  const groups = pickerState?.groups ?? [];
  const handleTabKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (groups.length === 0) return;
    const currentIdx = Math.max(
      0,
      groups.findIndex((g) => g.id === activeGroup),
    );
    let nextIdx: number | null = null;
    if (e.key === 'ArrowRight') {
      nextIdx = (currentIdx + 1) % groups.length;
    } else if (e.key === 'ArrowLeft') {
      nextIdx = (currentIdx - 1 + groups.length) % groups.length;
    } else if (e.key === 'Home') {
      nextIdx = 0;
    } else if (e.key === 'End') {
      nextIdx = groups.length - 1;
    }
    if (nextIdx !== null) {
      e.preventDefault();
      setQuery('');
      setActiveGroup(groups[nextIdx].id);
      tabRefs.current[nextIdx]?.focus();
    }
  };

  const { indexedStickers, indexedSymbols } = useMemo(() => {
    const stickers: { item: SymbolItem; index: number }[] = [];
    const symbols: { item: SymbolItem; index: number }[] = [];
    items.forEach((item, index) => {
      if (item.kind === 'sticker') {
        stickers.push({ item, index });
      } else {
        symbols.push({ item, index });
      }
    });
    return { indexedStickers: stickers, indexedSymbols: symbols };
  }, [items]);

  const activeItem = items[selectedIndex];
  const isSearchActive = query.trim().length > 0;
  const activeGroupMeta = groups.find((g) => g.id === activeGroup);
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
              placeholder="Tìm: phở, het tien, deadline, :tim..."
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

        {/* Thanh nhóm biểu tượng & sticker gọn trên một hàng */}
        <div
          role="tablist"
          aria-label="Nhóm biểu tượng"
          onKeyDown={handleTabKeyDown}
          className="flex items-center gap-0.5 overflow-x-auto pb-0.5"
        >
          {groups.map((grp, idx) => {
            const active = activeGroup === grp.id && !isSearchActive;
            const icon = GROUP_ICONS[grp.id];
            const isXone = grp.id === 'xone';
            return (
              <button
                key={grp.id}
                ref={(el) => {
                  tabRefs.current[idx] = el;
                }}
                type="button"
                role="tab"
                aria-selected={active}
                aria-label={grp.name_vi}
                title={grp.name_vi}
                onClick={() => {
                  setQuery('');
                  setActiveGroup(grp.id);
                }}
                style={{
                  minHeight: 'var(--hit-min)',
                  minWidth: isXone ? 48 : 28,
                  padding: isXone ? '2px var(--space-2)' : '2px var(--space-1)',
                  fontSize: isXone ? 'var(--fs-xs)' : 'var(--fs-md)',
                  borderRadius: 'var(--control-radius)',
                  backgroundColor: active ? 'var(--accent)' : 'transparent',
                  color: active ? 'var(--accent-fg)' : 'var(--fg-secondary)',
                  border: '1px solid transparent',
                }}
                className="focus-ring shrink-0 inline-flex items-center justify-center gap-1 font-medium whitespace-nowrap cursor-pointer hover:opacity-90"
              >
                {isXone ? (
                  <>
                    <XoneLogo size="xs" />
                    <span>Xone</span>
                  </>
                ) : (
                  <span aria-hidden="true">{icon ?? grp.name_vi}</span>
                )}
              </button>
            );
          })}
        </div>
      </header>

      {/* Lưới biểu tượng & sticker cuộn độc lập */}
      <main
        style={{ padding: 'var(--space-2) var(--space-3)' }}
        className="flex-1 min-h-0 overflow-y-auto flex flex-col gap-2"
      >
        {warningText && <Banner tone="error" message={warningText} />}

        {!isSearchActive && activeGroup === 'recent' && items.length > 0 && (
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

        {!isSearchActive && activeGroup === 'xone' && (
          <div className="flex items-center justify-between gap-2">
            <span
              style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)' }}
              className="font-medium truncate"
            >
              Sticker Xone ({indexedStickers.length})
            </span>
            <div
              role="radiogroup"
              aria-label="Chế độ dán sticker"
              style={{
                backgroundColor: 'var(--bg-subtle)',
                borderRadius: 'var(--control-radius)',
                padding: 2,
              }}
              className="inline-flex items-center gap-0.5 shrink-0"
            >
              {[
                { value: true, label: 'Động' },
                { value: false, label: 'Tĩnh' },
              ].map((opt) => {
                const checked = stickerAnimated === opt.value;
                return (
                  <button
                    key={opt.label}
                    type="button"
                    role="radio"
                    aria-checked={checked}
                    onClick={() => void handleStickerAnimatedChange(opt.value)}
                    style={{
                      minHeight: 24,
                      padding: '1px var(--space-2)',
                      fontSize: 'var(--fs-xs)',
                      borderRadius: 'var(--control-radius)',
                      backgroundColor: checked ? 'var(--segmented-active-bg)' : 'transparent',
                      color: checked ? 'var(--segmented-active-fg)' : 'var(--fg-secondary)',
                      boxShadow: checked ? 'var(--segmented-active-shadow)' : 'none',
                    }}
                    className="focus-ring border-0 font-medium cursor-pointer"
                  >
                    {opt.label}
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {!isSearchActive &&
          activeGroup !== 'recent' &&
          activeGroup !== 'xone' &&
          activeGroupMeta && (
            <div className="flex items-center justify-between">
              <span
                style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)' }}
                className="font-medium"
              >
                {activeGroupMeta.name_vi}
              </span>
            </div>
          )}

        {items.length === 0 ? (
          <EmptyState
            title={
              activeGroup === 'recent' && !isSearchActive
                ? 'Chưa có biểu tượng hay dùng'
                : 'Không tìm thấy biểu tượng phù hợp'
            }
            description={
              activeGroup === 'recent' && !isSearchActive
                ? 'Biểu tượng bạn chèn từ bảng này sẽ tự động xuất hiện ở đây (tối đa 32 mục).'
                : 'Thử từ khoá khác bằng tiếng Việt có dấu, không dấu hoặc tiếng Anh.'
            }
          />
        ) : (
          <div onKeyDown={handleGridKeyDown} className="flex flex-col gap-2">
            {indexedStickers.length > 0 && (
              <div
                role="group"
                aria-label="Danh sách sticker Xone"
                className="grid grid-cols-4 gap-2"
              >
                {indexedStickers.map(({ item, index }) => {
                  const isSelected = index === selectedIndex;
                  const shouldAnimate =
                    stickerAnimated &&
                    !prefersReducedMotion &&
                    (hoveredStickerId === item.id || focusedStickerId === item.id);
                  return (
                    <StickerTile
                      key={item.id}
                      item={item}
                      index={index}
                      isSelected={isSelected}
                      shouldAnimate={shouldAnimate}
                      bridge={bridge}
                      assetCache={assetCacheRef}
                      buttonRef={(el) => {
                        gridButtonRefs.current[index] = el;
                      }}
                      onFocusItem={(id, idx) => {
                        setFocusedStickerId(id);
                        setSelectedIndex(idx);
                      }}
                      onBlurItem={(id) => {
                        setFocusedStickerId((prev) => (prev === id ? null : prev));
                      }}
                      onHoverChange={(id, idx) => {
                        setHoveredStickerId(id);
                        if (typeof idx === 'number') setSelectedIndex(idx);
                      }}
                      onSelect={(chosen) => void handleInsert(chosen)}
                    />
                  );
                })}
              </div>
            )}

            {indexedSymbols.length > 0 && (
              <div
                role="group"
                aria-label="Danh sách biểu tượng"
                className="grid grid-cols-8 gap-1"
              >
                {indexedSymbols.map(({ item, index }) => {
                  const isSelected = index === selectedIndex;
                  return (
                    <button
                      key={item.id}
                      ref={(el) => {
                        gridButtonRefs.current[index] = el;
                      }}
                      type="button"
                      aria-label={`${item.name_vi}${item.shortcode ? ` (:${item.shortcode})` : ''}`}
                      aria-pressed={isSelected}
                      onFocus={() => setSelectedIndex(index)}
                      onMouseEnter={() => setSelectedIndex(index)}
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
            ? activeItem.kind === 'sticker'
              ? `${activeItem.name_vi} · ${stickerAnimated ? 'Dán động' : 'Dán tĩnh'}`
              : `${activeItem.glyph} ${activeItem.name_vi}${activeItem.shortcode ? ` · :${activeItem.shortcode}` : ''}`
            : 'Nhập để tìm hoặc chọn nhóm'}
        </span>
        <span className="shrink-0">
          {activeItem?.kind === 'sticker' ? 'Enter dán · Esc đóng' : 'Enter chèn · Esc đóng'}
        </span>
      </footer>
    </div>
  );
}
