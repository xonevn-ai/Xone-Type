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
        input_source::{
            is_keyboard_layout_active, open_keyboard_settings, register_input_source_observer,
        },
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
    #[cfg(not(target_os = "macos"))]
    fn is_keyboard_layout_active() -> bool {
        true
    }
    #[cfg(not(target_os = "macos"))]
    fn open_keyboard_settings() {}
    #[cfg(not(target_os = "macos"))]
    fn register_input_source_observer(_cb: Box<dyn Fn() + Send + Sync>) {}

    #[derive(Debug, Clone)]
    pub enum AgentWakeup {
        Menu(MenuId),
        FocusChanged,
        InputSourceChanged,
        Tap(TapNotice),
    }

    struct AgentMenuIds {
        toggle_enabled: MenuId,
        method_telex: MenuId,
        method_vni: MenuId,
        tone_modern: MenuId,
        tone_trad: MenuId,
        permission: MenuId,
        input_source: MenuId,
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
        item_input_source: MenuItem,
        last_app: String,
        last_trusted: bool,
        last_secure: bool,
        last_external_ime: bool,
        disabled_by_timeout: bool,
    }

    impl AgentApp {
        fn sync_menu_and_icon(&mut self, trusted: bool, secure: bool, external_ime: bool) {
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
            self.item_input_source.set_text(if external_ime {
                "macOS đang dùng bộ gõ khác. Hãy chọn bàn phím ABC"
            } else {
                "Nguồn nhập: Bố cục bàn phím"
            });
            self.item_input_source.set_enabled(external_ime);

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
                tap.set_external_ime(!is_keyboard_layout_active());
                self.tap = Some(tap);
            }
        }

        fn apply_config(&mut self) {
            if let Some(tap) = &self.tap {
                tap.set_config(self.cfg);
            }
            let trusted = is_accessibility_trusted();
            let secure = is_secure_input_enabled();
            let external_ime = !is_keyboard_layout_active();
            self.sync_menu_and_icon(trusted, secure, external_ime);
        }

        fn check_system_state(&mut self) {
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

            if transition.menu_needs_sync {
                self.sync_menu_and_icon(trusted, secure, external_ime);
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
                        self.tap.take();
                        event_loop.exit();
                    } else if id == self.ids.toggle_enabled {
                        self.cfg.enabled = !self.cfg.enabled;
                        self.apply_config();
                    } else if id == self.ids.method_telex {
                        self.cfg.method = InputMethod::Telex;
                        self.apply_config();
                    } else if id == self.ids.method_vni {
                        self.cfg.method = InputMethod::Vni;
                        self.apply_config();
                    } else if id == self.ids.tone_modern {
                        self.cfg.tone_style = ToneStyle::Modern;
                        self.apply_config();
                    } else if id == self.ids.tone_trad {
                        self.cfg.tone_style = ToneStyle::Traditional;
                        self.apply_config();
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
                    if let Some(tap) = &self.tap {
                        if let Some(app_id) = frontmost_bundle_id() {
                            if app_id != self.last_app {
                                self.last_app = app_id.clone();
                                tap.set_current_app(app_id);
                            }
                        }
                    }
                }
                AgentWakeup::InputSourceChanged => {
                    self.check_system_state();
                }
                AgentWakeup::Tap(notice) => match notice {
                    TapNotice::ToggledEnabled(enabled) => {
                        self.cfg.enabled = enabled;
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

        let cfg = EngineConfig::default();

        let item_enabled = CheckMenuItem::new("Bật tiếng Việt (⌃⇧)", true, cfg.enabled, None);
        let item_telex = CheckMenuItem::new("Kiểu gõ: Telex", true, true, None);
        let item_vni = CheckMenuItem::new("Kiểu gõ: VNI", true, false, None);
        let item_modern = CheckMenuItem::new("Quy tắc dấu: Mới (hoà, thuý)", true, true, None);
        let item_trad = CheckMenuItem::new("Quy tắc dấu: Cũ (hòa, thúy)", true, false, None);
        let item_permission = MenuItem::new("Quyền Accessibility: Đang kiểm tra...", true, None);
        let item_secure = MenuItem::new("Secure Input: Tắt", false, None);
        let item_input_source = MenuItem::new("Nguồn nhập: Bố cục bàn phím", false, None);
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
        let _ = menu.append(&item_input_source);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&item_quit);

        let ids = AgentMenuIds {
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
            item_input_source,
            last_app: String::new(),
            last_trusted: trusted,
            last_secure: secure,
            last_external_ime: external_ime,
            disabled_by_timeout: false,
        };

        app.sync_menu_and_icon(trusted, secure, external_ime);
        app.try_start_tap();

        let _ = event_loop.run_app(&mut app);
    }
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
}
