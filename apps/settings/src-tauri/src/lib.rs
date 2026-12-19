//! Backend Tauri v2 cho cửa sổ Cài đặt XONE Type.
//! Đọc/ghi trực tiếp `config.toml` qua `xone-config` và đồng bộ qua `xone-ipc`.

#[cfg(all(not(debug_assertions), not(feature = "custom-protocol")))]
compile_error!("Bản release phải build với --features custom-protocol, nếu không cửa sổ sẽ trống.");

use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use xone_config::{AppConfig, InputMethodConfig, LoadStatus, SnippetConfig, ToneStyleConfig};
use xone_ipc::{IpcMessage, IpcRequest, IPC_VERSION};

static SNIPPET_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineConfigDto {
    pub enabled: bool,
    pub method: InputMethodConfig,
    pub tone_style: ToneStyleConfig,
    pub quick_consonant_start: bool,
    pub quick_consonant_end: bool,
    pub auto_restore_english: bool,
    pub enable_macros: bool,
    pub autostart: bool,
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
            autostart: cfg.autostart,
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
    pub autostart: Option<bool>,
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
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshotDto {
    pub os: String,
    pub os_label: String,
    pub version: String,
    pub config: EngineConfigDto,
    pub snippets: Vec<SnippetDto>,
    pub agent_warning: Option<String>,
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

fn next_snippet_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = SNIPPET_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("s-{nanos}-{seq}")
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
    let ipc_warning = match xone_ipc::unix::get_status(sock_path) {
        Ok(st) => st.config_warning,
        Err(_) => Some(
            "XONE Type (tiến trình nền) chưa chạy. Hãy mở XONE Type trên thanh menu trước khi thay đổi cài đặt."
                .to_string(),
        ),
    };
    #[cfg(not(unix))]
    let ipc_warning: Option<String> = {
        let _ = sock_path;
        None
    };

    let agent_warning = match (cfg_warning, ipc_warning) {
        (Some(c), Some(i)) if c != i => Some(format!("{c} {i}")),
        (Some(c), _) => Some(c),
        (None, Some(i)) => Some(i),
        (None, None) => None,
    };

    let cfg = status.config();
    let (os, os_label) = current_os_info();
    Ok(SettingsSnapshotDto {
        os: os.to_string(),
        os_label: os_label.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        config: EngineConfigDto::from(cfg),
        snippets: cfg.snippets.iter().map(SnippetDto::from).collect(),
        agent_warning,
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
    if let Some(v) = patch.autostart {
        cfg.autostart = v;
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
        id: next_snippet_id(),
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
    if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
        let _ = app.emit("settings-updated", snap);
    }
    res
}

#[tauri::command]
fn add_snippet(app: AppHandle, trigger: String, expansion: String) -> Result<SnippetDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        add_snippet_to_cfg(cfg, trigger, expansion)
    });
    if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
        let _ = app.emit("settings-updated", snap);
    }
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
    if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
        let _ = app.emit("settings-updated", snap);
    }
    res
}

#[tauri::command]
fn toggle_snippet(app: AppHandle, id: String, enabled: bool) -> Result<SnippetDto, String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        toggle_snippet_in_cfg(cfg, id, enabled)
    });
    if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
        let _ = app.emit("settings-updated", snap);
    }
    res
}

#[tauri::command]
fn remove_snippet(app: AppHandle, id: String) -> Result<(), String> {
    let (cfg_path, sock_path) = default_paths()?;
    let res = ensure_agent_online_and_reload(&cfg_path, &sock_path, |cfg| {
        remove_snippet_from_cfg(cfg, &id)
    });
    if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
        let _ = app.emit("settings-updated", snap);
    }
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
    if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
        let _ = app.emit("settings-updated", snap);
    }
    res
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
                            if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
                                let _ = app.emit("settings-updated", snap);
                            }
                        }

                        while let Ok(line) = xone_ipc::read_bounded_line(&mut reader) {
                            if let Ok(IpcMessage::StatusChanged { .. }) =
                                serde_json::from_str(&line)
                            {
                                if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
                                    let _ = app.emit("settings-updated", snap);
                                }
                            }
                        }
                        if last_online {
                            last_online = false;
                            if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
                                let _ = app.emit("settings-updated", snap);
                            }
                        }
                    }
                    Err(_) => {
                        if last_online {
                            last_online = false;
                            if let Ok(snap) = build_snapshot_with_paths(&cfg_path, &sock_path) {
                                let _ = app.emit("settings-updated", snap);
                            }
                        }
                    }
                }
                thread::sleep(Duration::from_secs(1));
            }
        });
}

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            #[cfg(unix)]
            start_ipc_subscriber(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            update_config,
            add_snippet,
            update_snippet,
            toggle_snippet,
            remove_snippet,
            restore_snippet,
        ])
        .build(tauri::generate_context!())
        .expect("khởi tạo cửa sổ Cài đặt XONE Type");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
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
        // Thứ tự hiện tại: [c, b, a], xoá b tại index 1
        remove_snippet_from_cfg(&mut cfg, &b.id).unwrap();
        restore_snippet_in_cfg(&mut cfg, b.clone(), Some(1)).unwrap();
        assert_eq!(
            cfg.snippets
                .iter()
                .map(|s| s.trigger.as_str())
                .collect::<Vec<_>>(),
            vec!["c", "b", "a"]
        );
        assert!(restore_snippet_in_cfg(&mut cfg, a, Some(0)).is_err());
    }
}
