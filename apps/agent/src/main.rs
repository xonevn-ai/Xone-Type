//! XONE Type Agent — Tiến trình nền menu bar macOS.

mod icon;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use xone_ime_core::{EngineConfig, InputMethod, ToneStyle};

#[cfg(target_os = "macos")]
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};

#[cfg(target_os = "macos")]
use xone_os_macos::{
    focus::frontmost_bundle_id,
    permission::{is_accessibility_trusted, open_accessibility_settings},
    secure::is_secure_input_enabled,
    tap::{MacOsTap, StatusSnapshot},
};

#[cfg(not(target_os = "macos"))]
use xone_os_macos::{MacOsTap, StatusSnapshot};

use crate::icon::{build_tray_icon, TrayBadge};

#[cfg(not(target_os = "macos"))]
fn is_accessibility_trusted() -> bool {
    false
}
#[cfg(not(target_os = "macos"))]
fn open_accessibility_settings() {}
#[cfg(not(target_os = "macos"))]
fn is_secure_input_enabled() -> bool {
    false
}
#[cfg(not(target_os = "macos"))]
fn frontmost_bundle_id() -> Option<String> {
    None
}

struct AgentMenuIds {
    toggle_enabled: MenuId,
    method_telex: MenuId,
    method_vni: MenuId,
    tone_modern: MenuId,
    tone_trad: MenuId,
    permission: MenuId,
    quit: MenuId,
}

struct AgentApp {
    cfg: EngineConfig,
    tap: Option<MacOsTap>,
    tray: Option<TrayIcon>,
    ids: AgentMenuIds,
    item_enabled: CheckMenuItem,
    item_telex: CheckMenuItem,
    item_vni: CheckMenuItem,
    item_modern: CheckMenuItem,
    item_trad: CheckMenuItem,
    item_permission: MenuItem,
    item_secure: MenuItem,
    status_rx: Arc<Mutex<Option<StatusSnapshot>>>,
    last_app: String,
    last_trusted: bool,
    last_poll: Instant,
}

impl AgentApp {
    fn sync_menu_and_icon(&mut self, trusted: bool, secure: bool) {
        self.item_enabled.set_checked(self.cfg.enabled);
        self.item_telex
            .set_checked(self.cfg.method == InputMethod::Telex);
        self.item_vni
            .set_checked(self.cfg.method == InputMethod::Vni);
        self.item_modern
            .set_checked(self.cfg.tone_style == ToneStyle::Modern);
        self.item_trad
            .set_checked(self.cfg.tone_style == ToneStyle::Traditional);

        self.item_permission.set_text(if trusted {
            "Quyền Accessibility: Đã cấp"
        } else {
            "Chưa có quyền Accessibility — Bấm để mở Cài đặt"
        });
        self.item_secure.set_text(if secure {
            "Secure Input: Đang bật (tạm dừng)"
        } else {
            "Secure Input: Tắt"
        });

        let badge = if !trusted || secure {
            TrayBadge::Blocked
        } else if self.cfg.enabled {
            TrayBadge::Vietnamese
        } else {
            TrayBadge::English
        };

        if let Some(tray) = &self.tray {
            if let Ok(ic) = build_tray_icon(badge) {
                let _ = tray.set_icon(Some(ic));
            }
            let title = if !trusted {
                "!"
            } else if secure {
                "🔒"
            } else if self.cfg.enabled {
                "V"
            } else {
                "E"
            };
            tray.set_title(Some(title));
        }
    }

    fn try_start_tap(&mut self) {
        if self.tap.is_some() || !is_accessibility_trusted() {
            return;
        }
        let status_slot = Arc::clone(&self.status_rx);
        let tap_res = MacOsTap::start(
            self.cfg,
            Box::new(move |snap| {
                if let Ok(mut guard) = status_slot.lock() {
                    *guard = Some(snap);
                }
            }),
        );
        if let Ok(tap) = tap_res {
            if let Some(app_id) = frontmost_bundle_id() {
                self.last_app = app_id.clone();
                tap.set_current_app(app_id);
            }
            self.tap = Some(tap);
        }
    }

    fn apply_config(&mut self) {
        if let Some(tap) = &self.tap {
            tap.set_config(self.cfg);
        }
        let trusted = is_accessibility_trusted();
        let secure = is_secure_input_enabled();
        self.sync_menu_and_icon(trusted, secure);
    }
}

impl ApplicationHandler for AgentApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(300),
        ));
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        _event: WindowEvent,
    ) {
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // 1. Xử lý menu events
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == self.ids.quit {
                self.tap.take();
                event_loop.exit();
                return;
            } else if ev.id == self.ids.toggle_enabled {
                self.cfg.enabled = !self.cfg.enabled;
                self.apply_config();
            } else if ev.id == self.ids.method_telex {
                self.cfg.method = InputMethod::Telex;
                self.apply_config();
            } else if ev.id == self.ids.method_vni {
                self.cfg.method = InputMethod::Vni;
                self.apply_config();
            } else if ev.id == self.ids.tone_modern {
                self.cfg.tone_style = ToneStyle::Modern;
                self.apply_config();
            } else if ev.id == self.ids.tone_trad {
                self.cfg.tone_style = ToneStyle::Traditional;
                self.apply_config();
            } else if ev.id == self.ids.permission && !is_accessibility_trusted() {
                open_accessibility_settings();
            }
        }

        // 2. Nhận cập nhật trạng thái từ tap (Ctrl+Shift hoặc Secure Input)
        let pending_snap = self
            .status_rx
            .try_lock()
            .ok()
            .and_then(|mut guard| guard.take());
        if let Some(snap) = pending_snap {
            self.cfg.enabled = snap.enabled;
            self.sync_menu_and_icon(snap.accessibility_trusted, snap.secure_input);
        }

        // 3. Kiểm tra định kỳ quyền Accessibility & ứng dụng đang dùng
        if self.last_poll.elapsed() >= Duration::from_millis(350) {
            self.last_poll = Instant::now();
            let trusted = is_accessibility_trusted();
            if trusted && self.tap.is_none() {
                self.try_start_tap();
            }
            if trusted != self.last_trusted {
                self.last_trusted = trusted;
                self.sync_menu_and_icon(trusted, is_secure_input_enabled());
            }
            if let Some(tap) = &self.tap {
                if let Some(app_id) = frontmost_bundle_id() {
                    if app_id != self.last_app {
                        self.last_app = app_id.clone();
                        tap.set_current_app(app_id);
                    }
                }
            }
        }

        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(250),
        ));
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    let event_loop = {
        let mut builder = EventLoop::builder();
        builder.with_activation_policy(ActivationPolicy::Accessory);
        builder.build().expect("khởi tạo event loop macOS")
    };

    #[cfg(not(target_os = "macos"))]
    let event_loop = EventLoop::new().expect("khởi tạo event loop");

    let cfg = EngineConfig::default();

    let item_enabled = CheckMenuItem::new("Bật tiếng Việt (⌃⇧)", true, cfg.enabled, None);
    let item_telex = CheckMenuItem::new("Kiểu gõ: Telex", true, true, None);
    let item_vni = CheckMenuItem::new("Kiểu gõ: VNI", true, false, None);
    let item_modern = CheckMenuItem::new("Quy tắc dấu: Mới (hoà, thuý)", true, true, None);
    let item_trad = CheckMenuItem::new("Quy tắc dấu: Cũ (hòa, thúy)", true, false, None);
    let item_permission = MenuItem::new("Quyền Accessibility: Đang kiểm tra...", true, None);
    let item_secure = MenuItem::new("Secure Input: Tắt", false, None);
    let item_quit = MenuItem::new("Thoát XONE Type", true, None);

    let menu = Menu::new();
    let _ = menu.append(&item_enabled);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&item_telex);
    let _ = menu.append(&item_vni);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&item_modern);
    let _ = menu.append(&item_trad);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&item_permission);
    let _ = menu.append(&item_secure);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&item_quit);

    let ids = AgentMenuIds {
        toggle_enabled: item_enabled.id().clone(),
        method_telex: item_telex.id().clone(),
        method_vni: item_vni.id().clone(),
        tone_modern: item_modern.id().clone(),
        tone_trad: item_trad.id().clone(),
        permission: item_permission.id().clone(),
        quit: item_quit.id().clone(),
    };

    let trusted = is_accessibility_trusted();
    let secure = is_secure_input_enabled();
    let initial_icon = build_tray_icon(if trusted {
        TrayBadge::Vietnamese
    } else {
        TrayBadge::Blocked
    })
    .ok();

    let mut tray_builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("XONE Type — Bộ gõ tiếng Việt")
        .with_title(if trusted { "V" } else { "!" });
    if let Some(ic) = initial_icon {
        tray_builder = tray_builder.with_icon(ic);
    }
    let tray = tray_builder.build().ok();

    let mut app = AgentApp {
        cfg,
        tap: None,
        tray,
        ids,
        item_enabled,
        item_telex,
        item_vni,
        item_modern,
        item_trad,
        item_permission,
        item_secure,
        status_rx: Arc::new(Mutex::new(None)),
        last_app: String::new(),
        last_trusted: trusted,
        last_poll: Instant::now(),
    };

    app.sync_menu_and_icon(trusted, secure);
    app.try_start_tap();

    let _ = event_loop.run_app(&mut app);
}
