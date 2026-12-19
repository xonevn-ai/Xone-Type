//! Quản lý phiên gõ dùng chung cho mọi hệ điều hành (không gọi API OS).
//!
//! Kiểu chứa phím hoặc chuỗi đang gõ không triển khai `Debug`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use xone_ime_core::{Engine, EngineConfig, Key, Winner};
use zeroize::Zeroizing;

const DOUBLE_SHIFT_WINDOW: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ToggleShortcut {
    #[default]
    CtrlShift,
    DoubleShift,
    Disabled,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerShortcut {
    #[default]
    CtrlAltE,
    CtrlShiftE,
    Disabled,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SessionOptions {
    pub toggle_shortcut: ToggleShortcut,
    pub picker_shortcut: PickerShortcut,
    pub esc_restore: bool,
    pub remember_app_state: bool,
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            toggle_shortcut: ToggleShortcut::CtrlShift,
            picker_shortcut: PickerShortcut::CtrlAltE,
            esc_restore: true,
            remember_app_state: false,
        }
    }
}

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
    ComboKey { mods: Modifiers, key: char },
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
    OpenEmojiPicker,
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

/// Windows: mã ứng dụng là tên tệp chạy chữ thường (`xone-os-windows`).
const WINDOWS_TERMINAL_OR_EDITOR_EXES: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "conhost.exe",
    "openconsole.exe",
    "windowsterminal.exe",
    "wezterm-gui.exe",
    "alacritty.exe",
    "code.exe",
    "code - insiders.exe",
    "cursor.exe",
    "antigravity.exe",
    "windsurf.exe",
    "zed.exe",
    "sublime_text.exe",
    "gvim.exe",
    "devenv.exe",
    "idea64.exe",
    "pycharm64.exe",
    "webstorm64.exe",
    "clion64.exe",
    "rider64.exe",
    "goland64.exe",
    "phpstorm64.exe",
    "rubymine64.exe",
    "datagrip64.exe",
    "studio64.exe",
];

pub fn is_terminal_or_editor(app_id: &str) -> bool {
    if TERMINAL_OR_EDITOR_IDS.contains(&app_id) || WINDOWS_TERMINAL_OR_EDITOR_EXES.contains(&app_id)
    {
        return true;
    }
    app_id.starts_with("com.jetbrains.")
}

/// Cửa sổ Cài đặt và tiến trình nền của chính XONE Type.
pub fn is_own_app(app_id: &str) -> bool {
    matches!(app_id, "vn.xone.type" | "vn.xone.type.settings")
}

pub fn is_boundary_char(ch: char) -> bool {
    !ch.is_alphanumeric()
}

pub struct Session {
    cfg: EngineConfig,
    options: SessionOptions,
    engine: Engine,
    current_app: String,
    app_states: HashMap<String, bool>,
    /// Chế độ dùng cho ứng dụng chưa có trong `app_states`.
    base_enabled: bool,
    base_emoji_shortcodes: bool,
    secure_input: bool,
    external_ime: bool,
    raw_entry: bool,
    ctrl_shift_armed: bool,
    shift_tap_armed: bool,
    last_shift_tap: Option<Instant>,
    cleared_by_shortcut_or_mouse: bool,
}

impl Session {
    pub fn new(cfg: EngineConfig) -> Self {
        Self {
            cfg,
            options: SessionOptions::default(),
            engine: Engine::new(cfg),
            current_app: String::new(),
            app_states: HashMap::new(),
            base_enabled: cfg.enabled,
            base_emoji_shortcodes: cfg.enable_emoji_shortcodes,
            secure_input: false,
            external_ime: false,
            raw_entry: false,
            ctrl_shift_armed: false,
            shift_tap_armed: false,
            last_shift_tap: None,
            cleared_by_shortcut_or_mouse: false,
        }
    }

    pub fn config(&self) -> EngineConfig {
        self.cfg
    }

    pub fn set_config(&mut self, cfg: EngineConfig) {
        self.cfg = cfg;
        self.base_emoji_shortcodes = cfg.enable_emoji_shortcodes;
        self.ctrl_shift_armed = false;
        self.shift_tap_armed = false;
        self.last_shift_tap = None;
        self.cleared_by_shortcut_or_mouse = false;
        let mut effective = cfg;
        effective.enable_emoji_shortcodes =
            self.base_emoji_shortcodes && !is_terminal_or_editor(&self.current_app);
        self.engine.set_config(effective);
    }

    pub fn set_options(&mut self, options: SessionOptions) {
        self.options = options;
        self.ctrl_shift_armed = false;
        self.shift_tap_armed = false;
        self.last_shift_tap = None;
    }

    pub fn replace_word_overrides<I, S>(&mut self, items: I)
    where
        I: IntoIterator<Item = (S, Winner)>,
        S: AsRef<str>,
    {
        self.engine.replace_word_overrides(items);
    }

    pub fn replace_app_states(&mut self, app_states: HashMap<String, bool>, base_enabled: bool) {
        self.app_states = app_states;
        self.base_enabled = base_enabled;
    }

    /// Ô nhập cần nhận đúng phím thô; chỉ có tác dụng trong cửa sổ Cài đặt của XONE Type.
    pub fn set_raw_entry(&mut self, active: bool) {
        self.raw_entry = active;
        self.engine.reset();
    }

    fn paused(&self) -> bool {
        self.secure_input
            || self.external_ime
            || !self.cfg.enabled
            || (self.raw_entry && is_own_app(&self.current_app))
    }

    pub fn current_app(&self) -> &str {
        &self.current_app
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
        self.shift_tap_armed = false;
        self.last_shift_tap = None;
        self.cleared_by_shortcut_or_mouse = false;
        self.engine.reset();
    }

    pub fn handle(&mut self, event: SessionEvent) -> SessionAction {
        self.handle_at(event, Instant::now())
    }

    pub fn handle_at(&mut self, event: SessionEvent, now: Instant) -> SessionAction {
        if !matches!(event, SessionEvent::FlagsChanged(_)) {
            self.shift_tap_armed = false;
            self.last_shift_tap = None;
        }

        match event {
            SessionEvent::FlagsChanged(mods) => {
                match self.options.toggle_shortcut {
                    ToggleShortcut::CtrlShift => {
                        self.shift_tap_armed = false;
                        self.last_shift_tap = None;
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
                            return self.toggle_enabled();
                        }
                    }
                    ToggleShortcut::DoubleShift => {
                        self.ctrl_shift_armed = false;
                        if mods.ctrl || mods.alt || mods.cmd {
                            self.shift_tap_armed = false;
                            self.last_shift_tap = None;
                            return SessionAction::PassThrough;
                        }
                        if mods.shift {
                            self.shift_tap_armed = true;
                            return SessionAction::PassThrough;
                        }
                        if self.shift_tap_armed && !mods.shift {
                            self.shift_tap_armed = false;
                            if let Some(prev) = self.last_shift_tap {
                                if now.saturating_duration_since(prev) <= DOUBLE_SHIFT_WINDOW {
                                    self.last_shift_tap = None;
                                    return self.toggle_enabled();
                                }
                            }
                            self.last_shift_tap = Some(now);
                        }
                    }
                    ToggleShortcut::Disabled => {
                        self.ctrl_shift_armed = false;
                        self.shift_tap_armed = false;
                        self.last_shift_tap = None;
                    }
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

                let emoji_allowed =
                    self.base_emoji_shortcodes && !is_terminal_or_editor(&self.current_app);
                self.cfg.enable_emoji_shortcodes = emoji_allowed;
                self.engine.set_emoji_shortcodes_enabled(emoji_allowed);

                if self.options.remember_app_state {
                    let wanted = self
                        .app_states
                        .get(&self.current_app)
                        .copied()
                        .unwrap_or(self.base_enabled);
                    if wanted != self.cfg.enabled {
                        self.cfg.enabled = wanted;
                        self.engine.set_config(self.cfg);
                        return SessionAction::ToggledEnabled(wanted);
                    }
                }

                if !keep_new_word {
                    self.engine.reset();
                }
                SessionAction::PassThrough
            }
            SessionEvent::ComboKey { mods, key } => {
                self.ctrl_shift_armed = false;
                self.cleared_by_shortcut_or_mouse = true;
                self.engine.reset();
                if self.matches_picker_shortcut(mods, key) {
                    SessionAction::OpenEmojiPicker
                } else {
                    SessionAction::PassThrough
                }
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
                if !self.options.esc_restore
                    || self.paused()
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
                if self.paused() {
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
                if self.paused() {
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
                if self.paused() {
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

    fn toggle_enabled(&mut self) -> SessionAction {
        self.cfg.enabled = !self.cfg.enabled;
        self.engine.set_config(self.cfg);
        if self.options.remember_app_state
            && !self.current_app.is_empty()
            && !is_own_app(&self.current_app)
        {
            self.app_states
                .insert(self.current_app.clone(), self.cfg.enabled);
        } else {
            self.base_enabled = self.cfg.enabled;
        }
        SessionAction::ToggledEnabled(self.cfg.enabled)
    }

    fn matches_picker_shortcut(&self, mods: Modifiers, key: char) -> bool {
        if self.secure_input || self.external_ime {
            return false;
        }
        let lower = key.to_ascii_lowercase();
        match self.options.picker_shortcut {
            PickerShortcut::CtrlAltE => {
                mods.ctrl && mods.alt && !mods.cmd && !mods.shift && lower == 'e'
            }
            PickerShortcut::CtrlShiftE => {
                mods.ctrl && mods.shift && !mods.cmd && !mods.alt && lower == 'e'
            }
            PickerShortcut::Disabled => false,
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
            SessionAction::ToggledEnabled(_) | SessionAction::OpenEmojiPicker => {}
        }
    }

    #[test]
    fn windows_terminals_and_editors_are_recognised() {
        for id in [
            "cmd.exe",
            "powershell.exe",
            "windowsterminal.exe",
            "code.exe",
        ] {
            assert!(is_terminal_or_editor(id), "{id}");
        }
        assert!(!is_terminal_or_editor("notepad.exe"));
        assert!(!is_terminal_or_editor("chrome.exe"));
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
                    SessionAction::ToggledEnabled(_) | SessionAction::OpenEmojiPicker => {}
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
                    SessionAction::ToggledEnabled(_) | SessionAction::OpenEmojiPicker => {}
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
                SessionAction::ToggledEnabled(_) | SessionAction::OpenEmojiPicker => {}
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

    #[test]
    fn double_shift_toggles_only_without_intervening_keys() {
        let mut s = Session::new(EngineConfig::default());
        s.set_options(SessionOptions {
            toggle_shortcut: ToggleShortcut::DoubleShift,
            ..Default::default()
        });

        let shift_down = Modifiers {
            shift: true,
            ..Default::default()
        };
        let none = Modifiers::default();
        let t0 = Instant::now();

        // Gõ chữ hoa Shift+A rồi Shift+B không được kích hoạt
        s.handle_at(SessionEvent::FlagsChanged(shift_down), t0);
        s.handle_at(SessionEvent::Char('A'), t0 + Duration::from_millis(20));
        s.handle_at(
            SessionEvent::FlagsChanged(none),
            t0 + Duration::from_millis(40),
        );
        s.handle_at(
            SessionEvent::FlagsChanged(shift_down),
            t0 + Duration::from_millis(60),
        );
        s.handle_at(SessionEvent::Char('B'), t0 + Duration::from_millis(80));
        let act = s.handle_at(
            SessionEvent::FlagsChanged(none),
            t0 + Duration::from_millis(100),
        );
        assert!(matches!(act, SessionAction::PassThrough));
        assert!(s.config().enabled);

        // Nhấn đúp Shift sạch trong 400ms -> đảo V -> E
        let t1 = t0 + Duration::from_millis(500);
        assert!(matches!(
            s.handle_at(SessionEvent::FlagsChanged(shift_down), t1),
            SessionAction::PassThrough
        ));
        assert!(matches!(
            s.handle_at(
                SessionEvent::FlagsChanged(none),
                t1 + Duration::from_millis(40)
            ),
            SessionAction::PassThrough
        ));
        assert!(matches!(
            s.handle_at(
                SessionEvent::FlagsChanged(shift_down),
                t1 + Duration::from_millis(120)
            ),
            SessionAction::PassThrough
        ));
        let toggled = s.handle_at(
            SessionEvent::FlagsChanged(none),
            t1 + Duration::from_millis(160),
        );
        assert!(matches!(toggled, SessionAction::ToggledEnabled(false)));
        assert!(!s.config().enabled);
    }

    #[test]
    fn shortcut_disabled_never_toggles() {
        let mut s = Session::new(EngineConfig::default());
        s.set_options(SessionOptions {
            toggle_shortcut: ToggleShortcut::Disabled,
            ..Default::default()
        });
        let cs = Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        };
        s.handle(SessionEvent::FlagsChanged(cs));
        assert!(matches!(
            s.handle(SessionEvent::FlagsChanged(Modifiers::default())),
            SessionAction::PassThrough
        ));
        assert!(s.config().enabled);
    }

    #[test]
    fn esc_restore_off_passes_escape_through() {
        let mut s = Session::new(EngineConfig::default());
        s.set_options(SessionOptions {
            esc_restore: false,
            ..Default::default()
        });
        for ch in ['v', 'i', 'e', 'e', 't', 'j'] {
            s.handle(SessionEvent::Char(ch));
        }
        assert!(matches!(
            s.handle(SessionEvent::Escape),
            SessionAction::PassThrough
        ));
    }

    #[test]
    fn word_exceptions_preserve_raw_when_enabled_and_revert_when_removed() {
        let mut s = Session::new(EngineConfig::default());
        let type_word = |sess: &mut Session, w: &str| -> String {
            let mut screen = String::new();
            for ch in w.chars() {
                let act = sess.handle(SessionEvent::Char(ch));
                apply_action(&mut screen, act, Some(ch));
            }
            let act = sess.handle(SessionEvent::Boundary(' '));
            apply_action(&mut screen, act, Some(' '));
            screen
        };

        s.replace_word_overrides([("khas", Winner::English)]);
        assert_eq!(type_word(&mut s, "khas"), "khas ");

        s.replace_word_overrides(Vec::<(String, Winner)>::new());
        assert_eq!(type_word(&mut s, "khas"), "khá ");
    }

    #[test]
    fn per_app_state_restores_on_focus_change_when_enabled() {
        let mut s = Session::new(EngineConfig::default());
        s.set_options(SessionOptions {
            remember_app_state: true,
            ..Default::default()
        });
        let mut map = HashMap::new();
        map.insert("com.app.a".into(), false);
        map.insert("com.app.b".into(), true);
        s.replace_app_states(map, true);

        assert!(matches!(
            s.handle(SessionEvent::FocusChanged {
                app_id: "com.app.a".into()
            }),
            SessionAction::ToggledEnabled(false)
        ));
        assert!(!s.config().enabled);

        assert!(matches!(
            s.handle(SessionEvent::FocusChanged {
                app_id: "com.app.b".into()
            }),
            SessionAction::ToggledEnabled(true)
        ));
        assert!(s.config().enabled);
    }

    #[test]
    fn app_without_saved_state_uses_base_mode_instead_of_previous_app() {
        let mut s = Session::new(EngineConfig::default());
        s.set_options(SessionOptions {
            remember_app_state: true,
            ..Default::default()
        });
        s.replace_app_states(HashMap::new(), true);
        let focus = |s: &mut Session, id: &str| {
            s.handle(SessionEvent::FocusChanged { app_id: id.into() });
        };

        focus(&mut s, "com.app.chat");
        focus(&mut s, "com.app.code");
        s.handle(SessionEvent::FlagsChanged(Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        }));
        s.handle(SessionEvent::FlagsChanged(Modifiers::default()));
        assert!(!s.config().enabled);

        focus(&mut s, "com.app.chat");
        assert!(
            s.config().enabled,
            "ứng dụng chưa từng bật/tắt giữ chế độ chung"
        );
        focus(&mut s, "com.app.code");
        assert!(!s.config().enabled);
    }

    #[test]
    fn raw_entry_pauses_only_inside_own_settings_window() {
        let type_word = |s: &mut Session, w: &str| {
            let mut screen = String::new();
            for ch in w.chars() {
                let act = s.handle(SessionEvent::Char(ch));
                apply_action(&mut screen, act, Some(ch));
            }
            screen
        };
        let mut s = Session::new(EngineConfig::default());
        s.handle(SessionEvent::FocusChanged {
            app_id: "vn.xone.type.settings".into(),
        });
        assert_eq!(type_word(&mut s, "rust"), "rút");
        s.set_raw_entry(true);
        assert_eq!(type_word(&mut s, "rust"), "rust");

        s.handle(SessionEvent::FocusChanged {
            app_id: "com.app.chat".into(),
        });
        assert_eq!(type_word(&mut s, "khas"), "khá");
    }

    #[test]
    fn emoji_shortcodes_disabled_in_terminal_editor_secure_and_english_modes() {
        let type_seq = |s: &mut Session, text: &str| {
            let mut screen = String::new();
            for ch in text.chars() {
                let ev = if ch == ' ' || ch == ':' {
                    SessionEvent::Boundary(ch)
                } else {
                    SessionEvent::Char(ch)
                };
                let act = s.handle(ev);
                apply_action(&mut screen, act, Some(ch));
            }
            screen
        };

        let mut s = Session::new(EngineConfig::default());
        s.handle(SessionEvent::FocusChanged {
            app_id: "com.apple.Notes".into(),
        });
        assert_eq!(type_seq(&mut s, ":tim "), "❤️ ");

        // Terminal & trình soạn mã tắt :ten nhưng vẫn gõ tiếng Việt bình thường
        s.handle(SessionEvent::FocusChanged {
            app_id: "com.apple.Terminal".into(),
        });
        assert_eq!(type_seq(&mut s, ":tim "), ":tim ");
        assert_eq!(type_seq(&mut s, "tieengs "), "tiếng ");

        s.handle(SessionEvent::FocusChanged {
            app_id: "com.microsoft.VSCode".into(),
        });
        assert_eq!(type_seq(&mut s, ":lua "), ":lua ");

        // App bình thường bật lại; tắt khi Secure Input hoặc External IME hoặc chế độ Anh
        s.handle(SessionEvent::FocusChanged {
            app_id: "com.apple.Safari".into(),
        });
        s.handle(SessionEvent::SecureInputChanged(true));
        assert_eq!(type_seq(&mut s, ":tim "), ":tim ");
        s.handle(SessionEvent::SecureInputChanged(false));
        assert_eq!(type_seq(&mut s, ":tim "), "❤️ ");

        s.handle(SessionEvent::ExternalImeChanged(true));
        assert_eq!(type_seq(&mut s, ":tim "), ":tim ");
        s.handle(SessionEvent::ExternalImeChanged(false));

        let eng_off = EngineConfig {
            enabled: false,
            ..Default::default()
        };
        s.set_config(eng_off);
        assert_eq!(type_seq(&mut s, ":tim "), ":tim ");
    }

    #[test]
    fn picker_shortcut_triggers_open_action_without_changing_app_states() {
        let mut s = Session::new(EngineConfig::default());
        s.set_options(SessionOptions {
            remember_app_state: true,
            ..Default::default()
        });
        let mut map = HashMap::new();
        map.insert("com.apple.Notes".into(), false);
        s.replace_app_states(map, true);

        s.handle(SessionEvent::FocusChanged {
            app_id: "com.apple.Notes".into(),
        });
        assert!(!s.config().enabled);

        let act = s.handle(SessionEvent::ComboKey {
            mods: Modifiers {
                ctrl: true,
                alt: true,
                ..Default::default()
            },
            key: 'e',
        });
        assert!(matches!(act, SessionAction::OpenEmojiPicker));

        // Cửa sổ của XONE Type lấy focus rồi trả về Notes: chế độ E của Notes không bị mất
        s.handle(SessionEvent::FocusChanged {
            app_id: "vn.xone.type.settings".into(),
        });
        s.handle(SessionEvent::FocusChanged {
            app_id: "com.apple.Notes".into(),
        });
        assert!(!s.config().enabled);

        // Đổi sang CtrlShiftE hoặc Disabled
        s.set_options(SessionOptions {
            picker_shortcut: PickerShortcut::CtrlShiftE,
            ..Default::default()
        });
        assert!(matches!(
            s.handle(SessionEvent::ComboKey {
                mods: Modifiers {
                    ctrl: true,
                    alt: true,
                    ..Default::default()
                },
                key: 'e',
            }),
            SessionAction::PassThrough
        ));
        assert!(matches!(
            s.handle(SessionEvent::ComboKey {
                mods: Modifiers {
                    ctrl: true,
                    shift: true,
                    ..Default::default()
                },
                key: 'e',
            }),
            SessionAction::OpenEmojiPicker
        ));
    }
}
