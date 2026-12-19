import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './theme/tokens.css';
import { App } from './App';
import { TauriSettingsBridge } from './bridge/tauriBridge';

const rootEl = document.getElementById('root')!;
const hasTauriRuntime = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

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
      <App bridge={bridge} />
    </StrictMode>,
  );
}
