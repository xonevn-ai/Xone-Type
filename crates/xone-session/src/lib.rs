//! Quản lý phiên gõ dùng chung cho mọi hệ điều hành (không gọi API OS).
//!
//! Kiểu chứa phím hoặc chuỗi đang gõ không triển khai `Debug`.

use xone_ime_core::{Engine, EngineConfig, Key};
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub cmd: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub enum SessionEvent {
    Char(char),
    Backspace,
    Boundary(char),
    Escape,
    Navigation,
    ShortcutModifiers,
    FlagsChanged(Modifiers),
    MouseDown,
    FocusChanged { app_id: String },
    SecureInputChanged(bool),
    ExternalImeChanged(bool),
}

#[derive(Clone, PartialEq, Eq)]
pub enum SessionAction {
    PassThrough,
    Replace {
        delete: u8,
        insert: Zeroizing<String>,
        consume: bool,
    },
    ToggledEnabled(bool),
}

const TERMINAL_OR_EDITOR_IDS: &[&str] = &[
    "com.apple.Terminal",
    "com.googlecode.iterm2",
    "dev.warp.Warp-Stable",
    "io.alacritty",
    "net.kovidgoyal.kitty",
    "com.github.wez.wezterm",
    "com.microsoft.VSCode",
    "com.todesktop.230313mzl4w4u92",
    "org.vim.MacVim",
    "com.sublimetext.4",
    "com.sublimetext.3",
    "com.google.antigravity-ide",
    "com.google.antigravity",
    "com.apple.dt.Xcode",
    "com.mitchellh.ghostty",
    "dev.zed.Zed",
    "ai.opencode.desktop",
];

pub fn is_terminal_or_editor(app_id: &str) -> bool {
    if TERMINAL_OR_EDITOR_IDS.contains(&app_id) {
        return true;
    }
    app_id.starts_with("com.jetbrains.")
}

pub fn is_boundary_char(ch: char) -> bool {
    !ch.is_alphanumeric()
}

pub struct Session {
    cfg: EngineConfig,
    engine: Engine,
    current_app: String,
    secure_input: bool,
    external_ime: bool,
    ctrl_shift_armed: bool,
    cleared_by_shortcut_or_mouse: bool,
}

impl Session {
    pub fn new(cfg: EngineConfig) -> Self {
        Self {
            cfg,
            engine: Engine::new(cfg),
            current_app: String::new(),
            secure_input: false,
            external_ime: false,
            ctrl_shift_armed: false,
            cleared_by_shortcut_or_mouse: false,
        }
    }

    pub fn config(&self) -> EngineConfig {
        self.cfg
    }

    pub fn set_config(&mut self, cfg: EngineConfig) {
        self.cfg = cfg;
        self.ctrl_shift_armed = false;
        self.cleared_by_shortcut_or_mouse = false;
        self.engine.set_config(cfg);
    }

    pub fn add_macro(&mut self, trigger: &str, expansion: &str) {
        self.engine.macros_mut().insert(trigger, expansion);
    }

    pub fn replace_macros<I, K, V>(&mut self, items: I)
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        let table = self.engine.macros_mut();
        table.clear();
        for (trigger, expansion) in items {
            table.insert(trigger, expansion);
        }
    }

    pub fn is_secure_input(&self) -> bool {
        self.secure_input
    }

    pub fn reset(&mut self) {
        self.ctrl_shift_armed = false;
        self.cleared_by_shortcut_or_mouse = false;
        self.engine.reset();
    }

    pub fn handle(&mut self, event: SessionEvent) -> SessionAction {
        match event {
            SessionEvent::FlagsChanged(mods) => {
                if mods.alt || mods.cmd {
                    self.ctrl_shift_armed = false;
                    return SessionAction::PassThrough;
                }
                if mods.ctrl && mods.shift {
                    self.ctrl_shift_armed = true;
                    return SessionAction::PassThrough;
                }
                if self.ctrl_shift_armed && !mods.ctrl && !mods.shift {
                    self.ctrl_shift_armed = false;
                    self.cfg.enabled = !self.cfg.enabled;
                    self.engine.set_config(self.cfg);
                    return SessionAction::ToggledEnabled(self.cfg.enabled);
                }
                SessionAction::PassThrough
            }
            SessionEvent::SecureInputChanged(active) => {
                self.secure_input = active;
                self.ctrl_shift_armed = false;
                if active {
                    self.engine.reset();
                }
                SessionAction::PassThrough
            }
            SessionEvent::ExternalImeChanged(active) => {
                self.external_ime = active;
                self.ctrl_shift_armed = false;
                if active {
                    self.engine.reset();
                }
                SessionAction::PassThrough
            }
            SessionEvent::FocusChanged { app_id } => {
                self.ctrl_shift_armed = false;
                let keep_new_word = self.cleared_by_shortcut_or_mouse;
                self.cleared_by_shortcut_or_mouse = false;
                self.current_app = app_id;
                if !keep_new_word {
                    self.engine.reset();
                }
                SessionAction::PassThrough
            }
            SessionEvent::MouseDown | SessionEvent::ShortcutModifiers => {
                self.ctrl_shift_armed = false;
                self.cleared_by_shortcut_or_mouse = true;
                self.engine.reset();
                SessionAction::PassThrough
            }
            SessionEvent::Navigation => {
                self.ctrl_shift_armed = false;
                self.cleared_by_shortcut_or_mouse = false;
                self.engine.reset();
                SessionAction::PassThrough
            }
            SessionEvent::Escape => {
                self.ctrl_shift_armed = false;
                if self.secure_input
                    || self.external_ime
                    || !self.cfg.enabled
                    || is_terminal_or_editor(&self.current_app)
                {
                    self.engine.reset();
                    return SessionAction::PassThrough;
                }
                let ed = self.engine.press(Key::Restore);
                if ed.consume {
                    SessionAction::Replace {
                        delete: ed.delete,
                        insert: Zeroizing::new(ed.insert.to_string()),
                        consume: true,
                    }
                } else {
                    self.engine.reset();
                    SessionAction::PassThrough
                }
            }
            SessionEvent::Backspace => {
                self.ctrl_shift_armed = false;
                if self.secure_input || self.external_ime || !self.cfg.enabled {
                    return SessionAction::PassThrough;
                }
                let ed = self.engine.press(Key::Backspace);
                if ed.delete == 0 && ed.insert.is_empty() && !ed.consume {
                    SessionAction::PassThrough
                } else {
                    SessionAction::Replace {
                        delete: ed.delete,
                        insert: Zeroizing::new(ed.insert.to_string()),
                        consume: ed.consume,
                    }
                }
            }
            SessionEvent::Boundary(ch) => {
                self.ctrl_shift_armed = false;
                if self.secure_input || self.external_ime || !self.cfg.enabled {
                    return SessionAction::PassThrough;
                }
                let ed = self.engine.press(Key::Boundary(ch));
                if ed.delete == 0 && ed.insert.is_empty() && !ed.consume {
                    SessionAction::PassThrough
                } else {
                    SessionAction::Replace {
                        delete: ed.delete,
                        insert: Zeroizing::new(ed.insert.to_string()),
                        consume: ed.consume,
                    }
                }
            }
            SessionEvent::Char(ch) => {
                self.ctrl_shift_armed = false;
                if self.secure_input || self.external_ime || !self.cfg.enabled {
                    return SessionAction::PassThrough;
                }
                let ed = self.engine.press(Key::Char(ch));
                if ed.delete == 0 && ed.insert.is_empty() && !ed.consume {
                    SessionAction::PassThrough
                } else {
                    SessionAction::Replace {
                        delete: ed.delete,
                        insert: Zeroizing::new(ed.insert.to_string()),
                        consume: ed.consume,
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_action(screen: &mut String, action: SessionAction, fallback_ch: Option<char>) {
        match action {
            SessionAction::PassThrough => {
                if let Some(c) = fallback_ch {
                    screen.push(c);
                }
            }
            SessionAction::Replace {
                delete,
                insert,
                consume,
            } => {
                for _ in 0..delete {
                    screen.pop();
                }
                screen.push_str(&insert);
                if !consume {
                    if let Some(c) = fallback_ch {
                        screen.push(c);
                    }
                }
            }
            SessionAction::ToggledEnabled(_) => {}
        }
    }

    #[test]
    fn boundary_fixes_word_and_passes_original_key() {
        let mut s = Session::new(EngineConfig::default());
        let mut screen = String::new();
        for ch in ['r', 'u', 's', 't'] {
            let act = s.handle(SessionEvent::Char(ch));
            apply_action(&mut screen, act, Some(ch));
        }
        assert_eq!(screen, "rút");

        // Chuyển sang "test " (tiếng Anh thắng lúc Boundary -> delete 2, insert "est", consume=false)
        let mut s2 = Session::new(EngineConfig::default());
        let mut scr2 = String::new();
        for ch in ['t', 'e', 's', 't'] {
            let act = s2.handle(SessionEvent::Char(ch));
            apply_action(&mut scr2, act, Some(ch));
        }
        assert_eq!(scr2, "tét");
        let act = s2.handle(SessionEvent::Boundary(' '));
        assert!(matches!(
            act,
            SessionAction::Replace {
                delete: 2,
                consume: false,
                ..
            }
        ));
        apply_action(&mut scr2, act, Some(' '));
        assert_eq!(scr2, "test ");
    }

    #[test]
    fn ctrl_shift_press_and_release_toggles_only_when_clean() {
        let mut s = Session::new(EngineConfig::default());
        assert!(s.config().enabled);

        // Nhấn Ctrl+Shift rồi thả -> tắt
        s.handle(SessionEvent::FlagsChanged(Modifiers {
            ctrl: true,
            shift: false,
            ..Default::default()
        }));
        s.handle(SessionEvent::FlagsChanged(Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        }));
        let act = s.handle(SessionEvent::FlagsChanged(Modifiers::default()));
        assert!(matches!(act, SessionAction::ToggledEnabled(false)));
        assert!(!s.config().enabled);

        // Nhấn Ctrl+Shift có phím 'a' xen giữa -> KHÔNG bật lại
        s.handle(SessionEvent::FlagsChanged(Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        }));
        s.handle(SessionEvent::Char('a'));
        let act2 = s.handle(SessionEvent::FlagsChanged(Modifiers::default()));
        assert!(matches!(act2, SessionAction::PassThrough));
        assert!(!s.config().enabled);
    }

    #[test]
    fn escape_behavior_in_normal_app_vs_terminal() {
        // App thường: Esc hoàn nguyên khi đã biến đổi
        let mut s = Session::new(EngineConfig::default());
        s.handle(SessionEvent::FocusChanged {
            app_id: "com.apple.TextEdit".into(),
        });
        for ch in ['v', 'i', 'e', 'e', 't', 'j'] {
            s.handle(SessionEvent::Char(ch));
        }
        let act = s.handle(SessionEvent::Escape);
        assert!(matches!(act, SessionAction::Replace { consume: true, .. }));

        // Esc khi từ chưa biến đổi -> PassThrough
        s.handle(SessionEvent::Boundary(' '));
        for ch in ['b', 'a', 'n'] {
            s.handle(SessionEvent::Char(ch));
        }
        let act2 = s.handle(SessionEvent::Escape);
        assert!(matches!(act2, SessionAction::PassThrough));

        // Terminal / VS Code: Esc luôn PassThrough và xoá bộ đệm
        for app in [
            "com.apple.Terminal",
            "com.googlecode.iterm2",
            "com.microsoft.VSCode",
            "com.jetbrains.intellij",
            "com.google.antigravity-ide",
            "com.google.antigravity",
            "com.apple.dt.Xcode",
            "com.mitchellh.ghostty",
            "dev.zed.Zed",
            "ai.opencode.desktop",
        ] {
            s.handle(SessionEvent::FocusChanged { app_id: app.into() });
            for ch in ['v', 'i', 'e', 'e', 't', 'j'] {
                s.handle(SessionEvent::Char(ch));
            }
            let act_term = s.handle(SessionEvent::Escape);
            assert!(matches!(act_term, SessionAction::PassThrough), "{app}");
        }
    }

    #[test]
    fn late_focus_changed_after_shortcut_or_mouse_does_not_clear_new_word() {
        let mut s = Session::new(EngineConfig::default());
        let mut screen = String::new();

        for ch in ['t', 'i'] {
            let act = s.handle(SessionEvent::Char(ch));
            apply_action(&mut screen, act, Some(ch));
        }
        s.handle(SessionEvent::ShortcutModifiers);
        screen.clear();

        for ch in ['t', 'i', 'e'] {
            let act = s.handle(SessionEvent::Char(ch));
            apply_action(&mut screen, act, Some(ch));
        }
        s.handle(SessionEvent::FocusChanged {
            app_id: "com.apple.dt.Xcode".into(),
        });
        for ch in ['e', 'n', 'g', 's'] {
            let act = s.handle(SessionEvent::Char(ch));
            apply_action(&mut screen, act, Some(ch));
        }
        assert_eq!(screen, "tiếng");

        let act_esc = s.handle(SessionEvent::Escape);
        assert!(matches!(act_esc, SessionAction::PassThrough));
    }

    #[test]
    fn navigation_mouse_shortcut_and_secure_input_clear_buffer() {
        let mut s = Session::new(EngineConfig::default());
        for ev in [
            SessionEvent::Navigation,
            SessionEvent::MouseDown,
            SessionEvent::ShortcutModifiers,
            SessionEvent::FocusChanged {
                app_id: "com.apple.Notes".into(),
            },
        ] {
            s.handle(SessionEvent::Char('v'));
            s.handle(SessionEvent::Char('i'));
            assert!(matches!(s.handle(ev), SessionAction::PassThrough));
            // Sau khi reset, gõ 'e' không biến thành gì
            assert!(matches!(
                s.handle(SessionEvent::Char('e')),
                SessionAction::PassThrough
            ));
        }

        s.handle(SessionEvent::SecureInputChanged(true));
        assert!(s.is_secure_input());
        assert!(matches!(
            s.handle(SessionEvent::Char('a')),
            SessionAction::PassThrough
        ));
        assert!(matches!(
            s.handle(SessionEvent::Char('a')),
            SessionAction::PassThrough
        ));
        s.handle(SessionEvent::SecureInputChanged(false));
        assert!(!s.is_secure_input());
    }

    #[test]
    fn khas_produces_kha_acute() {
        let mut s = Session::new(EngineConfig::default());
        assert!(matches!(
            s.handle(SessionEvent::Char('K')),
            SessionAction::PassThrough
        ));
        assert!(matches!(
            s.handle(SessionEvent::Char('h')),
            SessionAction::PassThrough
        ));
        assert!(matches!(
            s.handle(SessionEvent::Char('a')),
            SessionAction::PassThrough
        ));
        match s.handle(SessionEvent::Char('s')) {
            SessionAction::Replace {
                delete,
                insert,
                consume,
            } => {
                assert_eq!(delete, 1);
                assert_eq!(&*insert, "á");
                assert!(consume);
            }
            _ => panic!("expected Replace"),
        }
        assert!(matches!(
            s.handle(SessionEvent::Boundary(' ')),
            SessionAction::PassThrough
        ));
    }

    #[test]
    fn hoac_variants_in_telex() {
        for raw in ["hoawcj", "hoacwj", "hoawjc", "hoacjw", "hoajwc", "hoajcw"] {
            let mut s = Session::new(EngineConfig::default());
            let mut screen = String::new();
            for ch in raw.chars() {
                match s.handle(SessionEvent::Char(ch)) {
                    SessionAction::PassThrough => screen.push(ch),
                    SessionAction::Replace {
                        delete,
                        insert,
                        consume,
                    } => {
                        for _ in 0..delete {
                            screen.pop();
                        }
                        screen.push_str(&insert);
                        if !consume {
                            screen.push(ch);
                        }
                    }
                    SessionAction::ToggledEnabled(_) => {}
                }
            }
            if let SessionAction::Replace {
                delete,
                insert,
                consume,
            } = s.handle(SessionEvent::Boundary(' '))
            {
                for _ in 0..delete {
                    screen.pop();
                }
                screen.push_str(&insert);
                if !consume {
                    screen.push(' ');
                }
            } else {
                screen.push(' ');
            }
            assert_eq!(screen, "hoặc ", "raw={raw}");
        }
    }

    #[test]
    fn external_ime_pauses_and_clears_buffer() {
        let mut s = Session::new(EngineConfig::default());
        assert!(matches!(
            s.handle(SessionEvent::Char('a')),
            SessionAction::PassThrough
        ));
        s.handle(SessionEvent::ExternalImeChanged(true));
        // Đã xoá bộ đệm nên 'a' thứ hai không ghép thành 'â'
        assert!(matches!(
            s.handle(SessionEvent::Char('a')),
            SessionAction::PassThrough
        ));
        s.handle(SessionEvent::ExternalImeChanged(false));
        assert!(matches!(
            s.handle(SessionEvent::Char('a')),
            SessionAction::PassThrough
        ));
        assert!(matches!(
            s.handle(SessionEvent::Char('a')),
            SessionAction::Replace { .. }
        ));
    }

    #[test]
    fn replace_macros_adds_updates_disables_and_removes() {
        let mut s = Session::new(EngineConfig::default());
        let type_word = |sess: &mut Session, w: &str| -> String {
            let mut out = String::new();
            for ch in w.chars() {
                match sess.handle(SessionEvent::Char(ch)) {
                    SessionAction::PassThrough => out.push(ch),
                    SessionAction::Replace {
                        delete,
                        insert,
                        consume,
                    } => {
                        for _ in 0..delete {
                            out.pop();
                        }
                        out.push_str(&insert);
                        if !consume {
                            out.push(ch);
                        }
                    }
                    SessionAction::ToggledEnabled(_) => {}
                }
            }
            match sess.handle(SessionEvent::Boundary(' ')) {
                SessionAction::PassThrough => out.push(' '),
                SessionAction::Replace {
                    delete,
                    insert,
                    consume,
                } => {
                    for _ in 0..delete {
                        out.pop();
                    }
                    out.push_str(&insert);
                    if !consume {
                        out.push(' ');
                    }
                }
                SessionAction::ToggledEnabled(_) => {}
            }
            out
        };

        // Thêm
        s.replace_macros([("xone", "XONE Media")]);
        assert_eq!(type_word(&mut s, "xone"), "XONE Media ");

        // Sửa
        s.replace_macros([("xone", "XONE Type")]);
        assert_eq!(type_word(&mut s, "xone"), "XONE Type ");

        // Tắt / xoá
        s.replace_macros(Vec::<(String, String)>::new());
        assert_eq!(type_word(&mut s, "xone"), "xone ");
    }
}
