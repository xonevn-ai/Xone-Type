import { useCallback, useEffect, useLayoutEffect, useState, type ReactNode } from 'react';
import {
  Activity,
  AppWindow,
  BookOpenCheck,
  Info,
  Keyboard,
  SlidersHorizontal,
  Zap,
} from 'lucide-react';
import type {
  EngineConfigState,
  OsKind,
  PageId,
  SettingsBridge,
  SettingsSnapshot,
  SnippetItem,
  ThemeMode,
} from './bridge/types';
import { GeneralPage } from './pages/GeneralPage';
import { SnippetsPage } from './pages/SnippetsPage';
import { Banner } from './ui/Banner';
import { Button } from './ui/Button';
import { EmptyState } from './ui/EmptyState';
import { Sidebar, type SidebarItem } from './ui/Sidebar';
import { Window } from './ui/Window';

const ALL_NAV_ITEMS: SidebarItem[] = [
  {
    id: 'general',
    label: 'Chung',
    icon: <SlidersHorizontal className="w-3.5 h-3.5" />,
    iconTintVar: '--icon-general',
  },
  {
    id: 'shortcuts',
    label: 'Phím tắt',
    icon: <Keyboard className="w-3.5 h-3.5" />,
    iconTintVar: '--icon-shortcuts',
  },
  {
    id: 'snippets',
    label: 'Gõ tắt',
    icon: <Zap className="w-3.5 h-3.5" />,
    iconTintVar: '--icon-snippets',
  },
  {
    id: 'exceptions',
    label: 'Từ ngoại lệ',
    icon: <BookOpenCheck className="w-3.5 h-3.5" />,
    iconTintVar: '--icon-exceptions',
  },
  {
    id: 'apps',
    label: 'Ứng dụng',
    icon: <AppWindow className="w-3.5 h-3.5" />,
    iconTintVar: '--icon-apps',
  },
  {
    id: 'status',
    label: 'Trạng thái',
    icon: <Activity className="w-3.5 h-3.5" />,
    iconTintVar: '--icon-status',
  },
  {
    id: 'about',
    label: 'Giới thiệu',
    icon: <Info className="w-3.5 h-3.5" />,
    iconTintVar: '--icon-about',
  },
];

const READY_PAGE_IDS: ReadonlySet<PageId> = new Set<PageId>(['general', 'snippets']);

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

interface AppProps {
  bridge: SettingsBridge;
  initialOs?: OsKind;
  initialTheme?: ThemeMode;
  initialPage?: PageId;
  showAllPages?: boolean;
  devToolbar?: ReactNode;
  renderPlaceholder?: (label: string) => ReactNode;
}

export function App({
  bridge,
  initialOs = 'macos',
  initialTheme,
  initialPage = 'general',
  showAllPages = false,
  devToolbar,
  renderPlaceholder,
}: AppProps) {
  const navItems = showAllPages
    ? ALL_NAV_ITEMS
    : ALL_NAV_ITEMS.filter((item) => READY_PAGE_IDS.has(item.id));

  const [snapshot, setSnapshot] = useState<SettingsSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [activePage, setActivePage] = useState<PageId>(() =>
    navItems.some((i) => i.id === initialPage) ? initialPage : 'general',
  );
  const [theme, setTheme] = useState<ThemeMode>(() => initialTheme ?? detectSystemTheme());

  useEffect(() => {
    if (initialTheme) {
      setTheme(initialTheme);
    }
  }, [initialTheme]);

  const loadSnapshot = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const data = await bridge.getSnapshot();
      setSnapshot(data);
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : 'Không thể tải cấu hình.');
    } finally {
      setLoading(false);
    }
  }, [bridge]);

  useEffect(() => {
    void loadSnapshot();
    const unsub = bridge.subscribe((next) => {
      setSnapshot(next);
    });
    return unsub;
  }, [bridge, loadSnapshot]);

  useLayoutEffect(() => {
    const os = snapshot?.os ?? initialOs;
    document.documentElement.dataset.os = os;
    document.documentElement.dataset.theme = theme;
  }, [snapshot?.os, initialOs, theme]);

  useEffect(() => {
    if (initialTheme) return;
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = (e: MediaQueryListEvent) => {
      setTheme(e.matches ? 'dark' : 'light');
    };
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, [initialTheme]);

  const handleUpdateConfig = async (patch: Partial<EngineConfigState>) => {
    if (!snapshot) return;
    setActionError(null);
    const prev = snapshot.config;
    setSnapshot((curr) => (curr ? { ...curr, config: { ...curr.config, ...patch } } : curr));
    try {
      const saved = await bridge.updateConfig(patch);
      setSnapshot((curr) => (curr ? { ...curr, config: saved } : curr));
    } catch (err) {
      setSnapshot((curr) => {
        if (!curr) return curr;
        const reverted = { ...curr.config };
        for (const key of Object.keys(patch) as (keyof EngineConfigState)[]) {
          (reverted as Record<string, unknown>)[key] = prev[key];
        }
        return { ...curr, config: reverted };
      });
      setActionError(
        err instanceof Error ? err.message : 'Không thể lưu thay đổi. Đã hoàn trả giá trị cũ.',
      );
    }
  };

  const handleAddSnippet = async (trigger: string, expansion: string) => {
    setActionError(null);
    const created = await bridge.addSnippet(trigger, expansion);
    setSnapshot((curr) =>
      curr && !curr.snippets.some((s) => s.id === created.id)
        ? { ...curr, snippets: [created, ...curr.snippets] }
        : curr,
    );
  };

  const handleUpdateSnippet = async (id: string, trigger: string, expansion: string) => {
    setActionError(null);
    const updated = await bridge.updateSnippet(id, trigger, expansion);
    setSnapshot((curr) =>
      curr
        ? {
            ...curr,
            snippets: curr.snippets.map((s) => (s.id === id ? updated : s)),
          }
        : curr,
    );
  };

  const handleToggleSnippet = async (id: string, enabled: boolean) => {
    setActionError(null);
    try {
      const updated = await bridge.toggleSnippet(id, enabled);
      setSnapshot((curr) =>
        curr
          ? {
              ...curr,
              snippets: curr.snippets.map((s) => (s.id === id ? updated : s)),
            }
          : curr,
      );
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể cập nhật từ gõ tắt.');
    }
  };

  const handleRemoveSnippet = async (item: SnippetItem) => {
    setActionError(null);
    try {
      await bridge.removeSnippet(item.id);
      setSnapshot((curr) =>
        curr
          ? { ...curr, snippets: curr.snippets.filter((s) => s.id !== item.id) }
          : curr,
      );
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể xoá từ gõ tắt.');
      throw err;
    }
  };

  const handleUndoRemoveSnippet = async (item: SnippetItem, index: number) => {
    setActionError(null);
    try {
      const restored = await bridge.restoreSnippet(item, index);
      setSnapshot((curr) => {
        if (!curr || curr.snippets.some((s) => s.id === restored.id)) return curr;
        const next = [...curr.snippets];
        const insertAt = Math.max(0, Math.min(index, next.length));
        next.splice(insertAt, 0, restored);
        return { ...curr, snippets: next };
      });
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể hoàn tác.');
      throw err;
    }
  };

  const activeNavItem = navItems.find((i) => i.id === activePage) ?? navItems[0];
  const methodLabel = snapshot?.config.method === 'vni' ? 'VNI' : 'Telex';
  const statusLabel = snapshot
    ? snapshot.config.enabled
      ? `Tiếng Việt · ${methodLabel}`
      : 'Tiếng Anh (Tạm tắt)'
    : 'Đang tải...';

  return (
    <div className="h-screen w-screen overflow-hidden flex flex-col">
      {devToolbar}

      <div className="flex-1 min-h-0 flex">
        <Window
          title={activeNavItem.label}
          activePageId={activeNavItem.id}
          sidebar={
            <Sidebar
              items={navItems}
              activeId={activePage}
              onSelect={setActivePage}
              statusLabel={statusLabel}
            />
          }
        >
          {snapshot?.agentWarning && <Banner tone="error" message={snapshot.agentWarning} />}
          {actionError && <Banner tone="error" message={actionError} />}

          {loading ? (
            <EmptyState
              title="Đang tải cấu hình"
              description="Đang đọc thiết lập hiện tại của XONE Type."
            />
          ) : loadError || !snapshot ? (
            <EmptyState
              title="Không thể tải cấu hình"
              description={loadError ?? 'Đã xảy ra lỗi khi đọc cấu hình.'}
              action={
                <Button variant="primary" onClick={() => void loadSnapshot()}>
                  Thử lại
                </Button>
              }
            />
          ) : activePage === 'general' ? (
            <GeneralPage
              config={snapshot.config}
              osLabel={snapshot.osLabel}
              onUpdate={(patch) => void handleUpdateConfig(patch)}
            />
          ) : activePage === 'snippets' ? (
            <SnippetsPage
              enabled={snapshot.config.enable_macros}
              snippets={snapshot.snippets}
              onToggleEnabled={(enable_macros) => void handleUpdateConfig({ enable_macros })}
              onAdd={handleAddSnippet}
              onUpdate={handleUpdateSnippet}
              onToggleItem={handleToggleSnippet}
              onRemove={handleRemoveSnippet}
              onUndoRemove={handleUndoRemoveSnippet}
            />
          ) : showAllPages && renderPlaceholder ? (
            renderPlaceholder(activeNavItem.label)
          ) : null}
        </Window>
      </div>
    </div>
  );
}

export default App;
