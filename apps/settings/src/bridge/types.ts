export type OsKind = 'macos' | 'windows' | 'ubuntu';
export type ThemeMode = 'light' | 'dark';
export type InputMethod = 'telex' | 'vni';
export type ToneStyle = 'modern' | 'traditional';
export type ToggleShortcutKind = 'ctrl_shift' | 'double_shift' | 'disabled';
export type PickerShortcutKind = 'ctrl_alt_e' | 'ctrl_shift_e' | 'disabled';
export type WordWinner = 'english' | 'vietnamese';
export type SystemPaneKey = 'accessibility' | 'keyboard' | 'login_items' | 'config_dir';
export type ExternalLinkKey = 'website' | 'github';

export type PageId =
  | 'general'
  | 'shortcuts'
  | 'snippets'
  | 'exceptions'
  | 'apps'
  | 'status'
  | 'about';

export interface EngineConfigState {
  enabled: boolean;
  method: InputMethod;
  tone_style: ToneStyle;
  quick_consonant_start: boolean;
  quick_consonant_end: boolean;
  auto_restore_english: boolean;
  enable_macros: boolean;
  enable_emoji_shortcodes: boolean;
  autostart: boolean;
  toggle_shortcut: ToggleShortcutKind;
  picker_shortcut: PickerShortcutKind;
  esc_restore: boolean;
  remember_app_state: boolean;
  emoji_skin_tone: number;
  sticker_animated: boolean;
}

export interface ShortcodeItem {
  code: string;
  symbol_id: string;
  glyph: string;
  name_vi: string;
}

export interface SymbolGroup {
  id: string;
  name_vi: string;
  kind: 'recent' | 'unicode' | 'custom_symbols' | 'image_pack';
}

export interface SymbolItem {
  id: string;
  group_id: string;
  glyph: string;
  supports_skin_tone: boolean;
  name_vi: string;
  name_en: string;
  shortcode: string | null;
  kind?: 'symbol' | 'sticker';
}

export interface RecentSymbolItem {
  symbol_id: string;
  count: number;
  glyph: string;
  name_vi: string;
  supports_skin_tone: boolean;
}

export interface PickerState {
  os: OsKind;
  groups: SymbolGroup[];
  recent: RecentSymbolItem[];
  skin_tone: number;
  sticker_animated: boolean;
  picker_shortcut: PickerShortcutKind;
  has_target: boolean;
  status: RuntimeStatus;
}

export interface SnippetItem {
  id: string;
  trigger: string;
  expansion: string;
  enabled: boolean;
}

export interface WordExceptionItem {
  id: string;
  word: string;
  winner: WordWinner;
  enabled: boolean;
}

export interface AppStateItem {
  app_id: string;
  app_name: string;
  icon_data_url: string | null;
  enabled: boolean;
}

export interface RuntimeStatus {
  agent_running: boolean;
  enabled: boolean;
  accessibility_trusted: boolean;
  secure_input: boolean;
  external_ime: boolean;
  disabled_by_timeout: boolean;
  config_warning: string | null;
  config_path: string;
  autostart_pending_approval: boolean;
}

export interface SettingsSnapshot {
  os: OsKind;
  osLabel: string;
  version: string;
  config: EngineConfigState;
  snippets: SnippetItem[];
  shortcodes: ShortcodeItem[];
  exceptions: WordExceptionItem[];
  apps: AppStateItem[];
  status: RuntimeStatus;
  agentWarning?: string | null;
  thirdPartyNotices: string;
}

export interface SettingsBridge {
  getSnapshot(): Promise<SettingsSnapshot>;
  updateConfig(patch: Partial<EngineConfigState>): Promise<EngineConfigState>;
  addSnippet(trigger: string, expansion: string): Promise<SnippetItem>;
  updateSnippet(id: string, trigger: string, expansion: string): Promise<SnippetItem>;
  toggleSnippet(id: string, enabled: boolean): Promise<SnippetItem>;
  removeSnippet(id: string): Promise<void>;
  restoreSnippet(item: SnippetItem, index?: number): Promise<SnippetItem>;
  addException(word: string, winner: WordWinner): Promise<WordExceptionItem>;
  updateException(id: string, word: string, winner: WordWinner): Promise<WordExceptionItem>;
  toggleException(id: string, enabled: boolean): Promise<WordExceptionItem>;
  removeException(id: string): Promise<void>;
  restoreException(item: WordExceptionItem, index?: number): Promise<WordExceptionItem>;
  setAppState(appId: string, enabled: boolean): Promise<AppStateItem>;
  removeAppState(appId: string): Promise<void>;
  restoreAppState(item: AppStateItem, index?: number): Promise<AppStateItem>;
  clearAppStates(): Promise<void>;
  setAgentEnabled(enabled: boolean): Promise<void>;
  /** Tạm ngừng bỏ dấu trong cửa sổ Cài đặt để ô nhập nhận đúng phím thô. */
  setRawEntry(active: boolean): Promise<void>;
  setTrypadActive(active: boolean): Promise<void>;
  openPicker(fromTrypad: boolean): Promise<void>;
  getPickerState(): Promise<PickerState>;
  searchSymbols(
    query: string,
    groupId: string | null,
    skinTone: number,
    limit: number,
  ): Promise<SymbolItem[]>;
  insertSymbol(symbolId: string, skinTone: number): Promise<void>;
  getStickerAsset(stickerId: string, kind: 'webp' | 'gif'): Promise<string>;
  insertSticker(stickerId: string, animated: boolean): Promise<void>;
  setStickerAnimated(animated: boolean): Promise<boolean>;
  dismissPicker(): Promise<void>;
  setSkinTone(skinTone: number): Promise<number>;
  clearRecentSymbols(): Promise<void>;
  onPickerOpened(listener: (payload: { hasTarget: boolean }) => void): () => void;
  reloadFromAgent(): Promise<SettingsSnapshot>;
  openExternalLink(key: ExternalLinkKey): Promise<void>;
  openSystemPane(pane: SystemPaneKey): Promise<void>;
  subscribe(listener: (snapshot: SettingsSnapshot) => void): () => void;
}
