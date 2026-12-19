//! Backend Tauri v2 cho cửa sổ Cài đặt XONE Type.
//! Đọc/ghi trực tiếp `config.toml` qua `xone-config` và đồng bộ qua `xone-ipc`.

#[cfg(all(not(debug_assertions), not(feature = "custom-protocol")))]
compile_error!("Bản release phải build với --features custom-protocol, nếu không cửa sổ sẽ trống.");

use std::io::BufReader;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use xone_config::{
    AppConfig, AppStateConfig, InputMethodConfig, LoadStatus, PickerShortcut, SnippetConfig,
    ToggleShortcut, ToneStyleConfig, WordExceptionConfig, WordWinnerConfig,
};
use xone_ipc::{IpcMessage, IpcRequest, IPC_VERSION};

static ITEM_SEQ: AtomicU64 = AtomicU64::new(1);
const THIRD_PARTY_NOTICES: &str = include_str!("../../../../THIRD_PARTY_NOTICES.md");

struct PickerRuntimeState {
    has_target: AtomicBool,
    warm: AtomicBool,
}

impl Default for PickerRuntimeState {
    fn default() -> Self {
        Self {
            has_target: AtomicBool::new(true),
            warm: AtomicBool::new(false),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineConfigDto {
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
    pub sticker_animated: bool,
}

impl From<&AppConfig> for EngineConfigDto {
    fn from(cfg: &AppConfig) -> Self {
        Self {
            enabled: cfg.enabled,
            method: cfg.method,
            tone_style: cfg.tone_style,
            quick_consonant_start: cfg.quick_consonant_start,
            quick_consonant_end: cfg.quick_consonant_end,
            auto_restore_english: cfg.auto_restore_english,
            enable_macros: cfg.enable_macros,
            enable_emoji_shortcodes: cfg.enable_emoji_shortcodes,
            autostart: cfg.autostart,
            toggle_shortcut: cfg.toggle_shortcut,
            picker_shortcut: cfg.picker_shortcut,
            esc_restore: cfg.esc_restore,
            remember_app_state: cfg.remember_app_state,
            emoji_skin_tone: cfg.emoji_skin_tone.min(5),
            sticker_animated: cfg.sticker_animated,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ConfigPatchDto {
    pub enabled: Option<bool>,
    pub method: Option<InputMethodConfig>,
    pub tone_style: Option<ToneStyleConfig>,
    pub quick_consonant_start: Option<bool>,
    pub quick_consonant_end: Option<bool>,
    pub auto_restore_english: Option<bool>,
    pub enable_macros: Option<bool>,
    pub enable_emoji_shortcodes: Option<bool>,
    pub autostart: Option<bool>,
    pub toggle_shortcut: Option<ToggleShortcut>,
    pub picker_shortcut: Option<PickerShortcut>,
    pub esc_restore: Option<bool>,
    pub remember_app_state: Option<bool>,
    pub emoji_skin_tone: Option<u8>,
    pub sticker_animated: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnippetDto {
    pub id: String,
    pub trigger: String,
    pub expansion: String,
    pub enabled: bool,
}

impl From<&SnippetConfig> for SnippetDto {
    fn from(s: &SnippetConfig) -> Self {
        Self {
            id: s.id.clone(),
            trigger: s.trigger.clone(),
            expansion: s.expansion.clone(),
            enabled: s.enabled,
        }
    }
}

impl From<SnippetDto> for SnippetConfig {
    fn from(s: SnippetDto) -> Self {
        Self {
            id: s.id,
            trigger: s.trigger,
            expansion: s.expansion,
            enabled: s.enabled,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WordExceptionDto {
    pub id: String,
    pub word: String,
    pub winner: WordWinnerConfig,
    pub enabled: bool,
}

impl From<&WordExceptionConfig> for WordExceptionDto {
    fn from(w: &WordExceptionConfig) -> Self {
        Self {
            id: w.id.clone(),
            word: w.word.clone(),
            winner: w.winner,
            enabled: w.enabled,
        }
    }
}

impl From<WordExceptionDto> for WordExceptionConfig {
    fn from(w: WordExceptionDto) -> Self {
        Self {
            id: w.id,
            word: w.word,
            winner: w.winner,
            enabled: w.enabled,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppStateDto {
    pub app_id: String,
    pub app_name: String,
    pub icon_data_url: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuntimeStatusDto {
    pub agent_running: bool,
    pub enabled: bool,
    pub accessibility_trusted: bool,
    pub secure_input: bool,
    pub external_ime: bool,
    pub disabled_by_timeout: bool,
    pub config_warning: Option<String>,
    pub config_path: String,
    pub autostart_pending_approval: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortcodeDto {
    pub code: String,
    pub symbol_id: String,
    pub glyph: String,
    pub name_vi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SymbolGroupDto {
    pub id: String,
    pub name_vi: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SymbolItemDto {
    pub id: String,
    pub group_id: String,
    pub glyph: String,
    pub supports_skin_tone: bool,
    pub name_vi: String,
    pub name_en: String,
    pub shortcode: Option<String>,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecentSymbolDto {
    pub symbol_id: String,
    pub count: u32,
    pub glyph: String,
    pub name_vi: String,
    pub supports_skin_tone: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PickerStateDto {
    pub os: String,
    pub groups: Vec<SymbolGroupDto>,
    pub recent: Vec<RecentSymbolDto>,
    pub skin_tone: u8,
    pub sticker_animated: bool,
    pub picker_shortcut: PickerShortcut,
    pub has_target: bool,
    pub status: RuntimeStatusDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshotDto {
    pub os: String,
    pub os_label: String,
    pub version: String,
    pub config: EngineConfigDto,
    pub snippets: Vec<SnippetDto>,
    pub shortcodes: Vec<ShortcodeDto>,
    pub exceptions: Vec<WordExceptionDto>,
    pub apps: Vec<AppStateDto>,
    pub status: RuntimeStatusDto,
    pub agent_warning: Option<String>,
    pub third_party_notices: String,
}

fn current_os_info() -> (&'static str, &'static str) {
    #[cfg(target_os = "macos")]
    {
        ("macos", "macOS")
    }
    #[cfg(target_os = "windows")]
    {
        ("windows", "Windows")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        ("ubuntu", "Ubuntu")
    }
}

fn next_item_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = ITEM_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{nanos}-{seq}")
}

fn build_snapshot_with_paths(
    cfg_path: &Path,
    sock_path: &Path,
) -> Result<SettingsSnapshotDto, String> {
    let status = xone_config::load_at(cfg_path).map_err(|e| e.to_string())?;
    let cfg_warning = match &status {
        LoadStatus::CorruptedOrNewer { reason, .. } => Some(reason.clone()),
        _ => None,
    };

    #[cfg(unix)]
    let (agent_running, ipc_status, ipc_warning) = match xone_ipc::unix::get_status(sock_path) {
        Ok(st) => {
            let warn = st.config_warning.clone();
            (true, Some(st), warn)
        }
        Err(_) => (
            false,
            None,
            Some(
                "XONE Type (tiến trình nền) chưa chạy. Hãy mở XONE Type trên thanh menu trước khi thay đổi cài đặt."
                    .to_string(),
            ),
        ),
    };
    #[cfg(not(unix))]
    let (agent_running, ipc_status, ipc_warning): (
        bool,
        Option<xone_ipc::AgentStatus>,
        Option<String>,
    ) = {
        let _ = sock_path;
        (false, None, None)
    };

    let agent_warning = match (cfg_warning.clone(), ipc_warning) {
        (Some(c), Some(i)) if c != i => Some(format!("{c} {i}")),
        (Some(c), _) => Some(c),
        (None, Some(i)) => Some(i),
        (None, None) => None,
    };

    let cfg = status.config();
    let (os, os_label) = current_os_info();
    let apps = cfg
        .app_states
        .iter()
        .map(|entry| {
            let (app_name, icon_data_url) = xone_os_macos::resolve_app_info(&entry.app_id);
            AppStateDto {
                app_id: entry.app_id.clone(),
                app_name,
                icon_data_url,
                enabled: entry.enabled,
            }
        })
        .collect();

    let runtime_status = match ipc_status {
        Some(st) => RuntimeStatusDto {
            agent_running: true,
            enabled: st.enabled,
            accessibility_trusted: st.accessibility_trusted,
            secure_input: st.secure_input,
            external_ime: st.external_ime,
            disabled_by_timeout: st.disabled_by_timeout,
            config_warning: st.config_warning.or(cfg_warning),
            config_path: cfg_path.display().to_string(),
            autostart_pending_approval: st.autostart_pending_approval,
        },
        None => RuntimeStatusDto {
            agent_running,
            enabled: cfg.enabled,
            accessibility_trusted: false,
            secure_input: false,
            external_ime: false,
            disabled_by_timeout: false,
            config_warning: cfg_warning,
            config_path: cfg_path.display().to_string(),
            autostart_pending_approval: false,
        },
    };

    let shortcodes = xone_symbols::all_shortcodes()
        .iter()
        .map(|sc| {
            let name_vi = xone_symbols::find_by_id(sc.symbol_id)
                .map(|s| s.name_vi)
                .unwrap_or(sc.code);
            ShortcodeDto {
                code: sc.code.to_string(),
                symbol_id: sc.symbol_id.to_string(),
                glyph: sc.glyph.to_string(),
                name_vi: name_vi.to_string(),
            }
        })
        .collect();

    Ok(SettingsSnapshotDto {
        os: os.to_string(),
        os_label: os_label.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        config: EngineConfigDto::from(cfg),
        snippets: cfg.snippets.iter().map(SnippetDto::from).collect(),
        shortcodes,
        exceptions: cfg
            .word_exceptions
            .iter()
            .map(WordExceptionDto::from)
            .collect(),
        apps,
        status: runtime_status,
        agent_warning,
        third_party_notices: THIRD_PARTY_NOTICES.to_string(),
    })
}

fn ensure_agent_online_and_reload<F, R>(
    cfg_path: &Path,
    sock_path: &Path,
    mutate: F,
) -> Result<R, String>
where
    F: FnOnce(&mut AppConfig) -> Result<R, String>,
{
    #[cfg(unix)]
    if xone_ipc::unix::send_hello(sock_path).is_err() {
        return Err(
            "XONE Type (tiến trình nền) chưa chạy — chưa thể lưu thay đổi. Hãy mở XONE Type trên thanh menu rồi thử lại."
                .to_string(),
        );
    }
    #[cfg(not(unix))]
    let _ = sock_path;

    let mut out: Option<R> = None;
    xone_config::update_at(cfg_path, |cfg| match mutate(cfg) {
        Ok(v) => {
            out = Some(v);
            Ok(())
        }
        Err(msg) => Err(xone_config::ConfigError::Validation(msg)),
    })
    .map_err(|e| e.to_string())?;

    #[cfg(unix)]
    xone_ipc::unix::reload_config(sock_path).map_err(|e| e.to_string())?;

    out.ok_or_else(|| "Lỗi nội bộ khi cập nhật cấu hình".to_string())
}

fn default_paths() -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let cfg = xone_config::default_config_path().map_err(|e| e.to_string())?;
    let sock = xone_ipc::default_socket_path().map_err(|e| e.to_string())?;
    Ok((cfg, sock))
}

fn apply_config_patch(cfg: &mut AppConfig, patch: ConfigPatchDto) -> EngineConfigDto {
    if let Some(v) = patch.enabled {
        cfg.enabled = v;
    }
    if let Some(v) = patch.method {
        cfg.method = v;
    }
    if let Some(v) = patch.tone_style {
        cfg.tone_style = v;
    }
    if let Some(v) = patch.quick_consonant_start {
        cfg.quick_consonant_start = v;
    }
    if let Some(v) = patch.quick_consonant_end {
        cfg.quick_consonant_end = v;
    }
    if let Some(v) = patch.auto_restore_english {
        cfg.auto_restore_english = v;
    }
    if let Some(v) = patch.enable_macros {
        cfg.enable_macros = v;
    }
    if let Some(v) = patch.enable_emoji_shortcodes {
        cfg.enable_emoji_shortcodes = v;
    }
    if let Some(v) = patch.autostart {
        cfg.autostart = v;
    }
    if let Some(v) = patch.toggle_shortcut {
        cfg.toggle_shortcut = v;
    }
    if let Some(v) = patch.picker_shortcut {
        cfg.picker_shortcut = v;
    }
    if let Some(v) = patch.esc_restore {
        cfg.esc_restore = v;
    }
    if let Some(v) = patch.remember_app_state {
        cfg.remember_app_state = v;
    }
    if let Some(v) = patch.emoji_skin_tone {
        cfg.emoji_skin_tone = v.min(5);
    }
    if let Some(v) = patch.sticker_animated {
        cfg.sticker_animated = v;
    }
    EngineConfigDto::from(&*cfg)
}

fn add_snippet_to_cfg(
    cfg: &mut AppConfig,
    trigger: String,
    expansion: String,
) -> Result<SnippetDto, String> {
    let clean_trigger = trigger.trim().to_string();
    let clean_expansion = expansion.trim().to_string();
    if clean_trigger.is_empty() || clean_expansion.is_empty() {
        return Err("Vui lòng nhập đầy đủ từ tắt và nội dung thay thế.".to_string());
    }
    let duplicate = cfg
        .snippets
        .iter()
        .any(|s| s.trigger.eq_ignore_ascii_case(&clean_trigger));
    if duplicate {
        return Err(format!("Từ tắt \"{clean_trigger}\" đã tồn tại."));
    }
    let item = SnippetConfig {
        id: next_item_id("s"),
        trigger: clean_trigger,
        expansion: clean_expansion,
        enabled: true,
    };
    let dto = SnippetDto::from(&item);
    cfg.snippets.insert(0, item);
    Ok(dto)
}

fn update_snippet_in_cfg(
    cfg: &mut AppConfig,
    id: String,
    trigger: String,
    expansion: String,
) -> Result<SnippetDto, String> {
    let clean_trigger = trigger.trim().to_string();
    let clean_expansion = expansion.trim().to_string();
    if clean_trigger.is_empty() || clean_expansion.is_empty() {
        return Err("Vui lòng nhập đầy đủ từ tắt và nội dung thay thế.".to_string());
    }
    let duplicate = cfg
        .snippets
        .iter()
        .any(|s| s.id != id && s.trigger.eq_ignore_ascii_case(&clean_trigger));
    if duplicate {
        return Err(format!("Từ tắt \"{clean_trigger}\" đã tồn tại."));
    }
    let target = cfg
        .snippets
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or_else(|| "Không tìm thấy từ gõ tắt cần sửa.".to_string())?;
    target.trigger = clean_trigger;
    target.expansion = clean_expansion;
    Ok(SnippetDto::from(&*target))
}

fn toggle_snippet_in_cfg(
    cfg: &mut AppConfig,
    id: String,
    enabled: bool,
) -> Result<SnippetDto, String> {
    let target = cfg
        .snippets
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or_else(|| "Không tìm thấy từ gõ tắt.".to_string())?;
    target.enabled = enabled;
    Ok(SnippetDto::from(&*target))
}

fn remove_snippet_from_cfg(cfg: &mut AppConfig, id: &str) -> Result<(), String> {
    let before = cfg.snippets.len();
    cfg.snippets.retain(|s| s.id != id);
    if cfg.snippets.len() == before {
        return Err("Không tìm thấy từ gõ tắt để xoá.".to_string());
    }
    Ok(())
}

fn restore_snippet_in_cfg(
    cfg: &mut AppConfig,
    item: SnippetDto,
    index: Option<usize>,
) -> Result<SnippetDto, String> {
    let duplicate = cfg
        .snippets
        .iter()
        .any(|s| s.id == item.id || s.trigger.eq_ignore_ascii_case(&item.trigger));
    if duplicate {
        return Err(format!("Từ tắt \"{}\" đã tồn tại.", item.trigger));
    }
    let insert_at = index.map_or(0, |i| i.min(cfg.snippets.len()));
    cfg.snippets.insert(insert_at, item.clone().into());
    Ok(item)
}

fn validate_exception_word(word: &str) -> Result<String, String> {
    let clean = word.trim().to_string();
    if clean.is_empty() {
        return Err("Vui lòng nhập từ ngoại lệ.".to_string());
    }
    if clean.chars().any(char::is_whitespace) {
        return Err("Từ ngoại lệ chỉ gồm một từ, không chứa khoảng trắng.".to_string());
    }
    // Từ ngoại lệ so với phím thô, nên chữ có dấu không bao giờ khớp.
    if !clean.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(
            "Hãy nhập đúng các phím bạn bấm, không dấu. Ví dụ: rust, không phải rút.".to_string(),
        );
    }
    Ok(clean)
}

fn add_exception_to_cfg(
    cfg: &mut AppConfig,
    word: String,
    winner: WordWinnerConfig,
) -> Result<WordExceptionDto, String> {
    let clean = validate_exception_word(&word)?;
    let duplicate = cfg
        .word_exceptions
        .iter()
        .any(|w| w.word.eq_ignore_ascii_case(&clean));
    if duplicate {
        return Err(format!("Từ \"{clean}\" đã có trong danh sách ngoại lệ."));
    }
    let item = WordExceptionConfig {
        id: next_item_id("ex"),
        word: clean,
        winner,
        enabled: true,
    };
    let dto = WordExceptionDto::from(&item);
    cfg.word_exceptions.insert(0, item);
    Ok(dto)
}

fn update_exception_in_cfg(
    cfg: &mut AppConfig,
    id: String,
    word: String,
    winner: WordWinnerConfig,
) -> Result<WordExceptionDto, String> {
    let clean = validate_exception_word(&word)?;
    let duplicate = cfg
        .word_exceptions
        .iter()
        .any(|w| w.id != id && w.word.eq_ignore_ascii_case(&clean));
    if duplicate {
        return Err(format!("Từ \"{clean}\" đã có trong danh sách ngoại lệ."));
    }
    let target = cfg
        .word_exceptions
        .iter_mut()
        .find(|w| w.id == id)
        .ok_or_else(|| "Không tìm thấy từ ngoại lệ cần sửa.".to_string())?;
    target.word = clean;
    target.winner = winner;
    Ok(WordExceptionDto::from(&*target))
}

fn toggle_exception_in_cfg(
    cfg: &mut AppConfig,
    id: String,
    enabled: bool,
) -> Result<WordExceptionDto, String> {
    let target = cfg
        .word_exceptions
        .iter_mut()
        .find(|w| w.id == id)
        .ok_or_else(|| "Không tìm thấy từ ngoại lệ.".to_string())?;
    target.enabled = enabled;
    Ok(WordExceptionDto::from(&*target))
}

fn remove_exception_from_cfg(cfg: &mut AppConfig, id: &str) -> Result<(), String> {
    let before = cfg.word_exceptions.len();
    cfg.word_exceptions.retain(|w| w.id != id);
    if cfg.word_exceptions.len() == before {
        return Err("Không tìm thấy từ ngoại lệ để xoá.".to_string());
    }
    Ok(())
}

fn restore_exception_in_cfg(
    cfg: &mut AppConfig,
    item: WordExceptionDto,
    index: Option<usize>,
) -> Result<WordExceptionDto, String> {
    let duplicate = cfg
        .word_exceptions
        .iter()
        .any(|w| w.id == item.id || w.word.eq_ignore_ascii_case(&item.word));
    if duplicate {
        return Err(format!(
            "Từ \"{}\" đã có trong danh sách ngoại lệ.",
            item.word
        ));
    }
    let insert_at = index.map_or(0, |i| i.min(cfg.word_exceptions.len()));
    cfg.word_exceptions.insert(insert_at, item.clone().into());
    Ok(item)
}

fn set_app_state_in_cfg(
    cfg: &mut AppConfig,
    app_id: String,
    enabled: bool,
) -> Result<AppStateDto, String> {
    let clean = app_id.trim().to_string();
    if clean.is_empty() {
        return Err("Mã ứng dụng không hợp lệ.".to_string());
    }
    if let Some(existing) = cfg.app_states.iter_mut().find(|a| a.app_id == clean) {
        existing.enabled = enabled;
    } else {
        cfg.app_states.insert(
            0,
            AppStateConfig {
                app_id: clean.clone(),
                enabled,
            },
        );
    }
    let (app_name, icon_data_url) = xone_os_macos::resolve_app_info(&clean);
    Ok(AppStateDto {
        app_id: clean,
        app_name,
        icon_data_url,
        enabled,
    })
}

fn remove_app_state_from_cfg(cfg: &mut AppConfig, app_id: &str) -> Result<(), String> {
    let before = cfg.app_states.len();
    cfg.app_states.retain(|a| a.app_id != app_id);
    if cfg.app_states.len() == before {
        return Err("Không tìm thấy ứng dụng cần xoá.".to_string());
    }
    Ok(())
}

fn restore_app_state_in_cfg(
    cfg: &mut AppConfig,
    item: AppStateDto,
    index: Option<usize>,
) -> Result<AppStateDto, String> {
    if cfg.app_states.iter().any(|a| a.app_id == item.app_id) {
        return Err("Ứng dụng này đã có trong danh sách.".to_string());
    }
    let insert_at = index.map_or(0, |i| i.min(cfg.app_states.len()));
    cfg.app_states.insert(
        insert_at,
        AppStateConfig {
            app_id: item.app_id.clone(),
            enabled: item.enabled,
        },
    );
    Ok(item)
}

fn emit_snapshot(app: &AppHandle, cfg_path: &Path, sock_path: &Path) {
    if let Ok(snap) = build_snapshot_with_paths(cfg_path, sock_path) {
        let _ = app.emit("settings-updated", snap);
    }
}

#[tauri::command]
fn get_snapshot() -> Result<SettingsSnapshotDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    build_snapshot_with_paths(&cfg_path, &sock_path)
}

#[tauri::command]
fn update_config(app: AppHandle, patch: ConfigPatchDto) -> Result<EngineConfigDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        Ok(apply_config_patch(cfg, patch))
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn add_snippet(app: AppHandle, trigger: String, expansion: String) -> Result<SnippetDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        add_snippet_to_cfg(cfg, trigger, expansion)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn update_snippet(
    app: AppHandle,
    id: String,
    trigger: String,
    expansion: String,
) -> Result<SnippetDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        update_snippet_in_cfg(cfg, id, trigger, expansion)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn toggle_snippet(app: AppHandle, id: String, enabled: bool) -> Result<SnippetDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        toggle_snippet_in_cfg(cfg, id, enabled)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn remove_snippet(app: AppHandle, id: String) -> Result<(), String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        remove_snippet_from_cfg(cfg, &id)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn restore_snippet(
    app: AppHandle,
    item: SnippetDto,
    index: Option<usize>,
) -> Result<SnippetDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        restore_snippet_in_cfg(cfg, item, index)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn add_exception(
    app: AppHandle,
    word: String,
    winner: Option<WordWinnerConfig>,
) -> Result<WordExceptionDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        add_exception_to_cfg(cfg, word, winner.unwrap_or_default())
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn update_exception(
    app: AppHandle,
    id: String,
    word: String,
    winner: WordWinnerConfig,
) -> Result<WordExceptionDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        update_exception_in_cfg(cfg, id, word, winner)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn toggle_exception(app: AppHandle, id: String, enabled: bool) -> Result<WordExceptionDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        toggle_exception_in_cfg(cfg, id, enabled)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn remove_exception(app: AppHandle, id: String) -> Result<(), String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        remove_exception_from_cfg(cfg, &id)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn restore_exception(
    app: AppHandle,
    item: WordExceptionDto,
    index: Option<usize>,
) -> Result<WordExceptionDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        restore_exception_in_cfg(cfg, item, index)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn set_app_state(app: AppHandle, app_id: String, enabled: bool) -> Result<AppStateDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        set_app_state_in_cfg(cfg, app_id, enabled)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn remove_app_state(app: AppHandle, app_id: String) -> Result<(), String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        remove_app_state_from_cfg(cfg, &app_id)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn restore_app_state(
    app: AppHandle,
    item: AppStateDto,
    index: Option<usize>,
) -> Result<AppStateDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        restore_app_state_in_cfg(cfg, item, index)
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn clear_app_states(app: AppHandle) -> Result<(), String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        cfg.app_states.clear();
        Ok(())
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    res
}

#[tauri::command]
fn set_agent_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    let (cfg_path, sock_path) = default_paths()?;
    #[cfg(unix)]
    xone_ipc::unix::set_enabled(&sock_path, enabled).map_err(|e| e.to_string())?;
    #[cfg(not(unix))]
    let _ = enabled;
    emit_snapshot(&app, &cfg_path, &sock_path);
    Ok(())
}

#[tauri::command]
fn set_raw_entry(active: bool) -> Result<(), String> {
    let (_, sock_path) = default_paths()?;
    #[cfg(unix)]
    xone_ipc::unix::set_raw_entry(&sock_path, active).map_err(|e| e.to_string())?;
    #[cfg(not(unix))]
    let _ = (sock_path, active);
    Ok(())
}

#[tauri::command]
fn set_trypad_active(active: bool) -> Result<(), String> {
    let (_, sock_path) = default_paths()?;
    #[cfg(unix)]
    xone_ipc::unix::set_trypad_active(&sock_path, active).map_err(|e| e.to_string())?;
    #[cfg(not(unix))]
    let _ = (sock_path, active);
    Ok(())
}

#[tauri::command]
fn open_picker(app: AppHandle, from_trypad: bool) -> Result<(), String> {
    let (_, sock_path) = default_paths()?;
    #[cfg(unix)]
    xone_ipc::unix::open_picker(&sock_path, from_trypad).map_err(|e| e.to_string())?;
    #[cfg(not(unix))]
    let _ = sock_path;
    show_picker_window(&app, true);
    Ok(())
}

fn build_picker_state_with_paths(
    cfg_path: &Path,
    sock_path: &Path,
    has_target: bool,
) -> Result<PickerStateDto, String> {
    let snap = build_snapshot_with_paths(cfg_path, sock_path)?;
    let loaded = xone_config::load_at(cfg_path).map_err(|e| e.to_string())?;
    let cfg = loaded.config();
    let skin_tone = cfg.emoji_skin_tone.min(5);

    let groups = xone_symbols::visible_groups()
        .map(|g| SymbolGroupDto {
            id: g.id.to_string(),
            name_vi: g.name_vi.to_string(),
            kind: match g.kind {
                xone_symbols::GroupKind::Recent => "recent",
                xone_symbols::GroupKind::Unicode => "unicode",
                xone_symbols::GroupKind::CustomSymbols => "custom_symbols",
                xone_symbols::GroupKind::ImagePack => "image_pack",
            }
            .to_string(),
        })
        .collect();

    let recent = cfg
        .recent_symbols
        .iter()
        .filter_map(|item| {
            let sym = xone_symbols::find_by_id(&item.symbol_id)?;
            let glyph = sym.resolve_text(skin_tone)?.to_string();
            Some(RecentSymbolDto {
                symbol_id: item.symbol_id.clone(),
                count: item.count,
                glyph,
                name_vi: sym.name_vi.to_string(),
                supports_skin_tone: sym.supports_skin_tone(),
            })
        })
        .collect();

    Ok(PickerStateDto {
        os: snap.os,
        groups,
        recent,
        skin_tone,
        sticker_animated: cfg.sticker_animated,
        picker_shortcut: cfg.picker_shortcut,
        has_target,
        status: snap.status,
    })
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = if chunk.len() > 1 {
            chunk[1] as usize
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            chunk[2] as usize
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(triple >> 18) & 0x3f] as char);
        out.push(TABLE[(triple >> 12) & 0x3f] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(triple >> 6) & 0x3f] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[triple & 0x3f] as char
        } else {
            '='
        });
    }
    out
}

fn resolve_stickers_dir() -> Result<std::path::PathBuf, String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(macos_dir) = exe.parent() {
            // Helper nằm trong `XONE Type.app/Contents/Helpers/XONE Type Settings.app/Contents/MacOS/`
            let main_bundle_stickers = macos_dir.join("../../../Resources/stickers");
            if main_bundle_stickers.is_dir() {
                return Ok(main_bundle_stickers);
            }
            let local_stickers = macos_dir.join("../Resources/stickers");
            if local_stickers.is_dir() {
                return Ok(local_stickers);
            }
        }
    }
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/stickers/xone");
    if dev.is_dir() {
        return Ok(dev);
    }
    Err("Không tìm thấy thư mục tài nguyên sticker XONE.".to_string())
}

fn read_sticker_data_url(sticker_id: &str, kind: &str) -> Result<String, String> {
    if xone_symbols::validate_sticker_id(sticker_id).is_none() {
        return Err("Mã sticker không nằm trong danh mục hợp lệ.".to_string());
    }
    let (ext, mime) = match kind {
        "webp" => ("webp", "image/webp"),
        "gif" => ("gif", "image/gif"),
        _ => return Err("Định dạng sticker xem trước không hợp lệ.".to_string()),
    };
    let path = resolve_stickers_dir()?.join(format!("{sticker_id}.{ext}"));
    let bytes = std::fs::read(&path)
        .map_err(|e| format!("Không đọc được tài nguyên sticker {sticker_id}: {e}"))?;
    Ok(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

#[tauri::command]
fn get_picker_state(state: State<'_, PickerRuntimeState>) -> Result<PickerStateDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    build_picker_state_with_paths(
        &cfg_path,
        &sock_path,
        state.has_target.load(Ordering::Acquire),
    )
}

#[tauri::command]
fn search_symbols(
    query: String,
    group_id: Option<String>,
    skin_tone: u8,
    limit: usize,
) -> Result<Vec<SymbolItemDto>, String> {
    let clamped_tone = skin_tone.min(5);
    let capped_limit = limit.clamp(1, 2500);
    if group_id.as_deref() == Some("recent") && query.trim().is_empty() {
        let (cfg_path, _) = default_paths()?;
        let loaded = xone_config::load_at(&cfg_path).map_err(|e| e.to_string())?;
        let items = loaded
            .config()
            .recent_symbols
            .iter()
            .filter_map(|rec| {
                let sym = xone_symbols::find_by_id(&rec.symbol_id)?;
                Some(SymbolItemDto {
                    id: sym.id.to_string(),
                    group_id: "recent".to_string(),
                    glyph: sym.resolve_text(clamped_tone)?.to_string(),
                    supports_skin_tone: sym.supports_skin_tone(),
                    name_vi: sym.name_vi.to_string(),
                    name_en: sym.name_en.to_string(),
                    shortcode: sym.shortcode.map(str::to_string),
                    kind: "symbol".to_string(),
                })
            })
            .take(capped_limit)
            .collect();
        return Ok(items);
    }

    if group_id.as_deref() == Some("xone") {
        return Ok(xone_symbols::search_stickers(&query, capped_limit)
            .into_iter()
            .map(|st| SymbolItemDto {
                id: st.id.to_string(),
                group_id: st.group_id.to_string(),
                glyph: String::new(),
                supports_skin_tone: false,
                name_vi: st.name_vi.to_string(),
                name_en: st.pack_name_vi.to_string(),
                shortcode: None,
                kind: "sticker".to_string(),
            })
            .collect());
    }

    let filter_group = match group_id.as_deref() {
        Some("recent") | Some("all") | None => None,
        Some(other) => Some(other),
    };

    let mut out: Vec<SymbolItemDto> = Vec::new();
    if !query.trim().is_empty() && filter_group.is_none() {
        for st in xone_symbols::search_stickers(&query, 28) {
            out.push(SymbolItemDto {
                id: st.id.to_string(),
                group_id: st.group_id.to_string(),
                glyph: String::new(),
                supports_skin_tone: false,
                name_vi: st.name_vi.to_string(),
                name_en: st.pack_name_vi.to_string(),
                shortcode: None,
                kind: "sticker".to_string(),
            });
        }
    }

    let hits = xone_symbols::search(&query, filter_group, capped_limit);
    out.extend(hits.into_iter().map(|sym| {
        SymbolItemDto {
            id: sym.id.to_string(),
            group_id: sym.group_id.to_string(),
            glyph: sym
                .resolve_text(clamped_tone)
                .unwrap_or(sym.glyph)
                .to_string(),
            supports_skin_tone: sym.supports_skin_tone(),
            name_vi: sym.name_vi.to_string(),
            name_en: sym.name_en.to_string(),
            shortcode: sym.shortcode.map(str::to_string),
            kind: "symbol".to_string(),
        }
    }));
    Ok(out)
}

#[tauri::command]
fn get_sticker_asset(sticker_id: String, kind: String) -> Result<String, String> {
    read_sticker_data_url(&sticker_id, &kind)
}

#[tauri::command]
fn insert_sticker(app: AppHandle, sticker_id: String, animated: bool) -> Result<(), String> {
    if xone_symbols::validate_sticker_id(&sticker_id).is_none() {
        return Err("Mã sticker không nằm trong danh mục hợp lệ.".to_string());
    }
    let (cfg_path, sock_path) = default_paths()?;
    hide_picker_window(&app);

    #[cfg(unix)]
    if let Err(err) = xone_ipc::unix::insert_sticker(&sock_path, &sticker_id, animated) {
        show_picker_window(&app, true);
        return Err(err.to_string());
    }
    #[cfg(not(unix))]
    let _ = (&sock_path, animated);

    let _ = xone_config::update_at(&cfg_path, |cfg| {
        cfg.sticker_animated = animated;
        Ok(())
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    Ok(())
}

#[tauri::command]
fn set_sticker_animated(app: AppHandle, animated: bool) -> Result<bool, String> {
    let (cfg_path, sock_path) = default_paths()?;
    xone_config::update_at(&cfg_path, |cfg| {
        cfg.sticker_animated = animated;
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    emit_snapshot(&app, &cfg_path, &sock_path);
    Ok(animated)
}

#[tauri::command]
fn insert_symbol(app: AppHandle, symbol_id: String, skin_tone: u8) -> Result<(), String> {
    let clamped_tone = skin_tone.min(5);
    if xone_symbols::resolve_for_insert(&symbol_id, clamped_tone).is_none() {
        return Err("Mã biểu tượng không nằm trong danh mục hợp lệ.".to_string());
    }
    let (cfg_path, sock_path) = default_paths()?;
    hide_picker_window(&app);

    #[cfg(unix)]
    if let Err(err) = xone_ipc::unix::insert_symbol(&sock_path, &symbol_id, clamped_tone) {
        show_picker_window(&app, true);
        return Err(err.to_string());
    }
    #[cfg(not(unix))]
    let _ = &sock_path;

    let _ = xone_config::update_at(&cfg_path, |cfg| {
        cfg.emoji_skin_tone = clamped_tone;
        cfg.record_recent_symbol(&symbol_id);
        Ok(())
    });
    emit_snapshot(&app, &cfg_path, &sock_path);
    Ok(())
}

#[tauri::command]
fn dismiss_picker(app: AppHandle) -> Result<(), String> {
    hide_picker_window(&app);
    let (_, sock_path) = default_paths()?;
    #[cfg(unix)]
    {
        let _ = xone_ipc::unix::dismiss_picker(&sock_path);
    }
    #[cfg(not(unix))]
    let _ = sock_path;
    Ok(())
}

#[tauri::command]
fn set_skin_tone(app: AppHandle, skin_tone: u8) -> Result<u8, String> {
    let clamped = skin_tone.min(5);
    let (cfg_path, sock_path) = default_paths()?;
    xone_config::update_at(&cfg_path, |cfg| {
        cfg.emoji_skin_tone = clamped;
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    emit_snapshot(&app, &cfg_path, &sock_path);
    Ok(clamped)
}

#[tauri::command]
fn clear_recent_symbols(app: AppHandle) -> Result<(), String> {
    let (cfg_path, sock_path) = default_paths()?;
    xone_config::update_at(&cfg_path, |cfg| {
        cfg.recent_symbols.clear();
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    emit_snapshot(&app, &cfg_path, &sock_path);
    Ok(())
}

fn show_picker_window(app: &AppHandle, has_target: bool) {
    if let Some(state) = app.try_state::<PickerRuntimeState>() {
        state.has_target.store(has_target, Ordering::Release);
        state.warm.store(true, Ordering::Release);
    }
    if let Some(win) = app.get_webview_window("picker") {
        let _ = win.show();
        let _ = win.set_focus();
    }
    let _ = app.emit(
        "picker-opened",
        serde_json::json!({ "hasTarget": has_target }),
    );
}

fn hide_picker_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("picker") {
        let _ = win.hide();
    }
}

#[tauri::command]
fn reload_from_agent(app: AppHandle) -> Result<SettingsSnapshotDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    #[cfg(unix)]
    {
        let _ = xone_ipc::unix::reload_config(&sock_path);
    }
    let snap = build_snapshot_with_paths(&cfg_path, &sock_path)?;
    let _ = app.emit("settings-updated", snap.clone());
    Ok(snap)
}

fn fixed_external_url(key: &str) -> Option<&'static str> {
    match key {
        "website" => Some("https://xone.vn"),
        "github" => Some("https://github.com/xonevn-ai/Xone-Type"),
        _ => None,
    }
}

#[tauri::command]
fn open_external_link(key: String) -> Result<(), String> {
    let url = fixed_external_url(&key).ok_or_else(|| "Liên kết không hợp lệ".to_string())?;
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Không mở được trình duyệt: {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = url;
        Err("Chưa hỗ trợ mở liên kết trên hệ điều hành này".to_string())
    }
}

#[tauri::command]
fn open_system_pane(pane: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        match pane.as_str() {
            "accessibility" => {
                Command::new("open")
                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
                    .spawn()
                    .map_err(|e| format!("Không mở được Cài đặt Accessibility: {e}"))?;
            }
            "keyboard" => {
                Command::new("open")
                    .arg("x-apple.systempreferences:com.apple.Keyboard-Settings.extension")
                    .spawn()
                    .map_err(|e| format!("Không mở được Cài đặt Bàn phím: {e}"))?;
            }
            "login_items" => {
                Command::new("open")
                    .arg("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
                    .spawn()
                    .map_err(|e| format!("Không mở được Đăng nhập: {e}"))?;
            }
            "config_dir" => {
                let (cfg_path, _) = default_paths()?;
                let dir = cfg_path
                    .parent()
                    .ok_or_else(|| "Không xác định được thư mục cấu hình".to_string())?;
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                Command::new("open")
                    .arg(dir)
                    .spawn()
                    .map_err(|e| format!("Không mở được thư mục cấu hình: {e}"))?;
            }
            _ => return Err("Trang cài đặt hệ thống không hợp lệ".to_string()),
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = pane;
        Err("Chưa hỗ trợ trên hệ điều hành này".to_string())
    }
}

/// Agent đã thoát: bảng chọn chạy ngầm không còn việc gì. Để nó sống thì sau khi cập nhật app,
/// agent mới sẽ mở lại bảng của bản cũ. Cửa sổ Cài đặt đang mở thì giữ nguyên.
#[cfg(unix)]
fn exit_if_only_in_background(app: &AppHandle) {
    let settings_open = app.get_webview_window("main").is_some_and(|win| {
        win.is_visible().unwrap_or(false) || win.is_minimized().unwrap_or(false)
    });
    if !settings_open {
        app.exit(0);
    }
}

#[cfg(unix)]
fn start_ipc_subscriber(app: AppHandle) {
    let _ = thread::Builder::new()
        .name("xone-settings-ipc".into())
        .spawn(move || {
            let Ok((cfg_path, sock_path)) = default_paths() else {
                return;
            };
            let mut last_online = false;

            loop {
                match xone_ipc::unix::connect_verified(&sock_path, Duration::from_secs(60)) {
                    Ok(stream) => {
                        let Ok(mut writer) = stream.try_clone() else {
                            thread::sleep(Duration::from_secs(1));
                            continue;
                        };
                        if xone_ipc::write_json_line(
                            &mut writer,
                            &IpcRequest::Hello { v: IPC_VERSION },
                        )
                        .is_err()
                        {
                            thread::sleep(Duration::from_secs(1));
                            continue;
                        }
                        let mut reader = BufReader::new(stream);
                        if !last_online {
                            last_online = true;
                            emit_snapshot(&app, &cfg_path, &sock_path);
                        }

                        while let Ok(line) = xone_ipc::read_bounded_line(&mut reader) {
                            match serde_json::from_str::<IpcMessage>(&line) {
                                Ok(IpcMessage::StatusChanged { .. }) => {
                                    emit_snapshot(&app, &cfg_path, &sock_path);
                                }
                                Ok(IpcMessage::OpenPicker { has_target, .. }) => {
                                    show_picker_window(&app, has_target);
                                }
                                _ => {}
                            }
                        }
                        if last_online {
                            last_online = false;
                            emit_snapshot(&app, &cfg_path, &sock_path);
                            exit_if_only_in_background(&app);
                        }
                    }
                    Err(_) => {
                        if last_online {
                            last_online = false;
                            emit_snapshot(&app, &cfg_path, &sock_path);
                        }
                    }
                }
                thread::sleep(Duration::from_secs(1));
            }
        });
}

fn build_vietnamese_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let app_submenu = SubmenuBuilder::new(app, "Cài đặt XONE Type")
        .item(&PredefinedMenuItem::close_window(app, Some("Đóng cửa sổ"))?)
        .separator()
        .item(&PredefinedMenuItem::quit(
            app,
            Some("Thoát Cài đặt XONE Type"),
        )?)
        .build()?;

    let edit_submenu = SubmenuBuilder::new(app, "Sửa")
        .item(&PredefinedMenuItem::undo(app, Some("Hoàn tác"))?)
        .item(&PredefinedMenuItem::redo(app, Some("Làm lại"))?)
        .separator()
        .item(&PredefinedMenuItem::cut(app, Some("Cắt"))?)
        .item(&PredefinedMenuItem::copy(app, Some("Sao chép"))?)
        .item(&PredefinedMenuItem::paste(app, Some("Dán"))?)
        .item(&PredefinedMenuItem::select_all(app, Some("Chọn tất cả"))?)
        .build()?;

    MenuBuilder::new(app)
        .item(&app_submenu)
        .item(&edit_submenu)
        .build()
}

pub fn run() {
    let launch_picker = std::env::args().any(|arg| arg == "--picker");
    let app = tauri::Builder::default()
        .manage(PickerRuntimeState::default())
        .menu(build_vietnamese_menu)
        .setup(move |app| {
            #[cfg(unix)]
            start_ipc_subscriber(app.handle().clone());

            if launch_picker {
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                show_picker_window(app.handle(), true);
            } else if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.show();
                let _ = main_win.set_focus();
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let label = window.label().to_string();
                let app = window.app_handle();
                if label == "picker" {
                    api.prevent_close();
                    let _ = dismiss_picker(app.clone());
                    return;
                }
                if label == "main" {
                    let keep_warm = app
                        .try_state::<PickerRuntimeState>()
                        .is_some_and(|st| st.warm.load(Ordering::Acquire));
                    if keep_warm {
                        api.prevent_close();
                        let _ = window.hide();
                        #[cfg(target_os = "macos")]
                        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            update_config,
            add_snippet,
            update_snippet,
            toggle_snippet,
            remove_snippet,
            restore_snippet,
            add_exception,
            update_exception,
            toggle_exception,
            remove_exception,
            restore_exception,
            set_app_state,
            remove_app_state,
            restore_app_state,
            clear_app_states,
            set_agent_enabled,
            set_raw_entry,
            set_trypad_active,
            open_picker,
            get_picker_state,
            search_symbols,
            get_sticker_asset,
            insert_symbol,
            insert_sticker,
            dismiss_picker,
            set_skin_tone,
            set_sticker_animated,
            clear_recent_symbols,
            reload_from_agent,
            open_external_link,
            open_system_pane,
        ])
        .build(tauri::generate_context!())
        .expect("khởi tạo cửa sổ Cài đặt XONE Type");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
            let _ = app_handle.set_activation_policy(tauri::ActivationPolicy::Regular);
            if let Some(win) = app_handle.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app_handle, event);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_fails_cleanly_when_agent_not_running_and_does_not_modify_file() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("config.toml");
        let sock_path = dir.path().join("missing.sock");

        xone_config::update_at(&cfg_path, |c| {
            c.method = InputMethodConfig::Telex;
            Ok(())
        })
        .unwrap();

        let err = ensure_agent_online_and_reload(&cfg_path, &sock_path, |c| {
            c.method = InputMethodConfig::Vni;
            Ok(())
        })
        .unwrap_err();
        assert!(err.contains("chưa chạy"));

        let loaded = xone_config::load_at(&cfg_path).unwrap();
        assert_eq!(loaded.config().method, InputMethodConfig::Telex);

        let snap = build_snapshot_with_paths(&cfg_path, &sock_path).unwrap();
        assert!(snap.agent_warning.is_some());
    }

    #[test]
    fn restore_snippet_preserves_index_and_rejects_duplicate() {
        let mut cfg = AppConfig::default();
        let a = add_snippet_to_cfg(&mut cfg, "a".into(), "Alpha".into()).unwrap();
        let b = add_snippet_to_cfg(&mut cfg, "b".into(), "Beta".into()).unwrap();
        let _c = add_snippet_to_cfg(&mut cfg, "c".into(), "Gamma".into()).unwrap();
        remove_snippet_from_cfg(&mut cfg, &b.id).unwrap();
        restore_snippet_in_cfg(&mut cfg, b, Some(1)).unwrap();
        assert_eq!(
            cfg.snippets
                .iter()
                .map(|s| s.trigger.as_str())
                .collect::<Vec<_>>(),
            vec!["c", "b", "a"]
        );
        assert!(restore_snippet_in_cfg(&mut cfg, a, Some(0)).is_err());
    }

    #[test]
    fn word_exceptions_validate_whitespace_and_restore_order() {
        let mut cfg = AppConfig::default();
        assert!(
            add_exception_to_cfg(&mut cfg, "two words".into(), WordWinnerConfig::English).is_err()
        );
        assert!(add_exception_to_cfg(&mut cfg, "rút".into(), WordWinnerConfig::English).is_err());
        let first =
            add_exception_to_cfg(&mut cfg, "khas".into(), WordWinnerConfig::English).unwrap();
        let second =
            add_exception_to_cfg(&mut cfg, "hoac".into(), WordWinnerConfig::English).unwrap();
        assert!(add_exception_to_cfg(&mut cfg, "KHAS".into(), WordWinnerConfig::English).is_err());
        remove_exception_from_cfg(&mut cfg, &first.id).unwrap();
        restore_exception_in_cfg(&mut cfg, first, Some(1)).unwrap();
        assert_eq!(
            cfg.word_exceptions
                .iter()
                .map(|w| w.word.as_str())
                .collect::<Vec<_>>(),
            vec![second.word.as_str(), "khas"]
        );
    }

    #[test]
    fn external_link_allows_only_fixed_urls() {
        assert_eq!(fixed_external_url("website"), Some("https://xone.vn"));
        assert_eq!(
            fixed_external_url("github"),
            Some("https://github.com/xonevn-ai/Xone-Type")
        );
        assert_eq!(fixed_external_url("https://evil.example"), None);
    }

    #[test]
    fn search_symbols_supports_vietnamese_ascii_and_skin_tone() {
        let pho = search_symbols("phở".into(), None, 0, 10).unwrap();
        assert!(pho.iter().any(|s| s.glyph == "🍜"));
        let pho_ascii = search_symbols("pho".into(), None, 0, 10).unwrap();
        assert!(pho_ascii.iter().any(|s| s.glyph == "🍜"));
        let wave = search_symbols("vẫy".into(), Some("people".into()), 2, 20).unwrap();
        assert!(wave.iter().any(|s| s.id == "u_1f44b" && s.glyph == "👋🏼"));
    }

    #[test]
    fn picker_state_dto_serializes_snake_case_keys_matching_ts_bridge() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("config.toml");
        let sock_path = dir.path().join("missing.sock");
        let dto = build_picker_state_with_paths(&cfg_path, &sock_path, true).unwrap();
        let json = serde_json::to_value(&dto).unwrap();
        assert!(json.get("skin_tone").is_some(), "missing skin_tone: {json}");
        assert!(
            json.get("sticker_animated").is_some(),
            "missing sticker_animated: {json}"
        );
        assert!(
            json.get("picker_shortcut").is_some(),
            "missing picker_shortcut: {json}"
        );
        assert!(
            json.get("has_target").is_some(),
            "missing has_target: {json}"
        );
        assert!(json.get("skinTone").is_none());
    }

    #[test]
    fn get_sticker_asset_rejects_traversal_and_reads_webp_gif() {
        assert!(read_sticker_data_url("../secret", "webp").is_err());
        assert!(read_sticker_data_url("be-phim/cam-on", "webp").is_err());
        assert!(read_sticker_data_url("unknown", "webp").is_err());
        assert!(read_sticker_data_url("be-phim-cam-on", "png").is_err());

        let webp = read_sticker_data_url("be-phim-cam-on", "webp").unwrap();
        assert!(webp.starts_with("data:image/webp;base64,"));
        let gif = read_sticker_data_url("be-phim-cam-on", "gif").unwrap();
        assert!(gif.starts_with("data:image/gif;base64,"));
    }

    #[test]
    fn search_symbols_finds_xone_stickers_and_lists_all_28() {
        let all_xone = search_symbols(String::new(), Some("xone".into()), 0, 100).unwrap();
        assert_eq!(all_xone.len(), 28);
        assert!(all_xone.iter().all(|s| s.kind == "sticker"));

        let hits = search_symbols("het tien".into(), None, 0, 50).unwrap();
        assert!(hits
            .iter()
            .any(|s| s.id == "be-phim-het-tien" && s.kind == "sticker"));
    }
}
