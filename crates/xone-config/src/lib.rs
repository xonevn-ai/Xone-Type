//! Đọc và ghi file cấu hình TOML cho XONE Type.
//!
//! Mọi lần ghi thực hiện theo trình tự: khoá file -> đọc lại -> sửa -> ghi file tạm -> fsync -> rename.
//! File hỏng hoặc có `version` mới hơn sẽ chạy bằng mặc định và KHÔNG bị ghi đè.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use xone_ime_core::{EngineConfig, InputMethod, ToneStyle, Winner};

pub const CONFIG_VERSION: u32 = 1;
pub const BUNDLE_ID: &str = "vn.xone.type";

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum InputMethodConfig {
    #[default]
    Telex,
    Vni,
}

impl From<InputMethod> for InputMethodConfig {
    fn from(value: InputMethod) -> Self {
        match value {
            InputMethod::Telex => Self::Telex,
            InputMethod::Vni => Self::Vni,
        }
    }
}

impl From<InputMethodConfig> for InputMethod {
    fn from(value: InputMethodConfig) -> Self {
        match value {
            InputMethodConfig::Telex => Self::Telex,
            InputMethodConfig::Vni => Self::Vni,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ToneStyleConfig {
    #[default]
    Modern,
    Traditional,
}

impl From<ToneStyle> for ToneStyleConfig {
    fn from(value: ToneStyle) -> Self {
        match value {
            ToneStyle::Modern => Self::Modern,
            ToneStyle::Traditional => Self::Traditional,
        }
    }
}

impl From<ToneStyleConfig> for ToneStyle {
    fn from(value: ToneStyleConfig) -> Self {
        match value {
            ToneStyleConfig::Modern => Self::Modern,
            ToneStyleConfig::Traditional => Self::Traditional,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ToggleShortcut {
    #[default]
    CtrlShift,
    DoubleShift,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PickerShortcut {
    #[default]
    CtrlAltE,
    CtrlShiftE,
    Disabled,
}

pub const MAX_RECENT_SYMBOLS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentSymbolConfig {
    pub symbol_id: String,
    #[serde(default = "default_one")]
    pub count: u32,
}

fn default_one() -> u32 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WordWinnerConfig {
    #[default]
    English,
    Vietnamese,
}

impl From<WordWinnerConfig> for Winner {
    fn from(value: WordWinnerConfig) -> Self {
        match value {
            WordWinnerConfig::English => Self::English,
            WordWinnerConfig::Vietnamese => Self::Vietnamese,
        }
    }
}

impl From<Winner> for WordWinnerConfig {
    fn from(value: Winner) -> Self {
        match value {
            Winner::English => Self::English,
            Winner::Vietnamese => Self::Vietnamese,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnippetConfig {
    pub id: String,
    pub trigger: String,
    pub expansion: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordExceptionConfig {
    pub id: String,
    pub word: String,
    #[serde(default)]
    pub winner: WordWinnerConfig,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppStateConfig {
    pub app_id: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    pub enabled: bool,
    pub method: InputMethodConfig,
    pub tone_style: ToneStyleConfig,
    pub quick_consonant_start: bool,
    pub quick_consonant_end: bool,
    pub auto_restore_english: bool,
    pub enable_macros: bool,
    pub enable_emoji_shortcodes: bool,
    pub autostart: bool,
    pub toggle_shortcut: ToggleShortcut,
    pub picker_shortcut: PickerShortcut,
    pub esc_restore: bool,
    pub remember_app_state: bool,
    pub emoji_skin_tone: u8,
    #[serde(default = "default_true")]
    pub sticker_animated: bool,
    pub snippets: Vec<SnippetConfig>,
    pub word_exceptions: Vec<WordExceptionConfig>,
    pub app_states: Vec<AppStateConfig>,
    pub recent_symbols: Vec<RecentSymbolConfig>,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        let eng = EngineConfig::default();
        Self {
            version: CONFIG_VERSION,
            enabled: eng.enabled,
            method: eng.method.into(),
            tone_style: eng.tone_style.into(),
            quick_consonant_start: eng.quick_consonant_start,
            quick_consonant_end: eng.quick_consonant_end,
            auto_restore_english: eng.auto_restore_english,
            enable_macros: eng.enable_macros,
            enable_emoji_shortcodes: eng.enable_emoji_shortcodes,
            autostart: false,
            toggle_shortcut: ToggleShortcut::default(),
            picker_shortcut: PickerShortcut::default(),
            esc_restore: true,
            remember_app_state: false,
            emoji_skin_tone: 0,
            sticker_animated: true,
            snippets: Vec::new(),
            word_exceptions: Vec::new(),
            app_states: Vec::new(),
            recent_symbols: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn to_engine_config(&self) -> EngineConfig {
        EngineConfig {
            enabled: self.enabled,
            method: self.method.into(),
            tone_style: self.tone_style.into(),
            quick_consonant_start: self.quick_consonant_start,
            quick_consonant_end: self.quick_consonant_end,
            auto_restore_english: self.auto_restore_english,
            enable_macros: self.enable_macros,
            enable_emoji_shortcodes: self.enable_emoji_shortcodes,
        }
    }

    pub fn apply_engine_config(&mut self, cfg: EngineConfig) {
        self.enabled = cfg.enabled;
        self.method = cfg.method.into();
        self.tone_style = cfg.tone_style.into();
        self.quick_consonant_start = cfg.quick_consonant_start;
        self.quick_consonant_end = cfg.quick_consonant_end;
        self.auto_restore_english = cfg.auto_restore_english;
        self.enable_macros = cfg.enable_macros;
        self.enable_emoji_shortcodes = cfg.enable_emoji_shortcodes;
    }

    /// Ghi nhận 1 lần chèn biểu tượng vào nhóm Hay dùng (tối đa 32 mục, không lưu tên/ký tự tự do).
    pub fn record_recent_symbol(&mut self, symbol_id: &str) {
        if let Some(pos) = self
            .recent_symbols
            .iter()
            .position(|entry| entry.symbol_id == symbol_id)
        {
            let mut item = self.recent_symbols.remove(pos);
            item.count = item.count.saturating_add(1);
            self.recent_symbols.insert(0, item);
        } else {
            self.recent_symbols.insert(
                0,
                RecentSymbolConfig {
                    symbol_id: symbol_id.to_string(),
                    count: 1,
                },
            );
            if self.recent_symbols.len() > MAX_RECENT_SYMBOLS {
                self.recent_symbols.truncate(MAX_RECENT_SYMBOLS);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadStatus {
    Loaded(AppConfig),
    MissingDefault(AppConfig),
    CorruptedOrNewer { config: AppConfig, reason: String },
}

impl LoadStatus {
    pub fn config(&self) -> &AppConfig {
        match self {
            Self::Loaded(c)
            | Self::MissingDefault(c)
            | Self::CorruptedOrNewer { config: c, .. } => c,
        }
    }

    pub fn warning(&self) -> Option<&str> {
        match self {
            Self::CorruptedOrNewer { reason, .. } => Some(reason.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum ConfigError {
    MissingHomeDir,
    InvalidPath,
    Io(std::io::Error),
    CorruptedOrNewer(String),
    Serialize(String),
    Validation(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingHomeDir => write!(f, "Không tìm thấy thư mục người dùng"),
            Self::InvalidPath => write!(f, "Đường dẫn file cấu hình không hợp lệ"),
            Self::Io(e) => write!(f, "Lỗi đọc/ghi cấu hình: {e}"),
            Self::CorruptedOrNewer(msg) => write!(f, "{msg}"),
            Self::Serialize(msg) => write!(f, "Không tuần tự hoá được cấu hình: {msg}"),
            Self::Validation(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<std::io::Error> for ConfigError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

/// Đường dẫn mặc định của file `config.toml` theo từng hệ điều hành.
pub fn default_config_path() -> Result<PathBuf, ConfigError> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").ok_or(ConfigError::MissingHomeDir)?;
        Ok(PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join(BUNDLE_ID)
            .join("config.toml"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return Ok(PathBuf::from(xdg).join("xone-type").join("config.toml"));
        }
        let home = std::env::var_os("HOME").ok_or(ConfigError::MissingHomeDir)?;
        Ok(PathBuf::from(home)
            .join(".config")
            .join("xone-type")
            .join("config.toml"))
    }
    #[cfg(windows)]
    {
        let appdata = std::env::var_os("APPDATA").ok_or(ConfigError::MissingHomeDir)?;
        Ok(PathBuf::from(appdata).join("XONE Type").join("config.toml"))
    }
}

fn ensure_private_dir(dir: &Path) -> Result<(), ConfigError> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn open_private_rw(path: &Path) -> Result<File, ConfigError> {
    let mut opts = OpenOptions::new();
    opts.read(true).write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let file = opts.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

fn lock_path_for(config_path: &Path) -> Result<PathBuf, ConfigError> {
    let parent = config_path.parent().ok_or(ConfigError::InvalidPath)?;
    Ok(parent.join("config.lock"))
}

#[derive(Deserialize)]
struct VersionProbe {
    version: Option<u32>,
}

/// Mô tả lỗi TOML chỉ bằng số dòng. Không dùng thông điệp gốc vì nó trích nguyên văn nội dung file,
/// có thể là nội dung gõ tắt của người dùng.
fn describe_toml_error(raw: &str, err: &toml::de::Error) -> String {
    match err.span().and_then(|span| raw.get(..span.start)) {
        Some(before) => format!(
            "File config.toml bị lỗi ở dòng {}",
            before.matches('\n').count() + 1
        ),
        None => "File config.toml bị lỗi".to_string(),
    }
}

fn parse_config_str(raw: &str) -> Result<AppConfig, String> {
    let probe: VersionProbe = toml::from_str(raw).map_err(|e| describe_toml_error(raw, &e))?;
    let ver = probe.version.ok_or_else(|| {
        "File config.toml thiếu trường version; đang dùng cấu hình mặc định".to_string()
    })?;
    if ver == 0 || ver > CONFIG_VERSION {
        return Err(format!(
            "File config.toml có version={ver} mới hơn bản hỗ trợ ({CONFIG_VERSION})"
        ));
    }
    toml::from_str::<AppConfig>(raw).map_err(|e| describe_toml_error(raw, &e))
}

/// Đọc cấu hình tại `path`. Nếu file thiếu, hỏng hoặc version mới hơn thì trả về mặc định và
/// không chạm vào file trên đĩa.
pub fn load_at(path: &Path) -> Result<LoadStatus, ConfigError> {
    if !path.exists() {
        return Ok(LoadStatus::MissingDefault(AppConfig::default()));
    }

    let lock_path = lock_path_for(path)?;
    let _lock = if lock_path.parent().is_some_and(Path::exists) {
        let f = open_private_rw(&lock_path)?;
        f.lock_shared()?;
        Some(f)
    } else {
        None
    };

    match fs::read_to_string(path) {
        Ok(raw) => match parse_config_str(&raw) {
            Ok(cfg) => Ok(LoadStatus::Loaded(cfg)),
            Err(reason) => Ok(LoadStatus::CorruptedOrNewer {
                config: AppConfig::default(),
                reason,
            }),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(LoadStatus::MissingDefault(AppConfig::default()))
        }
        Err(e) => Ok(LoadStatus::CorruptedOrNewer {
            config: AppConfig::default(),
            reason: format!("Không đọc được file config.toml: {e}"),
        }),
    }
}

/// Đọc cấu hình từ đường dẫn mặc định.
pub fn load_default() -> Result<LoadStatus, ConfigError> {
    let path = default_config_path()?;
    load_at(&path)
}

/// Khoá file -> đọc lại -> sửa qua `mutate` -> ghi ra file tạm cùng thư mục -> `fsync` -> `rename`.
/// Nếu file hiện tại trên đĩa bị hỏng hoặc có version mới hơn, trả về lỗi và KHÔNG ghi đè.
pub fn update_at<F>(path: &Path, mutate: F) -> Result<AppConfig, ConfigError>
where
    F: FnOnce(&mut AppConfig) -> Result<(), ConfigError>,
{
    let parent = path.parent().ok_or(ConfigError::InvalidPath)?;
    ensure_private_dir(parent)?;

    let lock_path = lock_path_for(path)?;
    let lock_file = open_private_rw(&lock_path)?;
    lock_file.lock()?;

    let mut cfg = if path.exists() {
        let raw = fs::read_to_string(path)?;
        parse_config_str(&raw).map_err(ConfigError::CorruptedOrNewer)?
    } else {
        AppConfig::default()
    };

    mutate(&mut cfg)?;
    cfg.version = CONFIG_VERSION;

    let body = toml::to_string_pretty(&cfg).map_err(|e| ConfigError::Serialize(e.to_string()))?;
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".config.toml.tmp.{}.{seq}", std::process::id()));

    {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut tmp_file = opts.open(&tmp_path)?;
        tmp_file.write_all(body.as_bytes())?;
        tmp_file.sync_all()?;
    }

    fs::rename(&tmp_path, path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }

    drop(lock_file);
    Ok(cfg)
}

/// Cập nhật cấu hình tại đường dẫn mặc định.
pub fn update_default<F>(mutate: F) -> Result<AppConfig, ConfigError>
where
    F: FnOnce(&mut AppConfig) -> Result<(), ConfigError>,
{
    let path = default_config_path()?;
    update_at(&path, mutate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn autostart_defaults_to_false() {
        let cfg = AppConfig::default();
        assert!(!cfg.autostart);
        assert_eq!(cfg.version, CONFIG_VERSION);
    }

    #[test]
    fn roundtrip_preserves_fields_and_snippet_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vn.xone.type").join("config.toml");

        let saved = update_at(&path, |cfg| {
            cfg.method = InputMethodConfig::Vni;
            cfg.tone_style = ToneStyleConfig::Traditional;
            cfg.quick_consonant_start = true;
            cfg.autostart = true;
            cfg.snippets = vec![
                SnippetConfig {
                    id: "s1".into(),
                    trigger: "xone".into(),
                    expansion: "XONE Media".into(),
                    enabled: true,
                },
                SnippetConfig {
                    id: "s2".into(),
                    trigger: "addr".into(),
                    expansion: "TP.HCM".into(),
                    enabled: false,
                },
            ];
            Ok(())
        })
        .unwrap();

        let loaded = load_at(&path).unwrap();
        assert_eq!(loaded.config(), &saved);
        assert_eq!(loaded.config().snippets[0].id, "s1");
        assert_eq!(loaded.config().snippets[1].id, "s2");
        assert!(!loaded.config().snippets[1].enabled);
    }

    #[cfg(unix)]
    #[test]
    fn permissions_are_private_on_unix() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let cfg_dir = dir.path().join("vn.xone.type");
        let path = cfg_dir.join("config.toml");

        update_at(&path, |_| Ok(())).unwrap();

        let dir_mode = fs::metadata(&cfg_dir).unwrap().permissions().mode() & 0o777;
        let file_mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(dir_mode, 0o700);
        assert_eq!(file_mode, 0o600);
    }

    #[test]
    fn corrupted_and_newer_version_fallback_without_overwriting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");

        let broken = "version = 1\nmethod = [invalid toml\n";
        fs::write(&path, broken).unwrap();
        let status = load_at(&path).unwrap();
        assert!(status.warning().is_some());
        assert_eq!(status.config(), &AppConfig::default());
        assert!(update_at(&path, |c| {
            c.enabled = false;
            Ok(())
        })
        .is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), broken);

        let newer = "version = 99\nenabled = false\n";
        fs::write(&path, newer).unwrap();
        let status_newer = load_at(&path).unwrap();
        assert!(status_newer.warning().is_some());
        assert!(status_newer.config().enabled);
        assert!(update_at(&path, |c| {
            c.enabled = false;
            Ok(())
        })
        .is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), newer);
    }

    #[test]
    fn warning_reports_line_without_leaking_file_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let syntax = "version = 1\n[[snippets]]\nexpansion = \"noi-dung-rieng\" x\n";
        let wrong_type = "version = 1\nmethod = \"telex\"\nenabled = \"noi-dung-rieng\"\n";
        for raw in [syntax, wrong_type] {
            fs::write(&path, raw).unwrap();
            let status = load_at(&path).unwrap();
            let warning = status.warning().unwrap();
            assert!(warning.contains("dòng 3"), "{warning}");
            assert!(!warning.contains("noi-dung-rieng"), "{warning}");
        }
    }

    #[test]
    fn concurrent_updates_preserve_both_mutations() {
        let dir = tempfile::tempdir().unwrap();
        let path = Arc::new(dir.path().join("config.toml"));
        update_at(&path, |_| Ok(())).unwrap();

        let p1 = Arc::clone(&path);
        let t1 = thread::spawn(move || {
            for i in 0..15 {
                update_at(&p1, |cfg| {
                    cfg.snippets.push(SnippetConfig {
                        id: format!("a-{i}"),
                        trigger: format!("ta{i}"),
                        expansion: format!("ea{i}"),
                        enabled: true,
                    });
                    Ok(())
                })
                .unwrap();
            }
        });

        let p2 = Arc::clone(&path);
        let t2 = thread::spawn(move || {
            for i in 0..15 {
                update_at(&p2, |cfg| {
                    cfg.snippets.push(SnippetConfig {
                        id: format!("b-{i}"),
                        trigger: format!("tb{i}"),
                        expansion: format!("eb{i}"),
                        enabled: true,
                    });
                    Ok(())
                })
                .unwrap();
            }
        });

        t1.join().unwrap();
        t2.join().unwrap();

        let loaded = load_at(&path).unwrap();
        assert_eq!(loaded.config().snippets.len(), 30);
    }

    #[test]
    fn legacy_v1_config_loads_with_new_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let legacy = "\
version = 1
enabled = false
method = \"vni\"
tone_style = \"traditional\"
quick_consonant_start = false
quick_consonant_end = false
auto_restore_english = true
enable_macros = true
autostart = false
snippets = []
";
        fs::write(&path, legacy).unwrap();
        let status = load_at(&path).unwrap();
        let cfg = status.config();
        assert!(!cfg.enabled);
        assert_eq!(cfg.method, InputMethodConfig::Vni);
        assert_eq!(cfg.toggle_shortcut, ToggleShortcut::CtrlShift);
        assert!(cfg.esc_restore);
        assert!(cfg.enable_emoji_shortcodes);
        assert_eq!(cfg.picker_shortcut, PickerShortcut::CtrlAltE);
        assert_eq!(cfg.emoji_skin_tone, 0);
        assert!(cfg.sticker_animated);
        assert!(!cfg.remember_app_state);
        assert!(cfg.word_exceptions.is_empty());
        assert!(cfg.app_states.is_empty());
        assert!(cfg.recent_symbols.is_empty());
    }

    #[test]
    fn recent_symbols_caps_at_32_and_increments_count() {
        let mut cfg = AppConfig::default();
        for i in 0..40 {
            cfg.record_recent_symbol(&format!("sym_{i}"));
        }
        assert_eq!(cfg.recent_symbols.len(), MAX_RECENT_SYMBOLS);
        assert_eq!(cfg.recent_symbols[0].symbol_id, "sym_39");

        cfg.record_recent_symbol("sym_20");
        assert_eq!(cfg.recent_symbols.len(), MAX_RECENT_SYMBOLS);
        assert_eq!(cfg.recent_symbols[0].symbol_id, "sym_20");
        assert_eq!(cfg.recent_symbols[0].count, 2);
    }

    #[test]
    fn roundtrip_preserves_shortcuts_exceptions_and_app_states() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        update_at(&path, |cfg| {
            cfg.toggle_shortcut = ToggleShortcut::DoubleShift;
            cfg.esc_restore = false;
            cfg.remember_app_state = true;
            cfg.sticker_animated = false;
            cfg.word_exceptions.push(WordExceptionConfig {
                id: "ex1".into(),
                word: "xone".into(),
                winner: WordWinnerConfig::English,
                enabled: true,
            });
            cfg.app_states.push(AppStateConfig {
                app_id: "com.apple.Notes".into(),
                enabled: false,
            });
            Ok(())
        })
        .unwrap();

        let loaded = load_at(&path).unwrap();
        let cfg = loaded.config();
        assert_eq!(cfg.toggle_shortcut, ToggleShortcut::DoubleShift);
        assert!(!cfg.esc_restore);
        assert!(cfg.remember_app_state);
        assert!(!cfg.sticker_animated);
        assert_eq!(cfg.word_exceptions.len(), 1);
        assert_eq!(cfg.word_exceptions[0].word, "xone");
        assert_eq!(cfg.app_states.len(), 1);
        assert_eq!(cfg.app_states[0].app_id, "com.apple.Notes");
        assert!(!cfg.app_states[0].enabled);
    }
}
