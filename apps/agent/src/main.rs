//! XONE Type Agent — Tiến trình nền menu bar (macOS / Windows).
//! Trên Linux, bộ gõ dùng engine IBus (ADR-0003) nên không chạy tiến trình này.

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {
    println!("XONE Type trên Linux sử dụng engine IBus, không dùng xone-agent.");
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod icon;

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod desktop {
    use std::time::{Duration, Instant};

    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
    use tray_icon::{TrayIcon, TrayIconBuilder};
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
    use xone_ime_core::{EngineConfig, InputMethod, ToneStyle};

    #[cfg(target_os = "macos")]
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};

    #[cfg(target_os = "macos")]
    use xone_os_macos::{
        focus::{frontmost_bundle_id, register_app_activation_observer},
        permission::{is_accessibility_trusted, open_accessibility_settings},
        secure::is_secure_input_enabled,
        tap::{MacOsTap, TapNotice},
    };

    #[cfg(not(target_os = "macos"))]
    use xone_os_macos::{MacOsTap, TapNotice};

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
    #[cfg(not(target_os = "macos"))]
    fn register_app_activation_observer(_cb: Box<dyn Fn() + Send + Sync>) {}

    #[derive(Debug, Clone, Copy)]
    pub enum AgentWakeup {
        Menu,
        FocusChanged,
        Tap(TapNotice),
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
        proxy: EventLoopProxy<AgentWakeup>,
        ids: AgentMenuIds,
        item_enabled: CheckMenuItem,
        item_telex: CheckMenuItem,
        item_vni: CheckMenuItem,
        item_modern: CheckMenuItem,
        item_trad: CheckMenuItem,
        item_permission: MenuItem,
        item_secure: MenuItem,
        last_app: String,
        last_trusted: bool,
        last_secure: bool,
        disabled_by_timeout: bool,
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

            self.item_permission.set_text(if self.disabled_by_timeout {
                "Bộ gõ đã tự gỡ do quá giờ liên tiếp — Bấm để bật lại"
            } else if trusted {
                "Quyền Accessibility: Đã cấp"
            } else {
                "Chưa có quyền Accessibility — Bấm để mở Cài đặt"
            });
            self.item_secure.set_text(if secure {
                "Secure Input: Đang bật (tạm dừng)"
            } else {
                "Secure Input: Tắt"
            });

            let badge = if !trusted || secure || self.disabled_by_timeout {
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
                if let Some(app_id) = frontmost_bundle_id() {
                    self.last_app = app_id.clone();
                    tap.set_current_app(app_id);
                }
                tap.set_secure_input(is_secure_input_enabled());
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

        fn check_system_state(&mut self) {
            let trusted = is_accessibility_trusted();
            let secure = is_secure_input_enabled();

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
                trusted,
                secure,
            );

            if transition.secure_changed {
                if let Some(tap) = &self.tap {
                    tap.set_secure_input(secure);
                }
            }

            if transition.menu_needs_sync {
                self.sync_menu_and_icon(trusted, secure);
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
                AgentWakeup::Menu => {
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
                        } else if ev.id == self.ids.permission {
                            if self.disabled_by_timeout {
                                self.disabled_by_timeout = false;
                                self.try_start_tap();
                                self.sync_menu_and_icon(
                                    is_accessibility_trusted(),
                                    is_secure_input_enabled(),
                                );
                            } else if !is_accessibility_trusted() {
                                open_accessibility_settings();
                            }
                        }
                    }
                }
                AgentWakeup::FocusChanged => {
                    if let Some(tap) = &self.tap {
                        if let Some(app_id) = frontmost_bundle_id() {
                            if app_id != self.last_app {
                                self.last_app = app_id.clone();
                                tap.set_current_app(app_id);
                            }
                        }
                    }
                }
                AgentWakeup::Tap(notice) => match notice {
                    TapNotice::ToggledEnabled(enabled) => {
                        self.cfg.enabled = enabled;
                        self.sync_menu_and_icon(
                            is_accessibility_trusted(),
                            is_secure_input_enabled(),
                        );
                    }
                    TapNotice::DisabledByTimeout => {
                        self.disabled_by_timeout = true;
                        self.tap.take();
                        self.sync_menu_and_icon(
                            is_accessibility_trusted(),
                            is_secure_input_enabled(),
                        );
                    }
                },
            }
        }

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            self.check_system_state();
            // Khi rảnh không thức dậy quá 1 lần mỗi giây
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_secs(1),
            ));
        }
    }

    pub fn run() {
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
        MenuEvent::set_event_handler(Some(move |_| {
            let _ = menu_proxy.send_event(AgentWakeup::Menu);
        }));

        let focus_proxy = proxy.clone();
        register_app_activation_observer(Box::new(move || {
            let _ = focus_proxy.send_event(AgentWakeup::FocusChanged);
        }));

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
        let initial_icon = build_tray_icon(if trusted && !secure {
            TrayBadge::Vietnamese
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

        let mut app = AgentApp {
            cfg,
            tap: None,
            tray,
            proxy,
            ids,
            item_enabled,
            item_telex,
            item_vni,
            item_modern,
            item_trad,
            item_permission,
            item_secure,
            last_app: String::new(),
            last_trusted: trusted,
            last_secure: secure,
            disabled_by_timeout: false,
        };

        app.sync_menu_and_icon(trusted, secure);
        app.try_start_tap();

        let _ = event_loop.run_app(&mut app);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SystemStateTransition {
    secure_changed: bool,
    menu_needs_sync: bool,
}

fn evaluate_system_state(
    last_trusted: &mut bool,
    last_secure: &mut bool,
    trusted: bool,
    secure: bool,
) -> SystemStateTransition {
    let trusted_changed = trusted != *last_trusted;
    let secure_changed = secure != *last_secure;
    *last_trusted = trusted;
    *last_secure = secure;
    SystemStateTransition {
        secure_changed,
        menu_needs_sync: trusted_changed || secure_changed || !trusted,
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
    fn secure_input_change_syncs_menu_and_tap() {
        let mut last_trusted = true;
        let mut last_secure = false;

        let t1 = evaluate_system_state(&mut last_trusted, &mut last_secure, true, true);
        assert_eq!(
            t1,
            SystemStateTransition {
                secure_changed: true,
                menu_needs_sync: true,
            }
        );
        assert!(last_secure);

        let t2 = evaluate_system_state(&mut last_trusted, &mut last_secure, true, true);
        assert_eq!(
            t2,
            SystemStateTransition {
                secure_changed: false,
                menu_needs_sync: false,
            }
        );

        let t3 = evaluate_system_state(&mut last_trusted, &mut last_secure, true, false);
        assert_eq!(
            t3,
            SystemStateTransition {
                secure_changed: true,
                menu_needs_sync: true,
            }
        );
        assert!(!last_secure);
    }

    #[test]
    fn untrusted_always_keeps_menu_synced() {
        let mut last_trusted = false;
        let mut last_secure = false;
        let t = evaluate_system_state(&mut last_trusted, &mut last_secure, false, false);
        assert_eq!(
            t,
            SystemStateTransition {
                secure_changed: false,
                menu_needs_sync: true,
            }
        );
    }
}
