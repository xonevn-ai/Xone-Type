import { useCallback, useEffect, useLayoutEffect, useMemo, useState } from 'react';
import {
  Activity,
  AppWindow,
  BookOpenCheck,
  Info,
  Keyboard,
  SlidersHorizontal,
  Zap,
} from 'lucide-react';
import { MemorySettingsBridge } from './bridge/memoryBridge';
import type {
  EngineConfigState,
  OsKind,
  PageId,
  SettingsBridge,
  SettingsSnapshot,
  SnippetItem,
  ThemeMode,
} from './bridge/types';
import { DevToolbar } from './dev/DevToolbar';
import { GeneralPage } from './pages/GeneralPage';
import { PlaceholderPage } from './pages/PlaceholderPage';
import { SnippetsPage } from './pages/SnippetsPage';
import { Banner } from './ui/Banner';
import { Button } from './ui/Button';
import { Dialog } from './ui/Dialog';
import { EmptyState } from './ui/EmptyState';
import { Sidebar, type SidebarItem } from './ui/Sidebar';
import { Window } from './ui/Window';

const NAV_ITEMS: SidebarItem[] = [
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

function getInitialDevParams(): {
  os: OsKind;
  theme: ThemeMode;
  page: PageId;
} {
  const prefersDark =
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-color-scheme: dark)').matches;

  if (!import.meta.env.DEV || typeof window === 'undefined') {
    return {
      os: 'macos',
      theme: prefersDark ? 'dark' : 'light',
      page: 'general',
    };
  }

  const params = new URLSearchParams(window.location.search);
  const osParam = params.get('os');
  const themeParam = params.get('theme');
  const pageParam = params.get('page');

  const os: OsKind =
    osParam === 'windows' || osParam === 'ubuntu' || osParam === 'macos' ? osParam : 'macos';
  const theme: ThemeMode =
    themeParam === 'dark' || themeParam === 'light'
      ? themeParam
      : prefersDark
        ? 'dark'
        : 'light';
  const validPage = NAV_ITEMS.some((i) => i.id === pageParam);
  const page: PageId = validPage ? (pageParam as PageId) : 'general';

  return { os, theme, page };
}

interface AppProps {
  bridge?: SettingsBridge;
}

export function App({ bridge: providedBridge }: AppProps) {
  const initial = useMemo(() => getInitialDevParams(), []);
  const devMemoryBridge = useMemo(
    () => (providedBridge ? null : new MemorySettingsBridge(initial.os)),
    [providedBridge, initial.os],
  );
  const bridge = providedBridge ?? devMemoryBridge!;

  const [snapshot, setSnapshot] = useState<SettingsSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [activePage, setActivePage] = useState<PageId>(initial.page);
  const [theme, setTheme] = useState<ThemeMode>(initial.theme);
  const [tryPadOpen, setTryPadOpen] = useState(false);
  const [writeErrorDev, setWriteErrorDev] = useState(false);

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
    const os = snapshot?.os ?? initial.os;
    document.documentElement.dataset.os = os;
    document.documentElement.dataset.theme = theme;
  }, [snapshot?.os, initial.os, theme]);

  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = (e: MediaQueryListEvent) => {
      setTheme(e.matches ? 'dark' : 'light');
    };
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);

  const handleUpdateConfig = async (patch: Partial<EngineConfigState>) => {
    if (!snapshot) return;
    setActionError(null);
    const prev = snapshot.config;
    setSnapshot((curr) => (curr ? { ...curr, config: { ...curr.config, ...patch } } : curr));
    try {
      await bridge.updateConfig(patch);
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
    await bridge.addSnippet(trigger, expansion);
  };

  const handleUpdateSnippet = async (id: string, trigger: string, expansion: string) => {
    setActionError(null);
    await bridge.updateSnippet(id, trigger, expansion);
  };

  const handleToggleSnippet = async (id: string, enabled: boolean) => {
    setActionError(null);
    try {
      await bridge.toggleSnippet(id, enabled);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể cập nhật từ gõ tắt.');
    }
  };

  const handleRemoveSnippet = async (item: SnippetItem) => {
    setActionError(null);
    try {
      await bridge.removeSnippet(item.id);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể xoá từ gõ tắt.');
      throw err;
    }
  };

  const handleUndoRemoveSnippet = async (item: SnippetItem, index: number) => {
    setActionError(null);
    try {
      await bridge.restoreSnippet(item, index);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể hoàn tác.');
      throw err;
    }
  };

  const activeNavItem = NAV_ITEMS.find((i) => i.id === activePage) ?? NAV_ITEMS[0];
  const methodLabel = snapshot?.config.method === 'vni' ? 'VNI' : 'Telex';
  const statusLabel = snapshot
    ? snapshot.config.enabled
      ? `Tiếng Việt · ${methodLabel}`
      : 'Tiếng Anh (Tạm tắt)'
    : 'Đang tải...';

  const isScreenshotMode =
    import.meta.env.DEV &&
    typeof window !== 'undefined' &&
    new URLSearchParams(window.location.search).has('os');

  return (
    <div className="h-screen w-screen overflow-hidden flex flex-col">
      {import.meta.env.DEV && devMemoryBridge && !isScreenshotMode && (
        <DevToolbar
          os={snapshot?.os ?? initial.os}
          theme={theme}
          onChangeOs={(nextOs) => devMemoryBridge.setDevOs(nextOs)}
          onChangeTheme={setTheme}
          onSimulateLoadError={() => {
            devMemoryBridge.simulateLoadError = true;
            void loadSnapshot().finally(() => {
              devMemoryBridge.simulateLoadError = false;
            });
          }}
          onToggleWriteError={() => {
            const next = !writeErrorDev;
            devMemoryBridge.simulateWriteError = next;
            setWriteErrorDev(next);
          }}
          writeErrorEnabled={writeErrorDev}
        />
      )}

      <div className="flex-1 min-h-0 flex">
        <Window
          title={activeNavItem.label}
          activePageId={activeNavItem.id}
          onOpenTryPad={() => setTryPadOpen(true)}
          sidebar={
            <Sidebar
              items={NAV_ITEMS}
              activeId={activePage}
              onSelect={setActivePage}
              statusLabel={statusLabel}
            />
          }
        >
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
          ) : (
            <PlaceholderPage title={activeNavItem.label} />
          )}
        </Window>
      </div>

      <Dialog
        open={tryPadOpen}
        title="Gõ thử"
        onClose={() => setTryPadOpen(false)}
        footer={<Button onClick={() => setTryPadOpen(false)}>Đóng</Button>}
      >
        <EmptyState
          title="Khung gõ thử qua lõi Rust (WASM)"
          description="Màn Gõ thử kết nối crate xone-ime-wasm sẽ được hoàn thiện ở cổng U2."
        />
      </Dialog>
    </div>
  );
}

export default App;
