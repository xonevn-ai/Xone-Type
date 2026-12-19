import { useMemo, useState } from 'react';
import { App } from '../App';
import { MemorySettingsBridge } from '../bridge/memoryBridge';
import type { OsKind, PageId, ThemeMode } from '../bridge/types';
import { PickerWindow } from '../pages/PickerWindow';
import { DevToolbar } from './DevToolbar';

function getInitialDevParams(): {
  os: OsKind;
  theme: ThemeMode;
  page: PageId;
  view: 'settings' | 'picker';
} {
  const prefersDark =
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-color-scheme: dark)').matches;

  if (typeof window === 'undefined') {
    return { os: 'macos', theme: prefersDark ? 'dark' : 'light', page: 'general', view: 'settings' };
  }

  const params = new URLSearchParams(window.location.search);
  const osParam = params.get('os');
  const themeParam = params.get('theme');
  const pageParam = params.get('page');
  const view = params.get('view') === 'picker' ? 'picker' : 'settings';

  const os: OsKind =
    osParam === 'windows' || osParam === 'ubuntu' || osParam === 'macos' ? osParam : 'macos';
  const theme: ThemeMode =
    themeParam === 'dark' || themeParam === 'light'
      ? themeParam
      : prefersDark
        ? 'dark'
        : 'light';
  const page: PageId =
    pageParam === 'general' ||
    pageParam === 'shortcuts' ||
    pageParam === 'snippets' ||
    pageParam === 'exceptions' ||
    pageParam === 'apps' ||
    pageParam === 'status' ||
    pageParam === 'about'
      ? pageParam
      : 'general';

  return { os, theme, page, view };
}

export function DevApp() {
  const initial = useMemo(() => getInitialDevParams(), []);
  const bridge = useMemo(() => new MemorySettingsBridge(initial.os), [initial.os]);
  const [os, setOs] = useState<OsKind>(initial.os);
  const [theme, setTheme] = useState<ThemeMode>(initial.theme);
  const [writeErrorDev, setWriteErrorDev] = useState(false);
  const [reloadNonce, setReloadNonce] = useState(0);

  if (initial.view === 'picker') {
    return <PickerWindow bridge={bridge} initialOs={os} initialTheme={theme} />;
  }

  const isScreenshotMode =
    typeof window !== 'undefined' && new URLSearchParams(window.location.search).has('os');

  return (
    <App
      key={reloadNonce}
      bridge={bridge}
      initialOs={os}
      initialTheme={theme}
      initialPage={initial.page}
      devToolbar={
        !isScreenshotMode ? (
          <DevToolbar
            os={os}
            theme={theme}
            onChangeOs={(nextOs) => {
              setOs(nextOs);
              bridge.setDevOs(nextOs);
            }}
            onChangeTheme={setTheme}
            onSimulateLoadError={() => {
              bridge.simulateLoadError = true;
              setReloadNonce((n) => n + 1);
              setTimeout(() => {
                bridge.simulateLoadError = false;
              }, 0);
            }}
            onToggleWriteError={() => {
              const next = !writeErrorDev;
              bridge.simulateWriteError = next;
              setWriteErrorDev(next);
            }}
            writeErrorEnabled={writeErrorDev}
          />
        ) : undefined
      }
    />
  );
}
