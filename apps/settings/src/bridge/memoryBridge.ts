import type {
  AppStateItem,
  EngineConfigState,
  ExternalLinkKey,
  OsKind,
  RuntimeStatus,
  SettingsBridge,
  SettingsSnapshot,
  SnippetItem,
  SystemPaneKey,
  WordExceptionItem,
  WordWinner,
} from './types';

const OS_LABELS: Record<OsKind, string> = {
  macos: 'macOS',
  windows: 'Windows',
  ubuntu: 'Ubuntu',
};

const INITIAL_SNIPPETS: SnippetItem[] = [
  { id: 's1', trigger: 'xone', expansion: 'XONE Media (https://xone.vn)', enabled: true },
  { id: 's2', trigger: 'vn', expansion: 'Việt Nam', enabled: true },
  { id: 's3', trigger: 'tphcm', expansion: 'Thành phố Hồ Chí Minh', enabled: true },
];

const INITIAL_EXCEPTIONS: WordExceptionItem[] = [
  { id: 'e1', word: 'rust', winner: 'english', enabled: true },
  { id: 'e2', word: 'more', winner: 'vietnamese', enabled: true },
];

const INITIAL_APPS: AppStateItem[] = [
  {
    app_id: 'com.apple.Notes',
    app_name: 'Notes',
    icon_data_url: null,
    enabled: true,
  },
  {
    app_id: 'com.apple.Terminal',
    app_name: 'Terminal',
    icon_data_url: null,
    enabled: false,
  },
];

const DEFAULT_NOTICES = `SCOWL (Word List) — Copyright Kevin Atkinson
Tatoeba Corpus — CC BY 2.0 FR`;

export class MemorySettingsBridge implements SettingsBridge {
  private snapshot: SettingsSnapshot;
  private listeners = new Set<(snapshot: SettingsSnapshot) => void>();
  public simulateWriteError = false;
  rawEntry = false;
  public simulateLoadError = false;

  public lastOpenedLink: ExternalLinkKey | null = null;
  public lastOpenedPane: SystemPaneKey | null = null;

  constructor(os: OsKind = 'macos', version = '0.1.0') {
    this.snapshot = {
      os,
      osLabel: OS_LABELS[os],
      version,
      config: {
        enabled: true,
        method: 'telex',
        tone_style: 'modern',
        quick_consonant_start: false,
        quick_consonant_end: false,
        auto_restore_english: true,
        enable_macros: true,
        autostart: false,
        toggle_shortcut: 'ctrl_shift',
        esc_restore: true,
        remember_app_state: false,
      },
      snippets: INITIAL_SNIPPETS.map((s) => ({ ...s })),
      exceptions: INITIAL_EXCEPTIONS.map((e) => ({ ...e })),
      apps: INITIAL_APPS.map((a) => ({ ...a })),
      status: {
        agent_running: true,
        enabled: true,
        accessibility_trusted: true,
        secure_input: false,
        external_ime: false,
        disabled_by_timeout: false,
        config_warning: null,
        config_path: '~/Library/Application Support/vn.xone.type/config.toml',
        autostart_pending_approval: false,
      },
      thirdPartyNotices: DEFAULT_NOTICES,
    };
  }

  public setDevStatus(patch: Partial<RuntimeStatus>): void {
    this.snapshot = {
      ...this.snapshot,
      status: { ...this.snapshot.status, ...patch },
    };
    this.emit();
  }

  public setDevOs(os: OsKind): void {
    this.snapshot = {
      ...this.snapshot,
      os,
      osLabel: OS_LABELS[os],
    };
    this.emit();
  }

  private cloneSnapshot(): SettingsSnapshot {
    return {
      ...this.snapshot,
      config: { ...this.snapshot.config },
      snippets: this.snapshot.snippets.map((s) => ({ ...s })),
      exceptions: this.snapshot.exceptions.map((e) => ({ ...e })),
      apps: this.snapshot.apps.map((a) => ({ ...a })),
      status: { ...this.snapshot.status },
    };
  }

  private emit(): void {
    const copy = this.cloneSnapshot();
    for (const fn of this.listeners) {
      fn(copy);
    }
  }

  async getSnapshot(): Promise<SettingsSnapshot> {
    if (this.simulateLoadError) {
      throw new Error('Không thể đọc tệp cấu hình. Vui lòng thử tải lại.');
    }
    return this.cloneSnapshot();
  }

  async updateConfig(patch: Partial<EngineConfigState>): Promise<EngineConfigState> {
    if (this.simulateWriteError) {
      throw new Error('Không thể lưu thay đổi cấu hình. Đã hoàn trả giá trị cũ.');
    }
    this.snapshot = {
      ...this.snapshot,
      config: {
        ...this.snapshot.config,
        ...patch,
      },
    };
    this.emit();
    return { ...this.snapshot.config };
  }

  async addSnippet(trigger: string, expansion: string): Promise<SnippetItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể lưu từ gõ tắt mới.');
    }
    const cleanTrigger = trigger.trim();
    const cleanExpansion = expansion.trim();
    if (!cleanTrigger || !cleanExpansion) {
      throw new Error('Vui lòng nhập đầy đủ từ tắt và nội dung thay thế.');
    }
    const duplicate = this.snapshot.snippets.some(
      (s) => s.trigger.toLowerCase() === cleanTrigger.toLowerCase(),
    );
    if (duplicate) {
      throw new Error(`Từ tắt "${cleanTrigger}" đã tồn tại.`);
    }
    const item: SnippetItem = {
      id: `s-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      trigger: cleanTrigger,
      expansion: cleanExpansion,
      enabled: true,
    };
    this.snapshot = {
      ...this.snapshot,
      snippets: [item, ...this.snapshot.snippets],
    };
    this.emit();
    return { ...item };
  }

  async updateSnippet(id: string, trigger: string, expansion: string): Promise<SnippetItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể cập nhật từ gõ tắt.');
    }
    const cleanTrigger = trigger.trim();
    const cleanExpansion = expansion.trim();
    if (!cleanTrigger || !cleanExpansion) {
      throw new Error('Vui lòng nhập đầy đủ từ tắt và nội dung thay thế.');
    }
    const duplicate = this.snapshot.snippets.some(
      (s) => s.id !== id && s.trigger.toLowerCase() === cleanTrigger.toLowerCase(),
    );
    if (duplicate) {
      throw new Error(`Từ tắt "${cleanTrigger}" đã tồn tại.`);
    }
    let updated: SnippetItem | null = null;
    this.snapshot = {
      ...this.snapshot,
      snippets: this.snapshot.snippets.map((s) => {
        if (s.id === id) {
          updated = { ...s, trigger: cleanTrigger, expansion: cleanExpansion };
          return updated;
        }
        return s;
      }),
    };
    if (!updated) {
      throw new Error('Không tìm thấy từ gõ tắt cần sửa.');
    }
    this.emit();
    return { ...(updated as SnippetItem) };
  }

  async toggleSnippet(id: string, enabled: boolean): Promise<SnippetItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể thay đổi trạng thái từ gõ tắt.');
    }
    let updated: SnippetItem | null = null;
    this.snapshot = {
      ...this.snapshot,
      snippets: this.snapshot.snippets.map((s) => {
        if (s.id === id) {
          updated = { ...s, enabled };
          return updated;
        }
        return s;
      }),
    };
    if (!updated) {
      throw new Error('Không tìm thấy từ gõ tắt.');
    }
    this.emit();
    return { ...(updated as SnippetItem) };
  }

  async removeSnippet(id: string): Promise<void> {
    if (this.simulateWriteError) {
      throw new Error('Không thể xoá từ gõ tắt.');
    }
    this.snapshot = {
      ...this.snapshot,
      snippets: this.snapshot.snippets.filter((s) => s.id !== id),
    };
    this.emit();
  }

  async restoreSnippet(item: SnippetItem, index?: number): Promise<SnippetItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể hoàn tác xoá từ gõ tắt.');
    }
    const duplicate = this.snapshot.snippets.some(
      (s) => s.id === item.id || s.trigger.toLowerCase() === item.trigger.toLowerCase(),
    );
    if (duplicate) {
      throw new Error(`Từ tắt "${item.trigger}" đã tồn tại.`);
    }
    const next = [...this.snapshot.snippets];
    const insertAt =
      index === undefined ? 0 : Math.max(0, Math.min(index, next.length));
    next.splice(insertAt, 0, { ...item });
    this.snapshot = {
      ...this.snapshot,
      snippets: next,
    };
    this.emit();
    return { ...item };
  }

  async addException(word: string, winner: WordWinner): Promise<WordExceptionItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể lưu từ ngoại lệ mới.');
    }
    const cleanWord = word.trim();
    if (!cleanWord) {
      throw new Error('Vui lòng nhập từ ngoại lệ.');
    }
    if (/\s/.test(cleanWord)) {
      throw new Error('Từ ngoại lệ chỉ gồm một từ, không chứa khoảng trắng.');
    }
    if (!/^[a-z0-9]+$/i.test(cleanWord)) {
      throw new Error('Hãy nhập đúng các phím bạn bấm, không dấu. Ví dụ: rust, không phải rút.');
    }
    const duplicate = this.snapshot.exceptions.some(
      (e) => e.word.toLowerCase() === cleanWord.toLowerCase(),
    );
    if (duplicate) {
      throw new Error(`Từ "${cleanWord}" đã có trong danh sách ngoại lệ.`);
    }
    const item: WordExceptionItem = {
      id: `e-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      word: cleanWord,
      winner,
      enabled: true,
    };
    this.snapshot = {
      ...this.snapshot,
      exceptions: [item, ...this.snapshot.exceptions],
    };
    this.emit();
    return { ...item };
  }

  async updateException(
    id: string,
    word: string,
    winner: WordWinner,
  ): Promise<WordExceptionItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể cập nhật từ ngoại lệ.');
    }
    const cleanWord = word.trim();
    if (!cleanWord) {
      throw new Error('Vui lòng nhập từ ngoại lệ.');
    }
    if (/\s/.test(cleanWord)) {
      throw new Error('Từ ngoại lệ chỉ gồm một từ, không chứa khoảng trắng.');
    }
    if (!/^[a-z0-9]+$/i.test(cleanWord)) {
      throw new Error('Hãy nhập đúng các phím bạn bấm, không dấu. Ví dụ: rust, không phải rút.');
    }
    const duplicate = this.snapshot.exceptions.some(
      (e) => e.id !== id && e.word.toLowerCase() === cleanWord.toLowerCase(),
    );
    if (duplicate) {
      throw new Error(`Từ "${cleanWord}" đã có trong danh sách ngoại lệ.`);
    }
    let updated: WordExceptionItem | null = null;
    this.snapshot = {
      ...this.snapshot,
      exceptions: this.snapshot.exceptions.map((e) => {
        if (e.id === id) {
          updated = { ...e, word: cleanWord, winner };
          return updated;
        }
        return e;
      }),
    };
    if (!updated) {
      throw new Error('Không tìm thấy từ ngoại lệ cần sửa.');
    }
    this.emit();
    return { ...(updated as WordExceptionItem) };
  }

  async toggleException(id: string, enabled: boolean): Promise<WordExceptionItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể thay đổi trạng thái từ ngoại lệ.');
    }
    let updated: WordExceptionItem | null = null;
    this.snapshot = {
      ...this.snapshot,
      exceptions: this.snapshot.exceptions.map((e) => {
        if (e.id === id) {
          updated = { ...e, enabled };
          return updated;
        }
        return e;
      }),
    };
    if (!updated) {
      throw new Error('Không tìm thấy từ ngoại lệ.');
    }
    this.emit();
    return { ...(updated as WordExceptionItem) };
  }

  async removeException(id: string): Promise<void> {
    if (this.simulateWriteError) {
      throw new Error('Không thể xoá từ ngoại lệ.');
    }
    this.snapshot = {
      ...this.snapshot,
      exceptions: this.snapshot.exceptions.filter((e) => e.id !== id),
    };
    this.emit();
  }

  async restoreException(item: WordExceptionItem, index?: number): Promise<WordExceptionItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể hoàn tác xoá từ ngoại lệ.');
    }
    const duplicate = this.snapshot.exceptions.some(
      (e) => e.id === item.id || e.word.toLowerCase() === item.word.toLowerCase(),
    );
    if (duplicate) {
      throw new Error(`Từ "${item.word}" đã có trong danh sách ngoại lệ.`);
    }
    const next = [...this.snapshot.exceptions];
    const insertAt = index === undefined ? 0 : Math.max(0, Math.min(index, next.length));
    next.splice(insertAt, 0, { ...item });
    this.snapshot = {
      ...this.snapshot,
      exceptions: next,
    };
    this.emit();
    return { ...item };
  }

  async setAppState(appId: string, enabled: boolean): Promise<AppStateItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể cập nhật trạng thái ứng dụng.');
    }
    let updated: AppStateItem | null = null;
    this.snapshot = {
      ...this.snapshot,
      apps: this.snapshot.apps.map((a) => {
        if (a.app_id === appId) {
          updated = { ...a, enabled };
          return updated;
        }
        return a;
      }),
    };
    if (!updated) {
      throw new Error('Không tìm thấy ứng dụng.');
    }
    this.emit();
    return { ...(updated as AppStateItem) };
  }

  async removeAppState(appId: string): Promise<void> {
    if (this.simulateWriteError) {
      throw new Error('Không thể xoá ứng dụng khỏi danh sách.');
    }
    this.snapshot = {
      ...this.snapshot,
      apps: this.snapshot.apps.filter((a) => a.app_id !== appId),
    };
    this.emit();
  }

  async restoreAppState(item: AppStateItem, index?: number): Promise<AppStateItem> {
    if (this.simulateWriteError) {
      throw new Error('Không thể hoàn tác xoá ứng dụng.');
    }
    const duplicate = this.snapshot.apps.some((a) => a.app_id === item.app_id);
    if (duplicate) {
      throw new Error('Ứng dụng này đã có trong danh sách.');
    }
    const next = [...this.snapshot.apps];
    const insertAt = index === undefined ? 0 : Math.max(0, Math.min(index, next.length));
    next.splice(insertAt, 0, { ...item });
    this.snapshot = {
      ...this.snapshot,
      apps: next,
    };
    this.emit();
    return { ...item };
  }

  async clearAppStates(): Promise<void> {
    if (this.simulateWriteError) {
      throw new Error('Không thể xoá danh sách ứng dụng.');
    }
    this.snapshot = {
      ...this.snapshot,
      apps: [],
    };
    this.emit();
  }

  async setAgentEnabled(enabled: boolean): Promise<void> {
    if (this.simulateWriteError) {
      throw new Error('Không thể cập nhật trạng thái bộ gõ.');
    }
    this.snapshot = {
      ...this.snapshot,
      config: { ...this.snapshot.config, enabled },
      status: {
        ...this.snapshot.status,
        enabled,
        disabled_by_timeout: enabled ? false : this.snapshot.status.disabled_by_timeout,
      },
    };
    this.emit();
  }

  async setRawEntry(active: boolean): Promise<void> {
    this.rawEntry = active;
  }

  async reloadFromAgent(): Promise<SettingsSnapshot> {
    return this.getSnapshot();
  }

  async openExternalLink(key: ExternalLinkKey): Promise<void> {
    this.lastOpenedLink = key;
  }

  async openSystemPane(pane: SystemPaneKey): Promise<void> {
    this.lastOpenedPane = pane;
  }

  subscribe(listener: (snapshot: SettingsSnapshot) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }
}
