import type {
  EngineConfigState,
  OsKind,
  SettingsBridge,
  SettingsSnapshot,
  SnippetItem,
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

export class MemorySettingsBridge implements SettingsBridge {
  private snapshot: SettingsSnapshot;
  private listeners = new Set<(snapshot: SettingsSnapshot) => void>();
  public simulateWriteError = false;
  public simulateLoadError = false;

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
        autostart: true,
      },
      snippets: INITIAL_SNIPPETS.map((s) => ({ ...s })),
    };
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

  subscribe(listener: (snapshot: SettingsSnapshot) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }
}
