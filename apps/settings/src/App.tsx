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
  AppStateItem,
  EngineConfigState,
  ExternalLinkKey,
  OsKind,
  PageId,
  SettingsBridge,
  SettingsSnapshot,
  SnippetItem,
  SystemPaneKey,
  ThemeMode,
  WordExceptionItem,
  WordWinner,
} from './bridge/types';
import { AboutPage } from './pages/AboutPage';
import { AppsPage } from './pages/AppsPage';
import { ExceptionsPage } from './pages/ExceptionsPage';
import { GeneralPage } from './pages/GeneralPage';
import { ShortcutsPage } from './pages/ShortcutsPage';
import { SnippetsPage } from './pages/SnippetsPage';
import { StatusPage } from './pages/StatusPage';
import { TryPadDialog } from './pages/TryPadDialog';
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
  devToolbar?: ReactNode;
}

export function App({
  bridge,
  initialOs = 'macos',
  initialTheme,
  initialPage = 'general',
  devToolbar,
}: AppProps) {
  const navItems = ALL_NAV_ITEMS;

  const [snapshot, setSnapshot] = useState<SettingsSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [tryPadOpen, setTryPadOpen] = useState(false);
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
    // Cửa sổ lần trước có thể đóng đột ngột khi đang tạm ngừng bỏ dấu.
    bridge.setRawEntry(false).catch(() => undefined);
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

  const handleAddException = async (word: string, winner: WordWinner) => {
    setActionError(null);
    const created = await bridge.addException(word, winner);
    setSnapshot((curr) =>
      curr && !curr.exceptions.some((e) => e.id === created.id)
        ? { ...curr, exceptions: [created, ...curr.exceptions] }
        : curr,
    );
  };

  const handleUpdateException = async (id: string, word: string, winner: WordWinner) => {
    setActionError(null);
    const updated = await bridge.updateException(id, word, winner);
    setSnapshot((curr) =>
      curr
        ? {
            ...curr,
            exceptions: curr.exceptions.map((e) => (e.id === id ? updated : e)),
          }
        : curr,
    );
  };

  const handleToggleException = async (id: string, enabled: boolean) => {
    setActionError(null);
    try {
      const updated = await bridge.toggleException(id, enabled);
      setSnapshot((curr) =>
        curr
          ? {
              ...curr,
              exceptions: curr.exceptions.map((e) => (e.id === id ? updated : e)),
            }
          : curr,
      );
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể cập nhật từ ngoại lệ.');
    }
  };

  const handleRemoveException = async (item: WordExceptionItem) => {
    setActionError(null);
    try {
      await bridge.removeException(item.id);
      setSnapshot((curr) =>
        curr
          ? { ...curr, exceptions: curr.exceptions.filter((e) => e.id !== item.id) }
          : curr,
      );
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể xoá từ ngoại lệ.');
      throw err;
    }
  };

  const handleUndoRemoveException = async (item: WordExceptionItem, index: number) => {
    setActionError(null);
    try {
      const restored = await bridge.restoreException(item, index);
      setSnapshot((curr) => {
        if (!curr || curr.exceptions.some((e) => e.id === restored.id)) return curr;
        const next = [...curr.exceptions];
        const insertAt = Math.max(0, Math.min(index, next.length));
        next.splice(insertAt, 0, restored);
        return { ...curr, exceptions: next };
      });
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể hoàn tác.');
      throw err;
    }
  };

  const handleRawEntry = useCallback(
    (active: boolean) => {
      // Tiến trình nền chưa chạy thì không có gì để tạm ngừng.
      bridge.setRawEntry(active).catch(() => undefined);
    },
    [bridge],
  );

  const handleSetAppEnabled = async (appId: string, enabled: boolean) => {
    setActionError(null);
    try {
      const updated = await bridge.setAppState(appId, enabled);
      setSnapshot((curr) =>
        curr
          ? {
              ...curr,
              apps: curr.apps.map((a) => (a.app_id === appId ? updated : a)),
            }
          : curr,
      );
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể cập nhật ứng dụng.');
    }
  };

  const handleRemoveApp = async (item: AppStateItem) => {
    setActionError(null);
    try {
      await bridge.removeAppState(item.app_id);
      setSnapshot((curr) =>
        curr ? { ...curr, apps: curr.apps.filter((a) => a.app_id !== item.app_id) } : curr,
      );
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể xoá ứng dụng.');
      throw err;
    }
  };

  const handleUndoRemoveApp = async (item: AppStateItem, index: number) => {
    setActionError(null);
    try {
      const restored = await bridge.restoreAppState(item, index);
      setSnapshot((curr) => {
        if (!curr || curr.apps.some((a) => a.app_id === restored.app_id)) return curr;
        const next = [...curr.apps];
        const insertAt = Math.max(0, Math.min(index, next.length));
        next.splice(insertAt, 0, restored);
        return { ...curr, apps: next };
      });
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể hoàn tác.');
      throw err;
    }
  };

  const handleClearApps = async () => {
    setActionError(null);
    try {
      await bridge.clearAppStates();
      setSnapshot((curr) => (curr ? { ...curr, apps: [] } : curr));
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể xoá danh sách ứng dụng.');
      throw err;
    }
  };

  const handleRefreshStatus = async () => {
    setActionError(null);
    try {
      const next = await bridge.reloadFromAgent();
      setSnapshot(next);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể làm mới trạng thái.');
    }
  };

  const handleReenableAgent = async () => {
    setActionError(null);
    try {
      await bridge.setAgentEnabled(true);
      await handleRefreshStatus();
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể bật lại bộ gõ.');
    }
  };

  const handleOpenLink = async (key: ExternalLinkKey) => {
    setActionError(null);
    try {
      await bridge.openExternalLink(key);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể mở liên kết.');
    }
  };

  const handleOpenPane = async (pane: SystemPaneKey) => {
    setActionError(null);
    try {
      await bridge.openSystemPane(pane);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : 'Không thể mở Cài đặt hệ thống.');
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
          showTryPad={Boolean(snapshot && !loading && !loadError)}
          onOpenTryPad={() => setTryPadOpen(true)}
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
          ) : activePage === 'shortcuts' ? (
            <ShortcutsPage
              config={snapshot.config}
              os={snapshot.os}
              onUpdate={(patch) => void handleUpdateConfig(patch)}
            />
          ) : activePage === 'snippets' ? (
            <SnippetsPage
              enabled={snapshot.config.enable_macros}
              emojiShortcodesEnabled={snapshot.config.enable_emoji_shortcodes}
              snippets={snapshot.snippets}
              shortcodes={snapshot.shortcodes}
              onToggleEnabled={(enable_macros) => void handleUpdateConfig({ enable_macros })}
              onToggleEmojiShortcodes={(enable_emoji_shortcodes) =>
                void handleUpdateConfig({ enable_emoji_shortcodes })
              }
              onAdd={handleAddSnippet}
              onUpdate={handleUpdateSnippet}
              onToggleItem={handleToggleSnippet}
              onRemove={handleRemoveSnippet}
              onUndoRemove={handleUndoRemoveSnippet}
            />
          ) : activePage === 'exceptions' ? (
            <ExceptionsPage
              exceptions={snapshot.exceptions}
              onAdd={handleAddException}
              onUpdate={handleUpdateException}
              onToggleItem={handleToggleException}
              onRemove={handleRemoveException}
              onUndoRemove={handleUndoRemoveException}
              onRawEntry={handleRawEntry}
            />
          ) : activePage === 'apps' ? (
            <AppsPage
              rememberAppState={snapshot.config.remember_app_state}
              apps={snapshot.apps}
              onToggleRemember={(remember_app_state) =>
                void handleUpdateConfig({ remember_app_state })
              }
              onSetAppEnabled={handleSetAppEnabled}
              onRemoveApp={handleRemoveApp}
              onUndoRemoveApp={handleUndoRemoveApp}
              onClearApps={handleClearApps}
            />
          ) : activePage === 'status' ? (
            <StatusPage
              config={snapshot.config}
              os={snapshot.os}
              status={snapshot.status}
              onRefresh={handleRefreshStatus}
              onReenableAgent={handleReenableAgent}
              onOpenPane={handleOpenPane}
            />
          ) : (
            <AboutPage
              version={snapshot.version}
              thirdPartyNotices={snapshot.thirdPartyNotices}
              onOpenLink={handleOpenLink}
            />
          )}
        </Window>
      </div>

      {snapshot && (
        <TryPadDialog
          open={tryPadOpen}
          config={snapshot.config}
          status={snapshot.status}
          onClose={() => setTryPadOpen(false)}
          onTrypadActive={(active) => void bridge.setTrypadActive(active).catch(() => undefined)}
          onOpenEmojiPicker={() => void bridge.openPicker(true).catch((err) => {
            setActionError(err instanceof Error ? err.message : 'Không thể mở bảng chọn emoji.');
          })}
        />
      )}
    </div>
  );
}

export default App;
