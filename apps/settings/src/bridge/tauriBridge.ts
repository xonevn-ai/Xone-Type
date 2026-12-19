import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AppStateItem,
  EngineConfigState,
  ExternalLinkKey,
  SettingsBridge,
  SettingsSnapshot,
  SnippetItem,
  SystemPaneKey,
  WordExceptionItem,
  WordWinner,
} from './types';

/** Tauri từ chối lệnh bằng một chuỗi; giao diện chỉ đọc `Error.message`. */
async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (err) {
    throw err instanceof Error ? err : new Error(String(err));
  }
}

export class TauriSettingsBridge implements SettingsBridge {
  getSnapshot(): Promise<SettingsSnapshot> {
    return invoke<SettingsSnapshot>('get_snapshot');
  }

  updateConfig(patch: Partial<EngineConfigState>): Promise<EngineConfigState> {
    return invoke<EngineConfigState>('update_config', { patch });
  }

  addSnippet(trigger: string, expansion: string): Promise<SnippetItem> {
    return invoke<SnippetItem>('add_snippet', { trigger, expansion });
  }

  updateSnippet(id: string, trigger: string, expansion: string): Promise<SnippetItem> {
    return invoke<SnippetItem>('update_snippet', { id, trigger, expansion });
  }

  toggleSnippet(id: string, enabled: boolean): Promise<SnippetItem> {
    return invoke<SnippetItem>('toggle_snippet', { id, enabled });
  }

  removeSnippet(id: string): Promise<void> {
    return invoke<void>('remove_snippet', { id });
  }

  restoreSnippet(item: SnippetItem, index?: number): Promise<SnippetItem> {
    return invoke<SnippetItem>('restore_snippet', { item, index });
  }

  addException(word: string, winner: WordWinner): Promise<WordExceptionItem> {
    return invoke<WordExceptionItem>('add_exception', { word, winner });
  }

  updateException(
    id: string,
    word: string,
    winner: WordWinner,
  ): Promise<WordExceptionItem> {
    return invoke<WordExceptionItem>('update_exception', { id, word, winner });
  }

  toggleException(id: string, enabled: boolean): Promise<WordExceptionItem> {
    return invoke<WordExceptionItem>('toggle_exception', { id, enabled });
  }

  removeException(id: string): Promise<void> {
    return invoke<void>('remove_exception', { id });
  }

  restoreException(item: WordExceptionItem, index?: number): Promise<WordExceptionItem> {
    return invoke<WordExceptionItem>('restore_exception', { item, index });
  }

  setAppState(appId: string, enabled: boolean): Promise<AppStateItem> {
    return invoke<AppStateItem>('set_app_state', { appId, enabled });
  }

  removeAppState(appId: string): Promise<void> {
    return invoke<void>('remove_app_state', { appId });
  }

  restoreAppState(item: AppStateItem, index?: number): Promise<AppStateItem> {
    return invoke<AppStateItem>('restore_app_state', { item, index });
  }

  clearAppStates(): Promise<void> {
    return invoke<void>('clear_app_states');
  }

  setAgentEnabled(enabled: boolean): Promise<void> {
    return invoke<void>('set_agent_enabled', { enabled });
  }

  setRawEntry(active: boolean): Promise<void> {
    return invoke<void>('set_raw_entry', { active });
  }

  reloadFromAgent(): Promise<SettingsSnapshot> {
    return invoke<SettingsSnapshot>('reload_from_agent');
  }

  openExternalLink(key: ExternalLinkKey): Promise<void> {
    return invoke<void>('open_external_link', { key });
  }

  openSystemPane(pane: SystemPaneKey): Promise<void> {
    return invoke<void>('open_system_pane', { pane });
  }

  subscribe(listener: (snapshot: SettingsSnapshot) => void): () => void {
    let active = true;
    let unlistenFn: (() => void) | null = null;

    void listen<SettingsSnapshot>('settings-updated', (event) => {
      if (active) {
        listener(event.payload);
      }
    }).then((unlisten) => {
      if (active) {
        unlistenFn = unlisten;
      } else {
        unlisten();
      }
    });

    return () => {
      active = false;
      if (unlistenFn) {
        unlistenFn();
        unlistenFn = null;
      }
    };
  }
}
