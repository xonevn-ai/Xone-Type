import type {
  AppStateItem,
  EngineConfigState,
  ExternalLinkKey,
  OsKind,
  PickerState,
  RecentSymbolItem,
  RuntimeStatus,
  SettingsBridge,
  SettingsSnapshot,
  ShortcodeItem,
  SnippetItem,
  SymbolGroup,
  SymbolItem,
  SystemPaneKey,
  WordExceptionItem,
  WordWinner,
} from './types';

const INITIAL_SHORTCODES: ShortcodeItem[] = [
  { code: 'tim', symbol_id: 'u_2764_fe0f', glyph: '❤️', name_vi: 'trái tim màu đỏ' },
  { code: 'cuoi', symbol_id: 'u_1f604', glyph: '😄', name_vi: 'mặt cười mắt hí miệng cười' },
  { code: 'khoc', symbol_id: 'u_1f62d', glyph: '😭', name_vi: 'mặt khóc to' },
  { code: 'lua', symbol_id: 'u_1f525', glyph: '🔥', name_vi: 'lửa' },
  { code: 'phao', symbol_id: 'u_1f389', glyph: '🎉', name_vi: 'pháo giấy buổi tiệc' },
  { code: 'ok', symbol_id: 'u_1f44c', glyph: '👌', name_vi: 'làm dấu ok' },
  { code: 'camon', symbol_id: 'u_1f64f', glyph: '🙏', name_vi: 'chắp tay cảm ơn' },
  { code: 'pho', symbol_id: 'u_1f35c', glyph: '🍜', name_vi: 'bát mì phở' },
  { code: 'caphe', symbol_id: 'u_2615', glyph: '☕', name_vi: 'cà phê đồ uống nóng' },
  { code: 'vn', symbol_id: 'u_1f1fb_1f1f3', glyph: '🇻🇳', name_vi: 'cờ: Việt Nam' },
];

const PICKER_GROUPS: SymbolGroup[] = [
  { id: 'recent', name_vi: 'Hay dùng', kind: 'recent' },
  { id: 'xone', name_vi: 'Xone', kind: 'image_pack' },
  { id: 'smileys', name_vi: 'Mặt cười & Cảm xúc', kind: 'unicode' },
  { id: 'people', name_vi: 'Con người & Cơ thể', kind: 'unicode' },
  { id: 'food', name_vi: 'Ẩm thực', kind: 'unicode' },
  { id: 'flags', name_vi: 'Cờ', kind: 'unicode' },
  { id: 'math_symbols', name_vi: 'Ký hiệu', kind: 'custom_symbols' },
];

interface DevSymbolEntry extends SymbolItem {
  variants?: string[];
  search_vi: string;
  search_ascii: string;
}

const DEV_SYMBOLS: DevSymbolEntry[] = [
  {
    id: 'u_2764_fe0f',
    group_id: 'smileys',
    glyph: '❤️',
    supports_skin_tone: false,
    name_vi: 'trái tim màu đỏ',
    name_en: 'red heart',
    shortcode: 'tim',
    search_vi: 'trái tim màu đỏ tình yêu love tim',
    search_ascii: 'trai tim mau do tinh yeu love red heart tim',
  },
  {
    id: 'u_1f604',
    group_id: 'smileys',
    glyph: '😄',
    supports_skin_tone: false,
    name_vi: 'mặt cười mắt hí miệng cười',
    name_en: 'grinning face with smiling eyes',
    shortcode: 'cuoi',
    search_vi: 'mặt cười vui cuoi',
    search_ascii: 'mat cuoi vui grinning smile cuoi',
  },
  {
    id: 'u_1f525',
    group_id: 'smileys',
    glyph: '🔥',
    supports_skin_tone: false,
    name_vi: 'lửa',
    name_en: 'fire',
    shortcode: 'lua',
    search_vi: 'lửa ngọn lửa lua',
    search_ascii: 'lua ngon lua fire hot',
  },
  {
    id: 'u_1f44b',
    group_id: 'people',
    glyph: '👋',
    variants: ['👋🏻', '👋🏼', '👋🏽', '👋🏾', '👋🏿'],
    supports_skin_tone: true,
    name_vi: 'vẫy tay chào',
    name_en: 'waving hand',
    shortcode: 'chao',
    search_vi: 'vẫy tay chào chao',
    search_ascii: 'vay tay chao waving hand wave',
  },
  {
    id: 'u_1f468_200d_1f469_200d_1f467',
    group_id: 'people',
    glyph: '👨‍👩‍👧',
    supports_skin_tone: false,
    name_vi: 'gia đình: đàn ông, phụ nữ, con gái',
    name_en: 'family: man, woman, girl',
    shortcode: 'giadinh',
    search_vi: 'gia đình giadinh',
    search_ascii: 'gia dinh family giadinh',
  },
  {
    id: 'u_1f35c',
    group_id: 'food',
    glyph: '🍜',
    supports_skin_tone: false,
    name_vi: 'bát mì',
    name_en: 'steaming bowl',
    shortcode: 'pho',
    search_vi: 'bát mì phở pho',
    search_ascii: 'bat mi pho steaming bowl noodles',
  },
  {
    id: 'u_2615',
    group_id: 'food',
    glyph: '☕',
    supports_skin_tone: false,
    name_vi: 'đồ uống nóng',
    name_en: 'hot beverage',
    shortcode: 'caphe',
    search_vi: 'cà phê trà đồ uống nóng caphe',
    search_ascii: 'ca phe tra do uong nong coffee hot beverage caphe',
  },
  {
    id: 'u_1f1fb_1f1f3',
    group_id: 'flags',
    glyph: '🇻🇳',
    supports_skin_tone: false,
    name_vi: 'cờ: Việt Nam',
    name_en: 'flag: Vietnam',
    shortcode: 'vn',
    search_vi: 'cờ việt nam vn',
    search_ascii: 'co viet nam vietnam flag vn',
  },
  {
    id: 'sym_vnd',
    group_id: 'math_symbols',
    glyph: '₫',
    supports_skin_tone: false,
    name_vi: 'Đồng Việt Nam',
    name_en: 'dong sign',
    shortcode: null,
    search_vi: 'đồng việt nam tiền tệ',
    search_ascii: 'dong viet nam tien te vnd',
  },
  {
    id: 'sym_arrow_right',
    group_id: 'math_symbols',
    glyph: '→',
    supports_skin_tone: false,
    name_vi: 'Mũi tên phải',
    name_en: 'rightwards arrow',
    shortcode: null,
    search_vi: 'mũi tên phải',
    search_ascii: 'mui ten phai arrow',
  },
  {
    id: 'sym_check_light',
    group_id: 'math_symbols',
    glyph: '✓',
    supports_skin_tone: false,
    name_vi: 'Dấu tích mảnh',
    name_en: 'check mark',
    shortcode: null,
    search_vi: 'dấu tích đúng',
    search_ascii: 'dau tich dung check mark',
  },
  {
    id: 'be-phim-cam-on',
    group_id: 'xone',
    glyph: '',
    supports_skin_tone: false,
    name_vi: 'Bé Phím · Cảm ơn',
    name_en: 'Bé Phím',
    shortcode: null,
    kind: 'sticker',
    search_vi: 'bé phím cảm ơn biết ơn',
    search_ascii: 'be phim cam on thank xone',
  },
  {
    id: 'be-phim-deadline',
    group_id: 'xone',
    glyph: '',
    supports_skin_tone: false,
    name_vi: 'Bé Phím · Deadline',
    name_en: 'Bé Phím',
    shortcode: null,
    kind: 'sticker',
    search_vi: 'bé phím deadline hạn chót',
    search_ascii: 'be phim deadline han chot xone',
  },
  {
    id: 'be-phim-het-tien',
    group_id: 'xone',
    glyph: '',
    supports_skin_tone: false,
    name_vi: 'Bé Phím · Hết tiền',
    name_en: 'Bé Phím',
    shortcode: null,
    kind: 'sticker',
    search_vi: 'bé phím hết tiền nghèo',
    search_ascii: 'be phim het tien ngheo broke xone',
  },
  {
    id: 'be-phim-luong-ve',
    group_id: 'xone',
    glyph: '',
    supports_skin_tone: false,
    name_vi: 'Bé Phím · Lương về',
    name_en: 'Bé Phím',
    shortcode: null,
    kind: 'sticker',
    search_vi: 'bé phím lương về nhận lương',
    search_ascii: 'be phim luong ve payday money xone',
  },
  {
    id: 'meo-xo-ca-phe',
    group_id: 'xone',
    glyph: '',
    supports_skin_tone: false,
    name_vi: 'Mèo Mướp Xô · Cà phê',
    name_en: 'Mèo Mướp Xô',
    shortcode: null,
    kind: 'sticker',
    search_vi: 'mèo mướp xô cà phê',
    search_ascii: 'meo muop xo ca phe coffee xone',
  },
  {
    id: 'meo-xo-pho',
    group_id: 'xone',
    glyph: '',
    supports_skin_tone: false,
    name_vi: 'Mèo Mướp Xô · Phở',
    name_en: 'Mèo Mướp Xô',
    shortcode: null,
    kind: 'sticker',
    search_vi: 'mèo mướp xô phở',
    search_ascii: 'meo muop xo pho noodle xone',
  },
  {
    id: 'meo-xo-tha-tim',
    group_id: 'xone',
    glyph: '',
    supports_skin_tone: false,
    name_vi: 'Mèo Mướp Xô · Thả tim',
    name_en: 'Mèo Mướp Xô',
    shortcode: null,
    kind: 'sticker',
    search_vi: 'mèo mướp xô thả tim yêu',
    search_ascii: 'meo muop xo tha tim love xone',
  },
  {
    id: 'meo-xo-tra-sua',
    group_id: 'xone',
    glyph: '',
    supports_skin_tone: false,
    name_vi: 'Mèo Mướp Xô · Trà sữa',
    name_en: 'Mèo Mướp Xô',
    shortcode: null,
    kind: 'sticker',
    search_vi: 'mèo mướp xô trà sữa',
    search_ascii: 'meo muop xo tra sua boba xone',
  },
];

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
  trypadActive = false;
  pickerHasTarget = true;
  pickerDismissCount = 0;
  insertedSymbols: { id: string; glyph: string; skinTone: number }[] = [];
  insertedStickers: { id: string; animated: boolean }[] = [];
  private recentSymbols: RecentSymbolItem[] = [];
  private pickerListeners = new Set<(payload: { hasTarget: boolean }) => void>();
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
        enable_emoji_shortcodes: true,
        autostart: false,
        toggle_shortcut: 'ctrl_shift',
        picker_shortcut: 'ctrl_alt_e',
        esc_restore: true,
        remember_app_state: false,
        emoji_skin_tone: 0,
        sticker_animated: true,
      },
      snippets: INITIAL_SNIPPETS.map((s) => ({ ...s })),
      shortcodes: INITIAL_SHORTCODES.map((sc) => ({ ...sc })),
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
      shortcodes: this.snapshot.shortcodes.map((sc) => ({ ...sc })),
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

  async setTrypadActive(active: boolean): Promise<void> {
    this.trypadActive = active;
  }

  async openPicker(fromTrypad: boolean): Promise<void> {
    const hasTarget = fromTrypad ? true : this.pickerHasTarget;
    for (const fn of this.pickerListeners) {
      fn({ hasTarget });
    }
  }

  async getPickerState(): Promise<PickerState> {
    const tone = this.snapshot.config.emoji_skin_tone;
    const recent = this.recentSymbols.map((r) => {
      const sym = DEV_SYMBOLS.find((s) => s.id === r.symbol_id);
      const glyph = sym?.variants && tone >= 1 && tone <= 5 ? sym.variants[tone - 1] : r.glyph;
      return { ...r, glyph };
    });
    return {
      os: this.snapshot.os,
      groups: PICKER_GROUPS.map((g) => ({ ...g })),
      recent,
      skin_tone: tone,
      sticker_animated: this.snapshot.config.sticker_animated,
      picker_shortcut: this.snapshot.config.picker_shortcut,
      has_target: this.pickerHasTarget,
      status: { ...this.snapshot.status },
    };
  }

  async searchSymbols(
    query: string,
    groupId: string | null,
    skinTone: number,
    limit: number,
  ): Promise<SymbolItem[]> {
    const clean = query.trim().replace(/^:/, '').toLowerCase();
    const resolveGlyph = (s: DevSymbolEntry) =>
      s.variants && skinTone >= 1 && skinTone <= 5 ? s.variants[skinTone - 1] : s.glyph;

    if (groupId === 'recent' && !clean) {
      return this.recentSymbols
        .map((r) => DEV_SYMBOLS.find((s) => s.id === r.symbol_id))
        .filter((s): s is DevSymbolEntry => Boolean(s))
        .slice(0, limit)
        .map((s) => ({
          id: s.id,
          group_id: 'recent',
          glyph: resolveGlyph(s),
          supports_skin_tone: s.supports_skin_tone,
          name_vi: s.name_vi,
          name_en: s.name_en,
          shortcode: s.shortcode,
        }));
    }

    const filterGroup = groupId && groupId !== 'recent' ? groupId : null;
    const isAscii = /^[\x00-\x7f]*$/.test(clean);
    return DEV_SYMBOLS.filter((s) => {
      if (filterGroup && s.group_id !== filterGroup) return false;
      if (!filterGroup && !clean && s.kind === 'sticker') return false;
      if (!clean) return true;
      if (s.glyph && s.glyph === clean) return true;
      if (s.shortcode === clean || s.shortcode?.startsWith(clean)) return true;
      return isAscii ? s.search_ascii.includes(clean) : s.search_vi.includes(clean);
    })
      .slice(0, limit)
      .map((s) => ({
        id: s.id,
        group_id: s.group_id,
        glyph: resolveGlyph(s),
        supports_skin_tone: s.supports_skin_tone,
        name_vi: s.name_vi,
        name_en: s.name_en,
        shortcode: s.shortcode,
        kind: s.kind ?? 'symbol',
      }));
  }

  async getStickerAsset(stickerId: string, kind: 'webp' | 'gif'): Promise<string> {
    if (!stickerId || stickerId.includes('/') || stickerId.includes('..')) {
      throw new Error('Mã sticker không nằm trong danh mục hợp lệ.');
    }
    const label = stickerId.replace(/^be-phim-|^meo-xo-/, '');
    const ring = kind === 'gif' ? '#047857' : '#187E3C';
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 96 96"><rect x="6" y="6" width="84" height="84" rx="20" fill="${ring}" fill-opacity="0.14" stroke="${ring}" stroke-width="3"/><text x="48" y="48" text-anchor="middle" dominant-baseline="central" font-family="sans-serif" font-size="12" fill="${ring}">${label}</text><text x="48" y="70" text-anchor="middle" font-family="sans-serif" font-size="9" fill="#64748b">${kind.toUpperCase()}</text></svg>`;
    return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
  }

  async insertSticker(stickerId: string, animated: boolean): Promise<void> {
    if (!this.snapshot.status.agent_running) {
      throw new Error('XONE Type (tiến trình nền) chưa chạy — không thể dán sticker.');
    }
    if (this.snapshot.status.secure_input) {
      throw new Error('Đang ở ô nhập liệu bảo mật (Secure Input), không thể dán.');
    }
    if (!this.pickerHasTarget) {
      throw new Error('Ứng dụng đích đã đóng hoặc không còn nhận nhập liệu.');
    }
    const sticker = DEV_SYMBOLS.find((s) => s.id === stickerId && s.kind === 'sticker');
    if (!sticker) {
      throw new Error('Mã sticker không nằm trong danh mục hợp lệ.');
    }
    this.insertedStickers.push({ id: stickerId, animated });
    this.snapshot = {
      ...this.snapshot,
      config: { ...this.snapshot.config, sticker_animated: animated },
    };
    this.emit();
  }

  async setStickerAnimated(animated: boolean): Promise<boolean> {
    this.snapshot = {
      ...this.snapshot,
      config: { ...this.snapshot.config, sticker_animated: animated },
    };
    this.emit();
    return animated;
  }

  async insertSymbol(symbolId: string, skinTone: number): Promise<void> {
    if (!this.snapshot.status.agent_running) {
      throw new Error('XONE Type (tiến trình nền) chưa chạy — không thể chèn biểu tượng.');
    }
    if (this.snapshot.status.secure_input) {
      throw new Error('Đang ở ô nhập liệu bảo mật (Secure Input), không thể chèn ký tự.');
    }
    if (!this.pickerHasTarget) {
      throw new Error('Ứng dụng đích đã đóng hoặc không còn nhận nhập liệu.');
    }
    const sym = DEV_SYMBOLS.find((s) => s.id === symbolId);
    if (!sym || skinTone < 0 || skinTone > 5) {
      throw new Error('Mã biểu tượng không nằm trong danh mục hợp lệ.');
    }
    const glyph =
      sym.variants && skinTone >= 1 && skinTone <= 5 ? sym.variants[skinTone - 1] : sym.glyph;
    this.insertedSymbols.push({ id: symbolId, glyph, skinTone });

    const existing = this.recentSymbols.find((r) => r.symbol_id === symbolId);
    this.recentSymbols = [
      {
        symbol_id: symbolId,
        count: (existing?.count ?? 0) + 1,
        glyph: sym.glyph,
        name_vi: sym.name_vi,
        supports_skin_tone: sym.supports_skin_tone,
      },
      ...this.recentSymbols.filter((r) => r.symbol_id !== symbolId),
    ].slice(0, 32);

    this.snapshot = {
      ...this.snapshot,
      config: { ...this.snapshot.config, emoji_skin_tone: skinTone },
    };
    this.emit();
  }

  async dismissPicker(): Promise<void> {
    this.pickerDismissCount += 1;
  }

  async setSkinTone(skinTone: number): Promise<number> {
    const clamped = Math.max(0, Math.min(5, skinTone));
    this.snapshot = {
      ...this.snapshot,
      config: { ...this.snapshot.config, emoji_skin_tone: clamped },
    };
    this.emit();
    return clamped;
  }

  async clearRecentSymbols(): Promise<void> {
    this.recentSymbols = [];
    this.emit();
  }

  onPickerOpened(listener: (payload: { hasTarget: boolean }) => void): () => void {
    this.pickerListeners.add(listener);
    return () => {
      this.pickerListeners.delete(listener);
    };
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
