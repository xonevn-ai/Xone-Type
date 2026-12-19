//! XONE Type Agent — Tiến trình nền menu bar (macOS / Windows).
//! Trên Linux, bộ gõ dùng engine IBus (ADR-0003) nên không chạy tiến trình này.

// Windows: bản phát hành chạy nền, không mở cửa sổ dòng lệnh.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {
    println!("XONE Type trên Linux sử dụng engine IBus, không dùng xone-agent.");
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod icon;

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod desktop {
    use std::collections::HashMap;
    #[cfg(unix)]
    use std::io::BufReader;
    #[cfg(unix)]
    use std::path::PathBuf;
    #[cfg(target_os = "macos")]
    use std::process::Command;
    use std::sync::mpsc;
    #[cfg(unix)]
    use std::sync::{Arc, Mutex};
    #[cfg(unix)]
    use std::thread;
    use std::time::{Duration, Instant};

    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
    use tray_icon::{TrayIcon, TrayIconBuilder};
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
    use xone_config::{
        AppConfig, AppStateConfig, PickerShortcut as ConfigPickerShortcut, SnippetConfig,
        ToggleShortcut as ConfigToggleShortcut, WordExceptionConfig,
    };
    use xone_ime_core::{EngineConfig, InputMethod, ToneStyle, Winner};
    use xone_ipc::AgentStatus;
    #[cfg(unix)]
    use xone_ipc::{IpcMessage, IpcRequest, IPC_VERSION};
    use xone_session::{
        is_own_app, PickerShortcut as SessionPickerShortcut, SessionOptions,
        ToggleShortcut as SessionToggleShortcut,
    };

    #[cfg(target_os = "macos")]
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};

    #[cfg(target_os = "macos")]
    use xone_os_macos::{
        autostart::{autostart_pending_approval, autostart_state, set_autostart},
        focus::{
            activate_app_pid, bundle_app_pid, frontmost_app, is_process_alive,
            register_app_activation_observer,
        },
        inject::{post_unicode_session, DEFAULT_UNICODE_KEYCODE},
        input_source::{
            is_keyboard_layout_active, open_keyboard_settings, register_input_source_observer,
        },
        permission::{is_accessibility_trusted, open_accessibility_settings},
        secure::is_secure_input_enabled,
        sticker_paste::{
            macos::{file_path_to_url_string, MacOsPasteboardBackend},
            ClipboardRestoreController, StickerPasteData,
        },
        tap::{MacOsTap, TapNotice},
    };

    #[cfg(target_os = "windows")]
    use xone_os_windows::compat::{
        frontmost_app, is_keyboard_layout_active, open_keyboard_settings, TapNotice,
        WindowsTap as MacOsTap,
    };

    use crate::icon::{build_tray_icon, TrayBadge};

    /// Windows không cần quyền riêng để gắn hook bàn phím.
    #[cfg(not(target_os = "macos"))]
    fn is_accessibility_trusted() -> bool {
        true
    }
    #[cfg(not(target_os = "macos"))]
    fn open_accessibility_settings() {}
    #[cfg(not(target_os = "macos"))]
    fn is_secure_input_enabled() -> bool {
        false
    }
    #[cfg(not(target_os = "macos"))]
    fn bundle_app_pid(_bundle_id: &str) -> Option<i32> {
        None
    }
    #[cfg(not(target_os = "macos"))]
    fn is_process_alive(_pid: i32) -> bool {
        false
    }
    #[cfg(not(target_os = "macos"))]
    fn activate_app_pid(_pid: i32) -> bool {
        false
    }
    #[cfg(not(target_os = "macos"))]
    fn register_app_activation_observer(_cb: Box<dyn Fn() + Send + Sync>) {}
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn is_keyboard_layout_active() -> bool {
        true
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn open_keyboard_settings() {}
    #[cfg(not(target_os = "macos"))]
    fn register_input_source_observer(_cb: Box<dyn Fn() + Send + Sync>) {}
    #[cfg(not(target_os = "macos"))]
    fn autostart_state() -> Option<bool> {
        None
    }
    #[cfg(not(target_os = "macos"))]
    fn autostart_pending_approval() -> bool {
        false
    }
    #[cfg(not(target_os = "macos"))]
    fn set_autostart(_enabled: bool) -> Result<bool, String> {
        Err("Chưa hỗ trợ autostart trên hệ điều hành này".into())
    }

    // Windows chưa có kênh điều khiển (named pipe làm ở mốc Windows) nên chưa tạo hai biến thể Ipc*.
    #[cfg_attr(not(unix), expect(dead_code))]
    #[derive(Debug)]
    pub enum AgentWakeup {
        Menu(MenuId),
        FocusChanged,
        InputSourceChanged,
        Tap(TapNotice),
        IpcReloadConfig(mpsc::Sender<Result<AgentStatus, String>>),
        IpcSetEnabled {
            enabled: bool,
            reply: mpsc::Sender<Result<AgentStatus, String>>,
        },
        IpcSetRawEntry(bool),
        IpcSetTrypadActive(bool),
        IpcOpenPicker {
            from_trypad: bool,
            reply: mpsc::Sender<Result<(), String>>,
        },
        IpcInsertSymbol {
            symbol_id: String,
            skin_tone: u8,
            reply: mpsc::Sender<Result<(), String>>,
        },
        IpcInsertSticker {
            sticker_id: String,
            animated: bool,
            reply: mpsc::Sender<Result<(), String>>,
        },
        #[cfg(target_os = "macos")]
        MainPasteSticker {
            target_pid: i32,
            sticker_id: String,
            animated: bool,
            reply: mpsc::Sender<Result<(), String>>,
        },
        IpcDismissPicker,
    }

    struct AgentMenuIds {
        open_settings: MenuId,
        open_picker: MenuId,
        toggle_enabled: MenuId,
        method_telex: MenuId,
        method_vni: MenuId,
        tone_modern: MenuId,
        tone_trad: MenuId,
        permission: MenuId,
        input_source: MenuId,
        quit: MenuId,
    }

    #[cfg(unix)]
    const IPC_WRITE_TIMEOUT: Duration = Duration::from_millis(200);

    #[cfg(unix)]
    struct IpcHub {
        status: Mutex<AgentStatus>,
        subscribers: Mutex<Vec<std::os::unix::net::UnixStream>>,
    }

    #[cfg(unix)]
    impl IpcHub {
        fn new(initial: AgentStatus) -> Self {
            Self {
                status: Mutex::new(initial),
                subscribers: Mutex::new(Vec::new()),
            }
        }

        fn update_and_broadcast(&self, next: AgentStatus) {
            let changed = {
                let mut guard = self.status.lock().unwrap_or_else(|p| p.into_inner());
                if *guard == next {
                    false
                } else {
                    *guard = next.clone();
                    true
                }
            };
            if !changed {
                return;
            }
            let msg = IpcMessage::StatusChanged {
                v: IPC_VERSION,
                status: next,
            };
            self.broadcast(&msg);
        }

        fn broadcast(&self, msg: &IpcMessage) -> bool {
            let mut subs = self.subscribers.lock().unwrap_or_else(|p| p.into_inner());
            subs.retain_mut(|stream| xone_ipc::write_json_line(stream, msg).is_ok());
            !subs.is_empty()
        }

        fn current_status(&self) -> AgentStatus {
            self.status
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone()
        }
    }

    #[cfg(unix)]
    fn start_ipc_server(
        sock_path: PathBuf,
        hub: Arc<IpcHub>,
        proxy: EventLoopProxy<AgentWakeup>,
    ) -> Option<PathBuf> {
        let listener = xone_ipc::unix::bind_socket(&sock_path).ok()?;
        let cleanup_path = sock_path;

        let _ = thread::Builder::new()
            .name("xone-ipc-server".into())
            .spawn(move || {
                for incoming in listener.incoming() {
                    let stream = match incoming {
                        Ok(s) => s,
                        Err(_) => break,
                    };
                    if xone_ipc::unix::verify_same_uid(&stream).is_err() {
                        continue;
                    }
                    // Trạng thái được phát từ luồng chính: cửa sổ bị treo không được làm treo menu.
                    if stream.set_write_timeout(Some(IPC_WRITE_TIMEOUT)).is_err() {
                        continue;
                    }
                    let hub_c = Arc::clone(&hub);
                    let proxy_c = proxy.clone();
                    let _ = thread::Builder::new()
                        .name("xone-ipc-client".into())
                        .spawn(move || handle_ipc_client(stream, hub_c, proxy_c));
                }
            });

        Some(cleanup_path)
    }

    #[cfg(unix)]
    fn handle_ipc_client(
        stream: std::os::unix::net::UnixStream,
        hub: Arc<IpcHub>,
        proxy: EventLoopProxy<AgentWakeup>,
    ) {
        let Ok(mut writer) = stream.try_clone() else {
            return;
        };
        let mut reader = BufReader::new(stream);
        let mut subscribed = false;

        while let Ok(line) = xone_ipc::read_bounded_line(&mut reader) {
            let req: IpcRequest = match serde_json::from_str(&line) {
                Ok(r) => r,
                Err(e) => {
                    let _ = xone_ipc::write_json_line(
                        &mut writer,
                        &IpcMessage::Error {
                            v: IPC_VERSION,
                            message: format!("Lệnh IPC không hợp lệ: {e}"),
                        },
                    );
                    continue;
                }
            };
            if req.version() != IPC_VERSION {
                let _ = xone_ipc::write_json_line(
                    &mut writer,
                    &IpcMessage::Error {
                        v: IPC_VERSION,
                        message: format!("Phiên bản IPC không hỗ trợ: {}", req.version()),
                    },
                );
                continue;
            }

            let resp = match req {
                IpcRequest::Hello { .. } => {
                    if !subscribed {
                        if let Ok(sub_stream) = writer.try_clone() {
                            let mut subs =
                                hub.subscribers.lock().unwrap_or_else(|p| p.into_inner());
                            subs.push(sub_stream);
                            subscribed = true;
                        }
                    }
                    IpcMessage::HelloAck {
                        v: IPC_VERSION,
                        protocol: IPC_VERSION,
                    }
                }
                IpcRequest::GetStatus { .. } => IpcMessage::Status {
                    v: IPC_VERSION,
                    status: hub.current_status(),
                },
                IpcRequest::ReloadConfig { .. } => {
                    let (tx, rx) = mpsc::channel();
                    if proxy.send_event(AgentWakeup::IpcReloadConfig(tx)).is_err() {
                        IpcMessage::Error {
                            v: IPC_VERSION,
                            message: "Agent đang thoát".into(),
                        }
                    } else {
                        match rx.recv_timeout(Duration::from_secs(2)) {
                            Ok(Ok(status)) => IpcMessage::Status {
                                v: IPC_VERSION,
                                status,
                            },
                            Ok(Err(message)) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message,
                            },
                            Err(_) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message: "Quá thời gian chờ agent tải lại cấu hình".into(),
                            },
                        }
                    }
                }
                IpcRequest::SetRawEntry { active, .. } => {
                    if proxy
                        .send_event(AgentWakeup::IpcSetRawEntry(active))
                        .is_err()
                    {
                        IpcMessage::Error {
                            v: IPC_VERSION,
                            message: "Agent đang thoát".into(),
                        }
                    } else {
                        IpcMessage::Ok { v: IPC_VERSION }
                    }
                }
                IpcRequest::SetEnabled { enabled, .. } => {
                    let (tx, rx) = mpsc::channel();
                    if proxy
                        .send_event(AgentWakeup::IpcSetEnabled { enabled, reply: tx })
                        .is_err()
                    {
                        IpcMessage::Error {
                            v: IPC_VERSION,
                            message: "Agent đang thoát".into(),
                        }
                    } else {
                        match rx.recv_timeout(Duration::from_secs(2)) {
                            Ok(Ok(status)) => IpcMessage::Status {
                                v: IPC_VERSION,
                                status,
                            },
                            Ok(Err(message)) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message,
                            },
                            Err(_) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message: "Quá thời gian chờ agent cập nhật trạng thái".into(),
                            },
                        }
                    }
                }
                IpcRequest::SetTrypadActive { active, .. } => {
                    if proxy
                        .send_event(AgentWakeup::IpcSetTrypadActive(active))
                        .is_err()
                    {
                        IpcMessage::Error {
                            v: IPC_VERSION,
                            message: "Agent đang thoát".into(),
                        }
                    } else {
                        IpcMessage::Ok { v: IPC_VERSION }
                    }
                }
                IpcRequest::OpenPicker { from_trypad, .. } => {
                    let (tx, rx) = mpsc::channel();
                    if proxy
                        .send_event(AgentWakeup::IpcOpenPicker {
                            from_trypad,
                            reply: tx,
                        })
                        .is_err()
                    {
                        IpcMessage::Error {
                            v: IPC_VERSION,
                            message: "Agent đang thoát".into(),
                        }
                    } else {
                        match rx.recv_timeout(Duration::from_secs(2)) {
                            Ok(Ok(())) => IpcMessage::Ok { v: IPC_VERSION },
                            Ok(Err(message)) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message,
                            },
                            Err(_) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message: "Quá thời gian chờ mở bảng biểu tượng".into(),
                            },
                        }
                    }
                }
                IpcRequest::InsertSymbol {
                    symbol_id,
                    skin_tone,
                    ..
                } => {
                    let (tx, rx) = mpsc::channel();
                    if proxy
                        .send_event(AgentWakeup::IpcInsertSymbol {
                            symbol_id,
                            skin_tone,
                            reply: tx,
                        })
                        .is_err()
                    {
                        IpcMessage::Error {
                            v: IPC_VERSION,
                            message: "Agent đang thoát".into(),
                        }
                    } else {
                        match rx.recv_timeout(Duration::from_secs(2)) {
                            Ok(Ok(())) => IpcMessage::Ok { v: IPC_VERSION },
                            Ok(Err(message)) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message,
                            },
                            Err(_) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message: "Quá thời gian chờ chèn biểu tượng".into(),
                            },
                        }
                    }
                }
                IpcRequest::InsertSticker {
                    sticker_id,
                    animated,
                    ..
                } => {
                    let (tx, rx) = mpsc::channel();
                    if proxy
                        .send_event(AgentWakeup::IpcInsertSticker {
                            sticker_id,
                            animated,
                            reply: tx,
                        })
                        .is_err()
                    {
                        IpcMessage::Error {
                            v: IPC_VERSION,
                            message: "Agent đang thoát".into(),
                        }
                    } else {
                        match rx.recv_timeout(Duration::from_secs(2)) {
                            Ok(Ok(())) => IpcMessage::Ok { v: IPC_VERSION },
                            Ok(Err(message)) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message,
                            },
                            Err(_) => IpcMessage::Error {
                                v: IPC_VERSION,
                                message: "Quá thời gian chờ dán sticker".into(),
                            },
                        }
                    }
                }
                IpcRequest::DismissPicker { .. } => {
                    let _ = proxy.send_event(AgentWakeup::IpcDismissPicker);
                    IpcMessage::Ok { v: IPC_VERSION }
                }
            };

            if xone_ipc::write_json_line(&mut writer, &resp).is_err() {
                break;
            }
        }
    }

    fn enabled_macros(snippets: &[SnippetConfig]) -> Vec<(String, String)> {
        snippets
            .iter()
            .filter(|s| s.enabled && !s.trigger.trim().is_empty())
            .map(|s| (s.trigger.clone(), s.expansion.clone()))
            .collect()
    }

    fn enabled_exceptions(exceptions: &[WordExceptionConfig]) -> Vec<(String, Winner)> {
        exceptions
            .iter()
            .filter(|e| e.enabled && !e.word.trim().is_empty())
            .map(|e| (e.word.clone(), e.winner.into()))
            .collect()
    }

    fn app_states_map(entries: &[AppStateConfig]) -> HashMap<String, bool> {
        entries
            .iter()
            .filter(|e| !e.app_id.trim().is_empty())
            .map(|e| (e.app_id.clone(), e.enabled))
            .collect()
    }

    fn to_session_options(
        toggle_shortcut: ConfigToggleShortcut,
        picker_shortcut: ConfigPickerShortcut,
        esc_restore: bool,
        remember_app_state: bool,
    ) -> SessionOptions {
        let sc = match toggle_shortcut {
            ConfigToggleShortcut::CtrlShift => SessionToggleShortcut::CtrlShift,
            ConfigToggleShortcut::DoubleShift => SessionToggleShortcut::DoubleShift,
            ConfigToggleShortcut::Disabled => SessionToggleShortcut::Disabled,
        };
        let psc = match picker_shortcut {
            ConfigPickerShortcut::CtrlAltE => SessionPickerShortcut::CtrlAltE,
            ConfigPickerShortcut::CtrlShiftE => SessionPickerShortcut::CtrlShiftE,
            ConfigPickerShortcut::Disabled => SessionPickerShortcut::Disabled,
        };
        SessionOptions {
            toggle_shortcut: sc,
            picker_shortcut: psc,
            esc_restore,
            remember_app_state,
        }
    }

    /// Khởi động tiến trình con và thu dọn khi nó thoát, không để lại tiến trình zombie.
    #[cfg(target_os = "macos")]
    fn spawn_and_reap(cmd: &mut Command) {
        if let Ok(mut child) = cmd.spawn() {
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }

    fn spawn_picker_process() {
        #[cfg(target_os = "macos")]
        {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(macos_dir) = exe.parent() {
                    let helper_bin = macos_dir
                        .join("../Helpers/XONE Type Settings.app/Contents/MacOS/xone-settings");
                    if helper_bin.exists() {
                        spawn_and_reap(Command::new(helper_bin).arg("--picker"));
                        return;
                    }
                    let sibling_bin = macos_dir.join("xone-settings");
                    if sibling_bin.exists() {
                        spawn_and_reap(Command::new(sibling_bin).arg("--picker"));
                        return;
                    }
                }
            }
            let _ = Command::new("open")
                .args(["-b", "vn.xone.type.settings", "--args", "--picker"])
                .spawn();
        }
    }

    #[cfg(target_os = "macos")]
    fn resolve_stickers_dir() -> Option<PathBuf> {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(macos_dir) = exe.parent() {
                let bundled = macos_dir.join("../Resources/stickers");
                if bundled.is_dir() {
                    return Some(bundled);
                }
            }
        }
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/stickers/xone");
        dev.is_dir().then_some(dev)
    }

    #[cfg(unix)]
    fn focus_target_and_verify(target_pid: i32) -> Result<(), String> {
        if !is_process_alive(target_pid) {
            return Err("Ứng dụng đích đã đóng hoặc không còn nhận nhập liệu.".to_string());
        }
        if !activate_app_pid(target_pid) {
            return Err("Không thể trả tiêu điểm về ứng dụng đích.".to_string());
        }
        let mut focused = false;
        for _ in 0..50 {
            if frontmost_app().is_some_and(|(_, pid)| pid == target_pid) {
                focused = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if !focused {
            return Err("Không thể trả tiêu điểm về ứng dụng đích.".to_string());
        }
        if !is_accessibility_trusted() {
            return Err("Chưa có quyền Accessibility để chèn biểu tượng.".to_string());
        }
        if is_secure_input_enabled() {
            return Err("Đang ở ô nhập liệu bảo mật (Secure Input), không thể chèn.".to_string());
        }
        Ok(())
    }

    fn open_settings_window() {
        #[cfg(target_os = "macos")]
        {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(macos_dir) = exe.parent() {
                    let helpers_app = macos_dir.join("../Helpers/XONE Type Settings.app");
                    if helpers_app.exists() {
                        let _ = Command::new("open").arg(helpers_app).spawn();
                        return;
                    }
                    let sibling_app = macos_dir.join("XONE Type Settings.app");
                    if sibling_app.exists() {
                        let _ = Command::new("open").arg(sibling_app).spawn();
                        return;
                    }
                }
            }
            let _ = Command::new("open")
                .args(["-b", "vn.xone.type.settings"])
                .spawn();
        }
    }

    struct AgentApp {
        /// Cấu hình đang áp dụng; `cfg.enabled` là chế độ của ứng dụng phía trước.
        cfg: EngineConfig,
        /// Chế độ chung, được lưu vào `enabled` và dùng cho ứng dụng chưa ghi nhớ.
        base_enabled: bool,
        raw_entry: bool,
        trypad_active: bool,
        snippets: Vec<SnippetConfig>,
        word_exceptions: Vec<WordExceptionConfig>,
        app_states: Vec<AppStateConfig>,
        toggle_shortcut: ConfigToggleShortcut,
        picker_shortcut: ConfigPickerShortcut,
        esc_restore: bool,
        remember_app_state: bool,
        autostart: bool,
        config_warning: Option<String>,
        config_revision: u64,
        tap: Option<MacOsTap>,
        tray: Option<TrayIcon>,
        proxy: EventLoopProxy<AgentWakeup>,
        ids: AgentMenuIds,
        item_enabled: CheckMenuItem,
        item_emoji_picker: MenuItem,
        item_telex: CheckMenuItem,
        item_vni: CheckMenuItem,
        item_modern: CheckMenuItem,
        item_trad: CheckMenuItem,
        item_permission: MenuItem,
        item_secure: MenuItem,
        item_input_source: MenuItem,
        item_config_warning: MenuItem,
        last_app: String,
        last_external_target: Option<(String, i32)>,
        /// Lần gần nhất đã khởi động tiến trình bảng chọn; tránh mở hai tiến trình khi nhấn liên tiếp.
        picker_spawned_at: Option<Instant>,
        picker_target: Option<(String, i32)>,
        last_trusted: bool,
        last_secure: bool,
        last_external_ime: bool,
        disabled_by_timeout: bool,
        #[cfg(unix)]
        ipc_hub: Arc<IpcHub>,
        #[cfg(unix)]
        socket_cleanup_path: Option<PathBuf>,
        #[cfg(target_os = "macos")]
        sticker_paste: ClipboardRestoreController<MacOsPasteboardBackend>,
    }

    impl Drop for AgentApp {
        fn drop(&mut self) {
            #[cfg(target_os = "macos")]
            {
                let _ = self.sticker_paste.restore_now();
            }
            #[cfg(unix)]
            if let Some(path) = self.socket_cleanup_path.take() {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    impl AgentApp {
        fn current_status(&self, trusted: bool, secure: bool, external_ime: bool) -> AgentStatus {
            AgentStatus {
                enabled: self.cfg.enabled,
                accessibility_trusted: trusted,
                secure_input: secure,
                external_ime,
                disabled_by_timeout: self.disabled_by_timeout,
                config_warning: self.config_warning.clone(),
                config_revision: self.config_revision,
                autostart_pending_approval: autostart_pending_approval(),
            }
        }

        fn sync_menu_and_icon(&mut self, trusted: bool, secure: bool, external_ime: bool) {
            self.item_enabled
                .set_text(super::enabled_menu_label(self.toggle_shortcut));
            self.item_enabled.set_checked(self.cfg.enabled);
            self.item_emoji_picker
                .set_text(super::picker_menu_label(self.picker_shortcut));
            self.item_telex
                .set_checked(self.cfg.method == InputMethod::Telex);
            self.item_vni
                .set_checked(self.cfg.method == InputMethod::Vni);
            self.item_modern
                .set_checked(self.cfg.tone_style == ToneStyle::Modern);
            self.item_trad
                .set_checked(self.cfg.tone_style == ToneStyle::Traditional);

            #[cfg(target_os = "macos")]
            self.item_permission.set_text(if self.disabled_by_timeout {
                "Bộ gõ đã tự gỡ do quá giờ liên tiếp — Bấm để bật lại"
            } else if trusted {
                "Quyền Accessibility: Đã cấp"
            } else {
                "Chưa có quyền Accessibility — Bấm để mở Cài đặt"
            });
            #[cfg(not(target_os = "macos"))]
            self.item_permission.set_text(if self.tap.is_some() {
                "Bộ gõ: Đang chạy"
            } else {
                "Bộ gõ: Không gắn được hook bàn phím"
            });
            self.item_secure.set_text(if secure {
                "Secure Input: Đang bật (tạm dừng)"
            } else {
                "Secure Input: Tắt"
            });
            self.item_input_source.set_text(if external_ime {
                if cfg!(target_os = "windows") {
                    "Windows đang dùng bộ gõ khác (Vietnamese/CJK) — XONE tạm dừng. Chọn ENG"
                } else {
                    "macOS đang dùng bộ gõ khác. Hãy chọn bàn phím ABC"
                }
            } else {
                "Nguồn nhập: Bố cục bàn phím"
            });
            self.item_input_source.set_enabled(external_ime);

            self.item_config_warning
                .set_text(match &self.config_warning {
                    Some(_) => "Cấu hình: Lỗi config.toml — đang chạy mặc định",
                    None => "Cấu hình: Hợp lệ",
                });

            let badge = if !trusted || secure || external_ime || self.disabled_by_timeout {
                TrayBadge::Blocked
            } else if self.cfg.enabled {
                TrayBadge::Vietnamese
            } else {
                TrayBadge::English
            };

            if let Some(tray) = &self.tray {
                if let Ok(ic) = build_tray_icon(badge) {
                    let _ = tray.set_icon(Some(ic));
                    #[cfg(target_os = "macos")]
                    tray.set_icon_as_template(true);
                }
            }

            #[cfg(unix)]
            {
                let status = self.current_status(trusted, secure, external_ime);
                self.ipc_hub.update_and_broadcast(status);
            }
        }

        fn try_start_tap(&mut self) {
            if self.tap.is_some() || self.disabled_by_timeout || !is_accessibility_trusted() {
                return;
            }
            let proxy = self.proxy.clone();
            let tap_res = MacOsTap::start(
                self.cfg,
                Box::new(move |notice| {
                    let _ = proxy.send_event(AgentWakeup::Tap(notice));
                }),
            );
            if let Ok(tap) = tap_res {
                tap.set_session_options(to_session_options(
                    self.toggle_shortcut,
                    self.picker_shortcut,
                    self.esc_restore,
                    self.remember_app_state,
                ));
                tap.replace_macros(enabled_macros(&self.snippets));
                tap.replace_word_overrides(enabled_exceptions(&self.word_exceptions));
                tap.replace_app_states(app_states_map(&self.app_states), self.base_enabled);
                tap.set_raw_entry(self.raw_entry);
                if let Some((app_id, pid)) = frontmost_app() {
                    self.last_app = app_id.clone();
                    if !is_own_app(&app_id) {
                        self.last_external_target = Some((app_id.clone(), pid));
                    }
                    if let Some(new_enabled) = tap.set_current_app(app_id) {
                        self.cfg.enabled = new_enabled;
                    }
                }
                tap.set_secure_input(is_secure_input_enabled());
                tap.set_external_ime(!is_keyboard_layout_active());
                self.tap = Some(tap);
            }
        }

        fn record_current_app_toggle(&mut self, enabled: bool) {
            if self.remember_app_state && !self.last_app.is_empty() && !is_own_app(&self.last_app) {
                super::record_app_state_entry(&mut self.app_states, &self.last_app, enabled);
            } else {
                self.base_enabled = enabled;
            }
            if let Some(tap) = &self.tap {
                tap.replace_app_states(app_states_map(&self.app_states), self.base_enabled);
            }
        }

        fn persist_engine_config(&mut self) {
            if self.config_warning.is_some() {
                return;
            }
            let cfg = EngineConfig {
                enabled: self.base_enabled,
                ..self.cfg
            };
            let app_states = self.app_states.clone();
            let save_apps = self.remember_app_state;
            if let Err(err) = xone_config::update_default(|stored| {
                stored.apply_engine_config(cfg);
                if save_apps {
                    stored.app_states = app_states;
                }
                Ok(())
            }) {
                self.config_warning = Some(err.to_string());
            }
            self.config_revision += 1;
        }

        /// Người dùng có thể bật/tắt mục Đăng nhập ngay trong Cài đặt hệ thống.
        fn sync_autostart_from_system(&mut self) {
            let Some(actual) = autostart_state() else {
                return;
            };
            if actual == self.autostart || self.config_warning.is_some() {
                return;
            }
            self.autostart = actual;
            self.persist_autostart();
            self.sync_menu_and_icon(
                is_accessibility_trusted(),
                is_secure_input_enabled(),
                !is_keyboard_layout_active(),
            );
        }

        fn persist_autostart(&mut self) {
            let actual = self.autostart;
            if let Err(err) = xone_config::update_default(|stored| {
                stored.autostart = actual;
                Ok(())
            }) {
                self.config_warning = Some(err.to_string());
            }
            self.config_revision += 1;
        }

        fn apply_config(&mut self, persist: bool) {
            if let Some(tap) = &self.tap {
                tap.set_config(self.cfg);
            }
            if persist {
                self.persist_engine_config();
            }
            let trusted = is_accessibility_trusted();
            let secure = is_secure_input_enabled();
            let external_ime = !is_keyboard_layout_active();
            self.sync_menu_and_icon(trusted, secure, external_ime);
        }

        fn reload_from_disk(&mut self) -> Result<AgentStatus, String> {
            let status = xone_config::load_default().map_err(|e| e.to_string())?;
            let warning = status.warning().map(str::to_string);
            let loaded: AppConfig = status.config().clone();
            let mut result = Ok(());
            self.config_revision += 1;

            if let Some(ref w) = warning {
                self.config_warning = Some(w.clone());
                self.cfg = loaded.to_engine_config();
                self.snippets = loaded.snippets;
                self.word_exceptions = loaded.word_exceptions;
                self.app_states = loaded.app_states;
                self.toggle_shortcut = loaded.toggle_shortcut;
                self.picker_shortcut = loaded.picker_shortcut;
                self.esc_restore = loaded.esc_restore;
                self.remember_app_state = loaded.remember_app_state;
                result = Err(w.clone());
            } else {
                self.config_warning = None;
                self.cfg = loaded.to_engine_config();
                self.snippets = loaded.snippets;
                self.word_exceptions = loaded.word_exceptions;
                self.app_states = loaded.app_states;
                self.toggle_shortcut = loaded.toggle_shortcut;
                self.picker_shortcut = loaded.picker_shortcut;
                self.esc_restore = loaded.esc_restore;
                self.remember_app_state = loaded.remember_app_state;

                if loaded.autostart != self.autostart {
                    match set_autostart(loaded.autostart) {
                        Ok(actual) => self.autostart = actual,
                        Err(err) => {
                            self.autostart = autostart_state().unwrap_or(false);
                            self.persist_autostart();
                            result = Err(err);
                        }
                    }
                }
            }

            self.base_enabled = self.cfg.enabled;
            if self.remember_app_state {
                if let Some(entry) = self.app_states.iter().find(|e| e.app_id == self.last_app) {
                    self.cfg.enabled = entry.enabled;
                }
            }

            if let Some(tap) = &self.tap {
                tap.set_config(self.cfg);
                tap.set_session_options(to_session_options(
                    self.toggle_shortcut,
                    self.picker_shortcut,
                    self.esc_restore,
                    self.remember_app_state,
                ));
                tap.replace_macros(enabled_macros(&self.snippets));
                tap.replace_word_overrides(enabled_exceptions(&self.word_exceptions));
                tap.replace_app_states(app_states_map(&self.app_states), self.base_enabled);
            }

            let trusted = is_accessibility_trusted();
            let secure = is_secure_input_enabled();
            let external_ime = !is_keyboard_layout_active();
            self.sync_menu_and_icon(trusted, secure, external_ime);
            result.map(|()| self.current_status(trusted, secure, external_ime))
        }

        fn check_system_state(&mut self) {
            self.sync_autostart_from_system();
            let trusted = is_accessibility_trusted();
            let secure = is_secure_input_enabled();
            let external_ime = !is_keyboard_layout_active();

            if !trusted {
                if let Some(tap) = self.tap.take() {
                    tap.set_trusted(false);
                }
            } else if self.tap.is_none() && !self.disabled_by_timeout {
                self.try_start_tap();
            }

            let transition = super::evaluate_system_state(
                &mut self.last_trusted,
                &mut self.last_secure,
                &mut self.last_external_ime,
                trusted,
                secure,
                external_ime,
            );

            if transition.secure_changed {
                if let Some(tap) = &self.tap {
                    tap.set_secure_input(secure);
                }
            }
            if transition.external_ime_changed {
                if let Some(tap) = &self.tap {
                    tap.set_external_ime(external_ime);
                }
            }

            #[cfg(unix)]
            let pending_changed = self.ipc_hub.current_status().autostart_pending_approval
                != autostart_pending_approval();
            #[cfg(not(unix))]
            let pending_changed = false;
            if transition.menu_needs_sync || pending_changed {
                self.sync_menu_and_icon(trusted, secure, external_ime);
            }
        }

        fn resolve_picker_target(&self, from_trypad: bool) -> Option<(String, i32)> {
            if from_trypad {
                if let Some(pid) = bundle_app_pid("vn.xone.type.settings") {
                    return Some(("vn.xone.type.settings".to_string(), pid));
                }
            }
            if let Some((id, pid)) = frontmost_app() {
                if !is_own_app(&id) {
                    return Some((id, pid));
                }
                if id == "vn.xone.type.settings" && self.trypad_active {
                    return Some((id, pid));
                }
            }
            self.last_external_target
                .clone()
                .filter(|(_, pid)| is_process_alive(*pid))
        }

        fn open_emoji_picker(&mut self, from_trypad: bool) {
            self.picker_target = self.resolve_picker_target(from_trypad);
            let has_target = self.picker_target.is_some();
            #[cfg(unix)]
            let sent = self.ipc_hub.broadcast(&IpcMessage::OpenPicker {
                v: IPC_VERSION,
                has_target,
            });
            #[cfg(not(unix))]
            let sent = {
                let _ = has_target;
                false
            };
            if !sent && super::picker_spawn_allowed(self.picker_spawned_at, Instant::now()) {
                self.picker_spawned_at = Some(Instant::now());
                spawn_picker_process();
            }
        }
    }

    impl ApplicationHandler<AgentWakeup> for AgentApp {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_secs(1),
            ));
        }

        fn window_event(
            &mut self,
            _event_loop: &ActiveEventLoop,
            _window_id: winit::window::WindowId,
            _event: WindowEvent,
        ) {
        }

        fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AgentWakeup) {
            match event {
                AgentWakeup::Menu(id) => {
                    if id == self.ids.quit {
                        #[cfg(target_os = "macos")]
                        {
                            let _ = self.sticker_paste.restore_now();
                        }
                        self.tap.take();
                        event_loop.exit();
                    } else if id == self.ids.open_settings {
                        open_settings_window();
                    } else if id == self.ids.open_picker {
                        self.open_emoji_picker(false);
                    } else if id == self.ids.toggle_enabled {
                        self.cfg.enabled = !self.cfg.enabled;
                        self.record_current_app_toggle(self.cfg.enabled);
                        self.apply_config(true);
                    } else if id == self.ids.method_telex {
                        self.cfg.method = InputMethod::Telex;
                        self.apply_config(true);
                    } else if id == self.ids.method_vni {
                        self.cfg.method = InputMethod::Vni;
                        self.apply_config(true);
                    } else if id == self.ids.tone_modern {
                        self.cfg.tone_style = ToneStyle::Modern;
                        self.apply_config(true);
                    } else if id == self.ids.tone_trad {
                        self.cfg.tone_style = ToneStyle::Traditional;
                        self.apply_config(true);
                    } else if id == self.ids.permission {
                        if self.disabled_by_timeout {
                            self.disabled_by_timeout = false;
                            self.try_start_tap();
                            self.sync_menu_and_icon(
                                is_accessibility_trusted(),
                                is_secure_input_enabled(),
                                !is_keyboard_layout_active(),
                            );
                        } else if !is_accessibility_trusted() {
                            open_accessibility_settings();
                        }
                    } else if id == self.ids.input_source {
                        open_keyboard_settings();
                    }
                }
                AgentWakeup::FocusChanged => {
                    self.sync_autostart_from_system();
                    let mut toggled = None;
                    if let Some((app_id, pid)) = frontmost_app() {
                        if !is_own_app(&app_id) {
                            self.last_external_target = Some((app_id.clone(), pid));
                        }
                        if app_id != self.last_app {
                            self.last_app = app_id.clone();
                            if let Some(tap) = &self.tap {
                                toggled = tap.set_current_app(app_id);
                            }
                        }
                    }
                    if let Some(new_enabled) = toggled {
                        self.cfg.enabled = new_enabled;
                        self.sync_menu_and_icon(
                            is_accessibility_trusted(),
                            is_secure_input_enabled(),
                            !is_keyboard_layout_active(),
                        );
                    }
                }
                AgentWakeup::InputSourceChanged => {
                    self.check_system_state();
                }
                AgentWakeup::Tap(notice) => match notice {
                    TapNotice::ToggledEnabled(enabled) => {
                        self.cfg.enabled = enabled;
                        self.record_current_app_toggle(enabled);
                        self.persist_engine_config();
                        self.sync_menu_and_icon(
                            is_accessibility_trusted(),
                            is_secure_input_enabled(),
                            !is_keyboard_layout_active(),
                        );
                    }
                    TapNotice::DisabledByTimeout => {
                        self.disabled_by_timeout = true;
                        self.tap.take();
                        self.sync_menu_and_icon(
                            is_accessibility_trusted(),
                            is_secure_input_enabled(),
                            !is_keyboard_layout_active(),
                        );
                    }
                    TapNotice::OpenEmojiPicker => {
                        self.open_emoji_picker(false);
                    }
                },
                AgentWakeup::IpcReloadConfig(reply) => {
                    let res = self.reload_from_disk();
                    let _ = reply.send(res);
                }
                AgentWakeup::IpcSetRawEntry(active) => {
                    self.raw_entry = active;
                    if let Some(tap) = &self.tap {
                        tap.set_raw_entry(active);
                    }
                }
                AgentWakeup::IpcSetTrypadActive(active) => {
                    self.trypad_active = active;
                }
                AgentWakeup::IpcOpenPicker { from_trypad, reply } => {
                    self.open_emoji_picker(from_trypad);
                    let _ = reply.send(Ok(()));
                }
                AgentWakeup::IpcInsertSymbol {
                    symbol_id,
                    skin_tone,
                    reply,
                } => {
                    let Some(glyph) = xone_symbols::resolve_for_insert(&symbol_id, skin_tone)
                    else {
                        let _ = reply.send(Err(
                            "Mã biểu tượng không nằm trong danh mục hợp lệ.".to_string()
                        ));
                        return;
                    };
                    let Some((_, target_pid)) = self.picker_target.clone() else {
                        let _ =
                            reply
                                .send(Err("Chưa xác định được ứng dụng đích để chèn biểu tượng."
                                    .to_string()));
                        return;
                    };
                    #[cfg(unix)]
                    {
                        thread::spawn(move || {
                            if let Err(err) = focus_target_and_verify(target_pid) {
                                let _ = reply.send(Err(err));
                                return;
                            }
                            if post_unicode_session(DEFAULT_UNICODE_KEYCODE, glyph) {
                                let _ = reply.send(Ok(()));
                            } else {
                                let _ = reply
                                    .send(Err("Không thể gửi sự kiện bàn phím tới ứng dụng đích."
                                        .to_string()));
                            }
                        });
                    }
                    #[cfg(not(unix))]
                    {
                        let _ = (glyph, target_pid);
                        let _ =
                            reply
                                .send(Err("Chèn biểu tượng qua bảng mới hỗ trợ macOS ở mốc này."
                                    .to_string()));
                    }
                }
                AgentWakeup::IpcInsertSticker {
                    sticker_id,
                    animated,
                    reply,
                } => {
                    if xone_symbols::validate_sticker_id(&sticker_id).is_none() {
                        let _ = reply.send(Err(
                            "Mã sticker không nằm trong danh mục hợp lệ.".to_string()
                        ));
                        return;
                    }
                    let Some((_, target_pid)) = self.picker_target.clone() else {
                        let _ = reply.send(Err(
                            "Chưa xác định được ứng dụng đích để dán sticker.".to_string()
                        ));
                        return;
                    };
                    #[cfg(target_os = "macos")]
                    {
                        let proxy = self.proxy.clone();
                        thread::spawn(move || {
                            if let Err(err) = focus_target_and_verify(target_pid) {
                                let _ = reply.send(Err(err));
                                return;
                            }
                            if proxy
                                .send_event(AgentWakeup::MainPasteSticker {
                                    target_pid,
                                    sticker_id,
                                    animated,
                                    reply: reply.clone(),
                                })
                                .is_err()
                            {
                                let _ = reply.send(Err("Agent đang thoát".to_string()));
                            }
                        });
                    }
                    #[cfg(not(target_os = "macos"))]
                    {
                        let _ = (animated, target_pid);
                        let _ =
                            reply.send(Err("Dán sticker mới hỗ trợ macOS ở mốc này.".to_string()));
                    }
                }
                #[cfg(target_os = "macos")]
                AgentWakeup::MainPasteSticker {
                    target_pid,
                    sticker_id,
                    animated,
                    reply,
                } => {
                    let res = (|| -> Result<(), String> {
                        if xone_symbols::validate_sticker_id(&sticker_id).is_none() {
                            return Err("Mã sticker không nằm trong danh mục hợp lệ.".to_string());
                        }
                        if !frontmost_app().is_some_and(|(_, pid)| pid == target_pid) {
                            return Err("Không thể trả tiêu điểm về ứng dụng đích.".to_string());
                        }
                        if !is_accessibility_trusted() {
                            return Err("Chưa có quyền Accessibility để dán sticker.".to_string());
                        }
                        if is_secure_input_enabled() {
                            return Err(
                                "Đang ở ô nhập liệu bảo mật (Secure Input), không thể dán."
                                    .to_string(),
                            );
                        }
                        let dir = resolve_stickers_dir().ok_or_else(|| {
                            "Không tìm thấy thư mục tài nguyên sticker.".to_string()
                        })?;
                        let png_path = dir.join(format!("{sticker_id}.png"));
                        let png_bytes = std::fs::read(&png_path)
                            .map_err(|e| format!("Không đọc được tệp PNG sticker: {e}"))?;
                        if animated {
                            let gif_path = dir.join(format!("{sticker_id}.gif"));
                            let gif_bytes = std::fs::read(&gif_path)
                                .map_err(|e| format!("Không đọc được tệp GIF sticker: {e}"))?;
                            let gif_url = file_path_to_url_string(&gif_path)?;
                            let payload = StickerPasteData::Animated {
                                gif_bytes: &gif_bytes,
                                gif_file_url: &gif_url,
                                png_bytes: &png_bytes,
                            };
                            let deadline =
                                self.sticker_paste.paste_sticker(&payload, Instant::now())?;
                            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                        } else {
                            let payload = StickerPasteData::Static {
                                png_bytes: &png_bytes,
                            };
                            let deadline =
                                self.sticker_paste.paste_sticker(&payload, Instant::now())?;
                            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                        }
                        Ok(())
                    })();
                    let _ = reply.send(res);
                }
                AgentWakeup::IpcDismissPicker => {
                    if let Some((_, pid)) = self.picker_target {
                        if is_process_alive(pid) {
                            let _ = activate_app_pid(pid);
                        }
                    }
                }
                AgentWakeup::IpcSetEnabled { enabled, reply } => {
                    if enabled && self.disabled_by_timeout {
                        self.disabled_by_timeout = false;
                        self.try_start_tap();
                    }
                    self.cfg.enabled = enabled;
                    self.record_current_app_toggle(enabled);
                    self.apply_config(true);
                    let status = self.current_status(
                        is_accessibility_trusted(),
                        is_secure_input_enabled(),
                        !is_keyboard_layout_active(),
                    );
                    let _ = reply.send(Ok(status));
                }
            }
        }

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            #[cfg(target_os = "macos")]
            {
                let _ = self.sticker_paste.restore_if_due(Instant::now());
            }
            self.check_system_state();
            let now = Instant::now();
            #[cfg(target_os = "macos")]
            let next_wake = match self.sticker_paste.next_deadline() {
                Some(deadline) => deadline.min(now + Duration::from_secs(1)),
                None => now + Duration::from_secs(1),
            };
            #[cfg(not(target_os = "macos"))]
            let next_wake = now + Duration::from_secs(1);
            // Khi rảnh không thức dậy quá 1 lần mỗi giây
            event_loop.set_control_flow(ControlFlow::WaitUntil(next_wake));
        }
    }

    pub fn run() {
        // Hai agent cùng chạy sẽ xử lý mỗi phím hai lần.
        #[cfg(target_os = "windows")]
        let Some(_single_instance) = xone_os_windows::compat::acquire_single_instance() else {
            return;
        };
        #[cfg(unix)]
        if xone_ipc::default_socket_path().is_ok_and(|p| xone_ipc::unix::get_status(&p).is_ok()) {
            eprintln!("XONE Type đang chạy.");
            return;
        }

        #[cfg(target_os = "macos")]
        let event_loop = {
            let mut builder = EventLoop::<AgentWakeup>::with_user_event();
            builder.with_activation_policy(ActivationPolicy::Accessory);
            builder.build().expect("khởi tạo event loop macOS")
        };

        #[cfg(not(target_os = "macos"))]
        let event_loop = EventLoop::<AgentWakeup>::with_user_event()
            .build()
            .expect("khởi tạo event loop");

        let proxy = event_loop.create_proxy();
        let menu_proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
            let _ = menu_proxy.send_event(AgentWakeup::Menu(ev.id));
        }));

        let focus_proxy = proxy.clone();
        register_app_activation_observer(Box::new(move || {
            let _ = focus_proxy.send_event(AgentWakeup::FocusChanged);
        }));

        let input_proxy = proxy.clone();
        register_input_source_observer(Box::new(move || {
            let _ = input_proxy.send_event(AgentWakeup::InputSourceChanged);
        }));

        let (app_cfg, config_warning) = match xone_config::load_default() {
            Ok(status) => {
                let w = status.warning().map(str::to_string);
                (status.config().clone(), w)
            }
            Err(e) => (AppConfig::default(), Some(e.to_string())),
        };
        let cfg = app_cfg.to_engine_config();
        let snippets = app_cfg.snippets.clone();
        let word_exceptions = app_cfg.word_exceptions.clone();
        let app_states = app_cfg.app_states.clone();
        let toggle_shortcut = app_cfg.toggle_shortcut;
        let picker_shortcut = app_cfg.picker_shortcut;
        let esc_restore = app_cfg.esc_restore;
        let remember_app_state = app_cfg.remember_app_state;
        let autostart = app_cfg.autostart;

        let item_settings = MenuItem::new("Cài đặt…", true, None);
        let item_emoji_picker =
            MenuItem::new(super::picker_menu_label(picker_shortcut), true, None);
        let item_enabled = CheckMenuItem::new(
            super::enabled_menu_label(toggle_shortcut),
            true,
            cfg.enabled,
            None,
        );
        let item_telex = CheckMenuItem::new(
            "Kiểu gõ: Telex",
            true,
            cfg.method == InputMethod::Telex,
            None,
        );
        let item_vni =
            CheckMenuItem::new("Kiểu gõ: VNI", true, cfg.method == InputMethod::Vni, None);
        let item_modern = CheckMenuItem::new(
            "Quy tắc dấu: Mới (hoà, thuý)",
            true,
            cfg.tone_style == ToneStyle::Modern,
            None,
        );
        let item_trad = CheckMenuItem::new(
            "Quy tắc dấu: Cũ (hòa, thúy)",
            true,
            cfg.tone_style == ToneStyle::Traditional,
            None,
        );
        let item_permission = MenuItem::new("Quyền Accessibility: Đang kiểm tra...", true, None);
        let item_secure = MenuItem::new("Secure Input: Tắt", false, None);
        let item_input_source = MenuItem::new("Nguồn nhập: Bố cục bàn phím", false, None);
        let item_config_warning = MenuItem::new("Cấu hình: Hợp lệ", false, None);
        let item_quit = MenuItem::new("Thoát XONE Type", true, None);

        let menu = Menu::new();
        let _ = menu.append(&item_enabled);
        // Windows chưa có bảng emoji, cửa sổ Cài đặt (mốc C), quyền Trợ năng và Secure Input:
        // ẩn đi thay vì để nút bấm không chạy.
        #[cfg(target_os = "macos")]
        {
            let _ = menu.append(&item_emoji_picker);
            let _ = menu.append(&item_settings);
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_telex);
        let _ = menu.append(&item_vni);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_modern);
        let _ = menu.append(&item_trad);
        let _ = menu.append(&PredefinedMenuItem::separator());
        #[cfg(target_os = "macos")]
        {
            let _ = menu.append(&item_permission);
            let _ = menu.append(&item_secure);
        }
        let _ = menu.append(&item_input_source);
        let _ = menu.append(&item_config_warning);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_quit);

        let ids = AgentMenuIds {
            open_settings: item_settings.id().clone(),
            open_picker: item_emoji_picker.id().clone(),
            toggle_enabled: item_enabled.id().clone(),
            method_telex: item_telex.id().clone(),
            method_vni: item_vni.id().clone(),
            tone_modern: item_modern.id().clone(),
            tone_trad: item_trad.id().clone(),
            permission: item_permission.id().clone(),
            input_source: item_input_source.id().clone(),
            quit: item_quit.id().clone(),
        };

        let trusted = is_accessibility_trusted();
        let secure = is_secure_input_enabled();
        let external_ime = !is_keyboard_layout_active();
        let initial_icon = build_tray_icon(if trusted && !secure && !external_ime {
            if cfg.enabled {
                TrayBadge::Vietnamese
            } else {
                TrayBadge::English
            }
        } else {
            TrayBadge::Blocked
        })
        .ok();

        let mut tray_builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("XONE Type — Bộ gõ tiếng Việt");
        if let Some(ic) = initial_icon {
            tray_builder = tray_builder.with_icon(ic);
        }
        #[cfg(target_os = "macos")]
        {
            tray_builder = tray_builder.with_icon_as_template(true);
        }
        let tray = tray_builder.build().ok();

        #[cfg(unix)]
        let initial_status = AgentStatus {
            enabled: cfg.enabled,
            accessibility_trusted: trusted,
            secure_input: secure,
            external_ime,
            disabled_by_timeout: false,
            config_warning: config_warning.clone(),
            config_revision: 0,
            autostart_pending_approval: autostart_pending_approval(),
        };
        #[cfg(unix)]
        let ipc_hub = Arc::new(IpcHub::new(initial_status));
        #[cfg(unix)]
        let socket_cleanup_path = xone_ipc::default_socket_path()
            .ok()
            .and_then(|p| start_ipc_server(p, Arc::clone(&ipc_hub), proxy.clone()));

        let mut app = AgentApp {
            cfg,
            base_enabled: cfg.enabled,
            raw_entry: false,
            trypad_active: false,
            snippets,
            word_exceptions,
            app_states,
            toggle_shortcut,
            picker_shortcut,
            esc_restore,
            remember_app_state,
            autostart,
            config_warning,
            config_revision: 0,
            tap: None,
            tray,
            proxy,
            ids,
            item_enabled,
            item_emoji_picker,
            item_telex,
            item_vni,
            item_modern,
            item_trad,
            item_permission,
            item_secure,
            item_input_source,
            item_config_warning,
            last_app: String::new(),
            picker_spawned_at: None,
            last_external_target: frontmost_app().filter(|(id, _)| !is_own_app(id)),
            picker_target: None,
            last_trusted: trusted,
            last_secure: secure,
            last_external_ime: external_ime,
            disabled_by_timeout: false,
            #[cfg(unix)]
            ipc_hub,
            #[cfg(unix)]
            socket_cleanup_path,
            #[cfg(target_os = "macos")]
            sticker_paste: ClipboardRestoreController::new(MacOsPasteboardBackend),
        };

        app.sync_menu_and_icon(trusted, secure, external_ime);
        app.sync_autostart_from_system();
        app.try_start_tap();

        let _ = event_loop.run_app(&mut app);
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn enabled_menu_label(shortcut: xone_config::ToggleShortcut) -> &'static str {
    match shortcut {
        xone_config::ToggleShortcut::CtrlShift => "Bật tiếng Việt (⌃⇧)",
        xone_config::ToggleShortcut::DoubleShift => "Bật tiếng Việt (Nhấn đúp ⇧)",
        xone_config::ToggleShortcut::Disabled => "Bật tiếng Việt",
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn picker_spawn_allowed(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    last.is_none_or(|t| now.duration_since(t) >= std::time::Duration::from_secs(3))
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn picker_menu_label(shortcut: xone_config::PickerShortcut) -> &'static str {
    match shortcut {
        xone_config::PickerShortcut::CtrlAltE => "Bảng emoji và ký hiệu… (⌃⌥E)",
        xone_config::PickerShortcut::CtrlShiftE => "Bảng emoji và ký hiệu… (⌃⇧E)",
        xone_config::PickerShortcut::Disabled => "Bảng emoji và ký hiệu…",
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn record_app_state_entry(
    entries: &mut Vec<xone_config::AppStateConfig>,
    app_id: &str,
    enabled: bool,
) -> bool {
    let clean = app_id.trim();
    if clean.is_empty() || clean == "vn.xone.type" || clean == "vn.xone.type.settings" {
        return false;
    }
    if let Some(existing) = entries.iter_mut().find(|e| e.app_id == clean) {
        if existing.enabled == enabled {
            return false;
        }
        existing.enabled = enabled;
    } else {
        entries.insert(
            0,
            xone_config::AppStateConfig {
                app_id: clean.to_string(),
                enabled,
            },
        );
    }
    true
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SystemStateTransition {
    secure_changed: bool,
    external_ime_changed: bool,
    menu_needs_sync: bool,
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn evaluate_system_state(
    last_trusted: &mut bool,
    last_secure: &mut bool,
    last_external_ime: &mut bool,
    trusted: bool,
    secure: bool,
    external_ime: bool,
) -> SystemStateTransition {
    let trusted_changed = trusted != *last_trusted;
    let secure_changed = secure != *last_secure;
    let external_ime_changed = external_ime != *last_external_ime;
    *last_trusted = trusted;
    *last_secure = secure;
    *last_external_ime = external_ime;
    SystemStateTransition {
        secure_changed,
        external_ime_changed,
        menu_needs_sync: trusted_changed || secure_changed || external_ime_changed || !trusted,
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn main() {
    desktop::run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_input_and_external_ime_sync_menu_and_tap() {
        let mut last_trusted = true;
        let mut last_secure = false;
        let mut last_external_ime = false;

        let t1 = evaluate_system_state(
            &mut last_trusted,
            &mut last_secure,
            &mut last_external_ime,
            true,
            true,
            false,
        );
        assert_eq!(
            t1,
            SystemStateTransition {
                secure_changed: true,
                external_ime_changed: false,
                menu_needs_sync: true,
            }
        );
        assert!(last_secure);

        let t2 = evaluate_system_state(
            &mut last_trusted,
            &mut last_secure,
            &mut last_external_ime,
            true,
            true,
            true,
        );
        assert_eq!(
            t2,
            SystemStateTransition {
                secure_changed: false,
                external_ime_changed: true,
                menu_needs_sync: true,
            }
        );
        assert!(last_external_ime);

        let t3 = evaluate_system_state(
            &mut last_trusted,
            &mut last_secure,
            &mut last_external_ime,
            true,
            true,
            true,
        );
        assert_eq!(
            t3,
            SystemStateTransition {
                secure_changed: false,
                external_ime_changed: false,
                menu_needs_sync: false,
            }
        );
    }

    #[test]
    fn untrusted_always_keeps_menu_synced() {
        let mut last_trusted = false;
        let mut last_secure = false;
        let mut last_external_ime = false;
        let t = evaluate_system_state(
            &mut last_trusted,
            &mut last_secure,
            &mut last_external_ime,
            false,
            false,
            false,
        );
        assert_eq!(
            t,
            SystemStateTransition {
                secure_changed: false,
                external_ime_changed: false,
                menu_needs_sync: true,
            }
        );
    }

    #[test]
    fn menu_label_matches_selected_shortcut() {
        assert_eq!(
            enabled_menu_label(xone_config::ToggleShortcut::CtrlShift),
            "Bật tiếng Việt (⌃⇧)"
        );
        assert_eq!(
            enabled_menu_label(xone_config::ToggleShortcut::DoubleShift),
            "Bật tiếng Việt (Nhấn đúp ⇧)"
        );
        assert_eq!(
            enabled_menu_label(xone_config::ToggleShortcut::Disabled),
            "Bật tiếng Việt"
        );
        assert_eq!(
            picker_menu_label(xone_config::PickerShortcut::CtrlAltE),
            "Bảng emoji và ký hiệu… (⌃⌥E)"
        );
        assert_eq!(
            picker_menu_label(xone_config::PickerShortcut::CtrlShiftE),
            "Bảng emoji và ký hiệu… (⌃⇧E)"
        );
        assert_eq!(
            picker_menu_label(xone_config::PickerShortcut::Disabled),
            "Bảng emoji và ký hiệu…"
        );
    }

    #[test]
    fn picker_process_is_not_spawned_twice_in_quick_succession() {
        let t = std::time::Instant::now();
        let s = std::time::Duration::from_secs;
        assert!(picker_spawn_allowed(None, t));
        assert!(!picker_spawn_allowed(Some(t), t + s(1)));
        assert!(picker_spawn_allowed(Some(t), t + s(3)));
    }

    #[test]
    fn record_app_state_ignores_self_and_updates_existing_app() {
        let mut entries = Vec::new();
        assert!(!record_app_state_entry(
            &mut entries,
            "vn.xone.type.settings",
            false
        ));
        assert!(record_app_state_entry(
            &mut entries,
            "com.apple.Notes",
            false
        ));
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].enabled);
        assert!(record_app_state_entry(
            &mut entries,
            "com.apple.Notes",
            true
        ));
        assert!(entries[0].enabled);
    }
}
