import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  EngineConfigState,
  SettingsBridge,
  SettingsSnapshot,
  SnippetItem,
} from './types';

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
