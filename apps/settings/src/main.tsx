import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './theme/tokens.css';
import { App } from './App';
import { TauriSettingsBridge } from './bridge/tauriBridge';
import { PickerWindow } from './pages/PickerWindow';

const rootEl = document.getElementById('root')!;
const hasTauriRuntime = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
const isPickerView =
  typeof window !== 'undefined' &&
  new URLSearchParams(window.location.search).get('view') === 'picker';

if (import.meta.env.DEV && !hasTauriRuntime) {
  void import('./dev/DevApp').then(({ DevApp }) => {
    createRoot(rootEl).render(
      <StrictMode>
        <DevApp />
      </StrictMode>,
    );
  });
} else {
  const bridge = new TauriSettingsBridge();
  createRoot(rootEl).render(
    <StrictMode>
      {isPickerView ? <PickerWindow bridge={bridge} /> : <App bridge={bridge} />}
    </StrictMode>,
  );
}
