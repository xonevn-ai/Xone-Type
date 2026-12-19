export type OsKind = 'macos' | 'windows' | 'ubuntu';
export type ThemeMode = 'light' | 'dark';
export type InputMethod = 'telex' | 'vni';
export type ToneStyle = 'modern' | 'traditional';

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
  autostart: boolean;
}

export interface SnippetItem {
  id: string;
  trigger: string;
  expansion: string;
  enabled: boolean;
}

export interface SettingsSnapshot {
  os: OsKind;
  osLabel: string;
  version: string;
  config: EngineConfigState;
  snippets: SnippetItem[];
  agentWarning?: string | null;
}

export interface SettingsBridge {
  getSnapshot(): Promise<SettingsSnapshot>;
  updateConfig(patch: Partial<EngineConfigState>): Promise<EngineConfigState>;
  addSnippet(trigger: string, expansion: string): Promise<SnippetItem>;
  updateSnippet(id: string, trigger: string, expansion: string): Promise<SnippetItem>;
  toggleSnippet(id: string, enabled: boolean): Promise<SnippetItem>;
  removeSnippet(id: string): Promise<void>;
  restoreSnippet(item: SnippetItem, index?: number): Promise<SnippetItem>;
  subscribe(listener: (snapshot: SettingsSnapshot) => void): () => void;
}
