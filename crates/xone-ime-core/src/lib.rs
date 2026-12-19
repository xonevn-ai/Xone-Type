//! # xone-ime-core
//!
//! Lõi xử lý bộ gõ tiếng Việt đa nền tảng độ trễ siêu thấp (< 0.1ms/phím),
//! viết bằng Rust thuần không phụ thuộc hệ điều hành.
//!
//! Hỗ trợ:
//! - Kiểu gõ: **Telex**, **VNI**
//! - Quy tắc bỏ dấu: **Kiểu mới** (`oà`, `uý`) và **Kiểu cũ** (`òa`, `úy`)
//! - **Phonotactic Guard & English Auto-Restore:** Tự động nhận diện cụm phụ âm tiếng Anh
//!   (`wh`, `str`, `fl`, `br`...) và từ điển tiếng Anh phổ thông (`software`, `browser`, `windows`...)
//!   để không bỏ dấu nhầm.
//! - **Macro / Gõ tắt (`MacroTable`):** Mở rộng từ viết tắt khi gõ khoảng trắng / dấu câu.
//! - **Per-OS Shortcut & Per-App Policy:** Định nghĩa chuẩn cho macOS, Windows, Ubuntu Linux.
//! - Hoàn nguyên phím khi gõ lặp (`aa` -> `â`, `aaa` -> `aa`) & phím `Esc` (`restore_raw`).
//!
//! © 2026 XONE Media (https://xone.vn) — MIT License.

pub mod chars;
pub mod compose;
pub mod config;
pub mod engine;
pub mod syllable;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Hệ điều hành mục tiêu để ánh xạ bộ phím tắt mặc định không xung đột IDE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OsPlatform {
    MacOS,
    Windows,
    Linux,
}

/// Kiểu gõ tiếng Việt được hỗ trợ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum InputMethod {
    Telex,
    Vni,
}

/// Quy tắc đặt dấu thanh tiếng Việt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ToneStyle {
    /// Kiểu mới (chuẩn Bộ GD&ĐT): `hoà`, `thuý`, `khoẻ`.
    Modern,
    /// Kiểu cũ (truyền thống): `hòa`, `thúy`, `khỏe`.
    Traditional,
}

/// Thanh điệu tiếng Việt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    None = 0,
    Acute = 1,    // Sắc
    Grave = 2,    // Huyền
    Hook = 3,     // Hỏi
    Tilde = 4,    // Ngã
    DotBelow = 5, // Nặng
}

/// Bộ phím tắt mặc định theo từng hệ điều hành.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ShortcutProfile {
    pub toggle_ime: String,
    pub restore_raw: String,
    pub temporary_bypass_hold: String,
    pub open_settings: String,
}

impl ShortcutProfile {
    pub fn default_for(os: OsPlatform) -> Self {
        match os {
            OsPlatform::MacOS => Self {
                toggle_ime: "Ctrl+Space / Double-Shift".into(),
                restore_raw: "Esc".into(),
                temporary_bypass_hold: "RightOption".into(),
                open_settings: "Cmd+Comma".into(),
            },
            OsPlatform::Windows => Self {
                toggle_ime: "Ctrl+Shift / Alt+Z".into(),
                restore_raw: "Esc".into(),
                temporary_bypass_hold: "RightAlt".into(),
                open_settings: "Ctrl+Comma".into(),
            },
            OsPlatform::Linux => Self {
                toggle_ime: "Super+Space / Ctrl+Shift".into(),
                restore_raw: "Esc".into(),
                temporary_bypass_hold: "RightAlt".into(),
                open_settings: "Ctrl+Comma".into(),
            },
        }
    }
}

/// Cấu hình cho bộ xử lý âm tiết.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct EngineConfig {
    pub method: InputMethod,
    pub tone_style: ToneStyle,
    pub enabled: bool,
    /// Tự động phát hiện và khôi phục từ tiếng Anh (âm vị học + từ điển).
    pub auto_restore_english: bool,
    /// Cho phép gõ tắt phụ âm đầu: `f -> ph`, `j -> gi`, `w -> qu`.
    pub quick_consonant_start: bool,
    /// Bật bộ gõ tắt (Macro / Snippets).
    pub enable_macros: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            enabled: true,
            auto_restore_english: true,
            quick_consonant_start: false,
            enable_macros: true,
        }
    }
}

/// Bảng gõ tắt (Macro / Snippet Dictionary).
#[derive(Debug, Clone, Default)]
pub struct MacroTable {
    entries: HashMap<String, String>,
}

impl MacroTable {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn insert(&mut self, trigger: impl Into<String>, expansion: impl Into<String>) {
        self.entries
            .insert(trigger.into().to_lowercase(), expansion.into());
    }

    pub fn remove(&mut self, trigger: &str) -> Option<String> {
        self.entries.remove(&trigger.to_lowercase())
    }

    pub fn resolve(&self, word: &str) -> Option<&str> {
        self.entries.get(&word.to_lowercase()).map(|s| s.as_str())
    }
}

/// Kết quả trả về sau mỗi lần nhận phím.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessResult {
    /// Chuỗi tiếng Việt hiện tại của từ đang gõ.
    pub output: String,
    /// Cho biết phím vừa gõ có làm biến đổi chuỗi trước đó hay không.
    pub is_transformed: bool,
}

/// Danh sách từ tiếng Anh phổ thông / lập trình hay bị biến dạng khi gõ Telex.
const ENGLISH_BYPASS_WORDS: &[&str] = &[
    "about",
    "after",
    "again",
    "already",
    "always",
    "android",
    "another",
    "answer",
    "apple",
    "archive",
    "around",
    "author",
    "backup",
    "before",
    "better",
    "branch",
    "browser",
    "buffer",
    "build",
    "button",
    "cancel",
    "change",
    "channel",
    "check",
    "chrome",
    "class",
    "clean",
    "client",
    "close",
    "cloud",
    "cluster",
    "code",
    "color",
    "command",
    "commit",
    "common",
    "compare",
    "compile",
    "config",
    "confirm",
    "connect",
    "console",
    "content",
    "control",
    "convert",
    "copy",
    "core",
    "create",
    "cursor",
    "custom",
    "dark",
    "data",
    "debug",
    "default",
    "delete",
    "deploy",
    "design",
    "desktop",
    "detail",
    "device",
    "dialog",
    "docker",
    "domain",
    "double",
    "download",
    "draft",
    "drive",
    "editor",
    "email",
    "enable",
    "engine",
    "enter",
    "error",
    "event",
    "export",
    "extend",
    "feature",
    "field",
    "file",
    "filter",
    "final",
    "finder",
    "finish",
    "firefox",
    "first",
    "fix",
    "focus",
    "folder",
    "follow",
    "font",
    "footer",
    "format",
    "frame",
    "friend",
    "from",
    "front",
    "full",
    "function",
    "github",
    "global",
    "google",
    "group",
    "guide",
    "handle",
    "header",
    "height",
    "hello",
    "helper",
    "hidden",
    "history",
    "home",
    "host",
    "hover",
    "icon",
    "image",
    "import",
    "index",
    "input",
    "insert",
    "install",
    "issue",
    "item",
    "just",
    "kernel",
    "keyboard",
    "label",
    "laptop",
    "launch",
    "layer",
    "layout",
    "learn",
    "letter",
    "level",
    "library",
    "license",
    "light",
    "limit",
    "linux",
    "list",
    "local",
    "login",
    "logout",
    "macos",
    "macro",
    "mail",
    "main",
    "major",
    "manage",
    "manual",
    "master",
    "match",
    "media",
    "memory",
    "menu",
    "merge",
    "message",
    "method",
    "mobile",
    "modal",
    "model",
    "module",
    "monitor",
    "mouse",
    "music",
    "name",
    "native",
    "network",
    "never",
    "next",
    "node",
    "normal",
    "note",
    "notice",
    "number",
    "object",
    "office",
    "online",
    "open",
    "option",
    "order",
    "other",
    "output",
    "owner",
    "package",
    "page",
    "panel",
    "paper",
    "parent",
    "parse",
    "password",
    "patch",
    "path",
    "pause",
    "people",
    "percent",
    "perfect",
    "perform",
    "person",
    "phone",
    "photo",
    "pixel",
    "place",
    "plain",
    "plan",
    "platform",
    "play",
    "player",
    "plugin",
    "point",
    "policy",
    "popup",
    "port",
    "portal",
    "power",
    "preview",
    "price",
    "print",
    "private",
    "process",
    "product",
    "profile",
    "project",
    "prompt",
    "proper",
    "public",
    "publish",
    "push",
    "query",
    "queue",
    "quick",
    "quit",
    "quote",
    "radio",
    "random",
    "range",
    "react",
    "read",
    "ready",
    "reason",
    "record",
    "reduce",
    "refresh",
    "region",
    "release",
    "reload",
    "remote",
    "remove",
    "render",
    "repair",
    "repeat",
    "replace",
    "reply",
    "report",
    "request",
    "require",
    "reset",
    "resolve",
    "resource",
    "response",
    "restart",
    "restore",
    "result",
    "return",
    "review",
    "right",
    "route",
    "router",
    "rule",
    "run",
    "runner",
    "rust",
    "safari",
    "safe",
    "sample",
    "save",
    "scale",
    "scan",
    "scene",
    "schedule",
    "scheme",
    "screen",
    "script",
    "scroll",
    "search",
    "second",
    "secret",
    "section",
    "secure",
    "select",
    "send",
    "server",
    "service",
    "session",
    "setting",
    "setup",
    "share",
    "sheet",
    "shell",
    "shift",
    "short",
    "should",
    "show",
    "side",
    "sign",
    "signal",
    "simple",
    "single",
    "site",
    "size",
    "skill",
    "slack",
    "sleep",
    "slide",
    "small",
    "smart",
    "smooth",
    "snapshot",
    "snippet",
    "social",
    "socket",
    "software",
    "solid",
    "solution",
    "sound",
    "source",
    "space",
    "spec",
    "speed",
    "split",
    "spotlight",
    "square",
    "stack",
    "stage",
    "standard",
    "start",
    "state",
    "static",
    "status",
    "step",
    "stop",
    "storage",
    "store",
    "story",
    "stream",
    "street",
    "string",
    "stroke",
    "strong",
    "struct",
    "studio",
    "style",
    "submit",
    "suffix",
    "summary",
    "support",
    "surface",
    "switch",
    "symbol",
    "sync",
    "syntax",
    "system",
    "table",
    "target",
    "task",
    "tauri",
    "team",
    "tech",
    "template",
    "terminal",
    "test",
    "text",
    "thank",
    "thanks",
    "theme",
    "there",
    "these",
    "thing",
    "think",
    "this",
    "thread",
    "three",
    "through",
    "time",
    "timer",
    "title",
    "today",
    "toggle",
    "token",
    "tool",
    "toolbar",
    "topic",
    "total",
    "touch",
    "track",
    "tray",
    "tree",
    "trend",
    "trigger",
    "true",
    "trust",
    "type",
    "ubuntu",
    "under",
    "undo",
    "unit",
    "unless",
    "unlike",
    "unlock",
    "until",
    "update",
    "upgrade",
    "upload",
    "user",
    "using",
    "valid",
    "value",
    "vector",
    "verify",
    "version",
    "video",
    "view",
    "virtual",
    "visual",
    "voice",
    "volume",
    "vscode",
    "wait",
    "warning",
    "watch",
    "water",
    "wayland",
    "weather",
    "website",
    "week",
    "weight",
    "welcome",
    "what",
    "when",
    "where",
    "which",
    "while",
    "white",
    "whole",
    "widget",
    "width",
    "window",
    "windows",
    "without",
    "word",
    "work",
    "worker",
    "world",
    "would",
    "write",
    "wrong",
    "xcode",
    "xone",
    "year",
    "yellow",
    "your",
    "zero",
];

/// Các cụm phụ âm đầu tiếng Anh không tồn tại trong tiếng Việt chuẩn.
const ENGLISH_ONSET_CLUSTERS: &[&str] = &[
    "wh", "bl", "br", "cl", "cr", "dr", "fl", "fr", "gl", "gr", "pl", "pr", "sc", "sh", "sk", "sl",
    "sm", "sn", "sp", "st", "sw", "tw", "wr",
];

/// Bộ xử lý bộ gõ tiếng Việt theo từng từ (word-level state machine).
#[derive(Debug, Clone)]
pub struct VietnameseEngine {
    config: EngineConfig,
    macros: MacroTable,
    /// Chuỗi phím thô người dùng đã gõ cho từ hiện tại.
    raw_buffer: String,
    /// Chuỗi kết quả đã biến đổi hiện tại.
    composed: String,
    /// Cờ khóa biến đổi cho từ hiện tại (khi phát hiện từ tiếng Anh / `wh`...).
    bypass_current_word: bool,
}

impl Default for VietnameseEngine {
    fn default() -> Self {
        Self::new(EngineConfig::default())
    }
}

impl VietnameseEngine {
    /// Khởi tạo engine mới với cấu hình cho trước.
    pub fn new(config: EngineConfig) -> Self {
        Self {
            config,
            macros: MacroTable::new(),
            raw_buffer: String::with_capacity(32),
            composed: String::with_capacity(32),
            bypass_current_word: false,
        }
    }

    /// Truy cập bảng gõ tắt để thêm/xóa snippet.
    pub fn macros_mut(&mut self) -> &mut MacroTable {
        &mut self.macros
    }

    /// Cập nhật cấu hình engine.
    pub fn set_config(&mut self, config: EngineConfig) {
        self.config = config;
    }

    /// Lấy cấu hình hiện tại.
    pub fn config(&self) -> EngineConfig {
        self.config
    }

    /// Xóa bộ đệm từ hiện tại (khi nhấn Space, Enter, dấu câu hoặc di chuyển con trỏ).
    pub fn reset(&mut self) {
        self.raw_buffer.clear();
        self.composed.clear();
        self.bypass_current_word = false;
    }

    /// Khôi phục ngay từ đang gõ về chuỗi phím thô tiếng Anh (thao tác phím `Esc`).
    pub fn restore_raw(&mut self) -> ProcessResult {
        self.bypass_current_word = true;
        self.composed = self.raw_buffer.clone();
        ProcessResult {
            output: self.composed.clone(),
            is_transformed: true,
        }
    }

    /// Lấy chuỗi đang hiển thị hiện tại.
    pub fn current_word(&self) -> &str {
        &self.composed
    }

    /// Lấy chuỗi phím thô chưa biến đổi.
    pub fn raw_word(&self) -> &str {
        &self.raw_buffer
    }

    /// Xử lý phím Backspace: xóa ký tự cuối và tính lại trạng thái.
    pub fn backspace(&mut self) -> ProcessResult {
        if self.raw_buffer.is_empty() {
            return ProcessResult {
                output: String::new(),
                is_transformed: false,
            };
        }
        self.composed.pop();
        if self.composed.is_empty() {
            self.reset();
        } else {
            self.raw_buffer.pop();
        }
        ProcessResult {
            output: self.composed.clone(),
            is_transformed: true,
        }
    }

    /// Đẩy một ký tự mới vào bộ đệm và trả về từ tiếng Việt đã xử lý.
    pub fn push_char(&mut self, ch: char) -> ProcessResult {
        if !self.config.enabled {
            self.raw_buffer.push(ch);
            self.composed.push(ch);
            return ProcessResult {
                output: self.composed.clone(),
                is_transformed: false,
            };
        }

        // Nếu là ký tự ngắt từ (khoảng trắng, dấu câu) -> kiểm tra Macro & reset bộ đệm
        if !ch.is_alphanumeric() {
            let expanded = if self.config.enable_macros {
                self.macros
                    .resolve(&self.composed)
                    .or_else(|| self.macros.resolve(&self.raw_buffer))
                    .map(|s| s.to_string())
            } else {
                None
            };
            self.reset();
            return match expanded {
                Some(text) => ProcessResult {
                    output: format!("{}{}", text, ch),
                    is_transformed: true,
                },
                None => ProcessResult {
                    output: ch.to_string(),
                    is_transformed: false,
                },
            };
        }

        self.raw_buffer.push(ch);

        // Kiểm tra từ điển & âm vị học tiếng Anh (Auto-Restore)
        if self.config.auto_restore_english && !self.bypass_current_word {
            let raw_lower = self.raw_buffer.to_ascii_lowercase();
            if is_likely_english_word(&raw_lower) {
                self.bypass_current_word = true;
                let was_different =
                    self.composed != self.raw_buffer[..self.raw_buffer.len() - ch.len_utf8()];
                self.composed = self.raw_buffer.clone();
                return ProcessResult {
                    output: self.composed.clone(),
                    is_transformed: was_different,
                };
            }
        }

        if self.bypass_current_word {
            self.composed.push(ch);
            return ProcessResult {
                output: self.composed.clone(),
                is_transformed: false,
            };
        }

        let prev = self.composed.clone();
        let next = self.apply_key(&self.composed, ch);
        let is_transformed = next != format!("{}{}", prev, ch);
        self.composed = next;

        ProcessResult {
            output: self.composed.clone(),
            is_transformed,
        }
    }

    /// Xử lý gõ một chuỗi phím liên tiếp (hữu ích cho kiểm thử hoặc playground).
    pub fn process_str(&mut self, input: &str) -> String {
        self.reset();
        let mut out = String::new();
        for ch in input.chars() {
            if !ch.is_alphanumeric() {
                if self.config.enable_macros {
                    if let Some(expanded) = self
                        .macros
                        .resolve(&self.composed)
                        .or_else(|| self.macros.resolve(&self.raw_buffer))
                    {
                        out.push_str(expanded);
                        out.push(ch);
                        self.reset();
                        continue;
                    }
                }
                out.push_str(&self.composed);
                out.push(ch);
                self.reset();
            } else {
                self.push_char(ch);
            }
        }
        out.push_str(&self.composed);
        out
    }

    fn apply_key(&self, current: &str, ch: char) -> String {
        let lower = ch.to_ascii_lowercase();

        // Tốc ký phụ âm đầu (Quick Consonant Start)
        if current.is_empty() && self.config.quick_consonant_start {
            match lower {
                'f' => {
                    return if ch.is_uppercase() {
                        "Ph".into()
                    } else {
                        "ph".into()
                    }
                }
                'j' => {
                    return if ch.is_uppercase() {
                        "Gi".into()
                    } else {
                        "gi".into()
                    }
                }
                'w' => {
                    return if ch.is_uppercase() {
                        "Qu".into()
                    } else {
                        "qu".into()
                    }
                }
                _ => {}
            }
        }

        match self.config.method {
            InputMethod::Telex => self.apply_telex(current, ch, lower),
            InputMethod::Vni => self.apply_vni(current, ch, lower),
        }
    }

    fn apply_telex(&self, current: &str, ch: char, lower: char) -> String {
        if current.is_empty() {
            // Telex cho phép gõ `w` đứng đầu thành `ư` (sẽ tự hoàn nguyên nếu gõ tiếp `wh...`)
            if lower == 'w' {
                return if ch.is_uppercase() {
                    "Ư".into()
                } else {
                    "ư".into()
                };
            }
            return ch.to_string();
        }

        // 1. Kiểm tra dấu thanh (s, f, r, x, j, z)
        if let Some(tone) = telex_tone(lower) {
            if let Some(updated) = apply_tone_to_word(current, tone, self.config.tone_style, ch) {
                return updated;
            }
        }

        // 2. Kiểm tra `dd` -> `đ`
        if lower == 'd' {
            if let Some(updated) = toggle_d_stroke(current) {
                return updated;
            }
        }

        // 3. Kiểm tra `aa -> â`, `ee -> ê`, `oo -> ô`
        if matches!(lower, 'a' | 'e' | 'o') {
            if let Some(updated) = toggle_circumflex(current, lower) {
                return updated;
            }
        }

        // 4. Kiểm tra `w` -> `ă`, `ơ`, `ư`, `ươ`
        if lower == 'w' {
            if let Some(updated) = apply_telex_w(current, ch) {
                return updated;
            }
        }

        let mut out = current.to_string();
        out.push(ch);
        out
    }

    fn apply_vni(&self, current: &str, ch: char, lower: char) -> String {
        if current.is_empty() {
            return ch.to_string();
        }

        // 1. Dấu thanh 1..5, xóa dấu 0
        if let Some(tone) = vni_tone(lower) {
            if let Some(updated) = apply_tone_to_word(current, tone, self.config.tone_style, ch) {
                return updated;
            }
        }

        // 2. `6` -> mũ (â, ê, ô)
        if lower == '6' {
            for target in ['a', 'e', 'o'] {
                if let Some(updated) = toggle_circumflex(current, target) {
                    return updated;
                }
            }
        }

        // 3. `7` -> móc (ơ, ư, ươ)
        if lower == '7' {
            if let Some(updated) = apply_horn(current) {
                return updated;
            }
        }

        // 4. `8` -> trăng (ă)
        if lower == '8' {
            if let Some(updated) = toggle_breve(current) {
                return updated;
            }
        }

        // 5. `9` -> gạch ngang (đ)
        if lower == '9' {
            if let Some(updated) = toggle_d_stroke(current) {
                return updated;
            }
        }

        let mut out = current.to_string();
        out.push(ch);
        out
    }
}

fn is_likely_english_word(raw_lower: &str) -> bool {
    if ENGLISH_ONSET_CLUSTERS
        .iter()
        .any(|prefix| raw_lower.starts_with(prefix))
    {
        return true;
    }
    ENGLISH_BYPASS_WORDS.binary_search(&raw_lower).is_ok()
}

fn telex_tone(lower: char) -> Option<Tone> {
    match lower {
        'z' => Some(Tone::None),
        's' => Some(Tone::Acute),
        'f' => Some(Tone::Grave),
        'r' => Some(Tone::Hook),
        'x' => Some(Tone::Tilde),
        'j' => Some(Tone::DotBelow),
        _ => None,
    }
}

fn vni_tone(lower: char) -> Option<Tone> {
    match lower {
        '0' => Some(Tone::None),
        '1' => Some(Tone::Acute),
        '2' => Some(Tone::Grave),
        '3' => Some(Tone::Hook),
        '4' => Some(Tone::Tilde),
        '5' => Some(Tone::DotBelow),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VowelBase {
    A,
    ABreve,      // ă
    ACircumflex, // â
    E,
    ECircumflex, // ê
    I,
    O,
    OCircumflex, // ô
    OHorn,       // ơ
    U,
    UHorn, // ư
    Y,
}

#[derive(Debug, Clone, Copy)]
struct VowelInfo {
    base: VowelBase,
    tone: Tone,
    upper: bool,
}

fn decompose_vowel(ch: char) -> Option<VowelInfo> {
    let table: &[(VowelBase, [char; 6], [char; 6])] = &[
        (
            VowelBase::A,
            ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
            ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
        ),
        (
            VowelBase::ABreve,
            ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
            ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
        ),
        (
            VowelBase::ACircumflex,
            ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
            ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
        ),
        (
            VowelBase::E,
            ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
            ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
        ),
        (
            VowelBase::ECircumflex,
            ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
            ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
        ),
        (
            VowelBase::I,
            ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
            ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
        ),
        (
            VowelBase::O,
            ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
            ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
        ),
        (
            VowelBase::OCircumflex,
            ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
            ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
        ),
        (
            VowelBase::OHorn,
            ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
            ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
        ),
        (
            VowelBase::U,
            ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
            ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
        ),
        (
            VowelBase::UHorn,
            ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
            ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
        ),
        (
            VowelBase::Y,
            ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
            ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
        ),
    ];

    let tones = [
        Tone::None,
        Tone::Acute,
        Tone::Grave,
        Tone::Hook,
        Tone::Tilde,
        Tone::DotBelow,
    ];

    for (base, lowers, uppers) in table {
        for (idx, &t) in tones.iter().enumerate() {
            if lowers[idx] == ch {
                return Some(VowelInfo {
                    base: *base,
                    tone: t,
                    upper: false,
                });
            }
            if uppers[idx] == ch {
                return Some(VowelInfo {
                    base: *base,
                    tone: t,
                    upper: true,
                });
            }
        }
    }
    None
}

fn compose_vowel(info: VowelInfo) -> char {
    let row: ([char; 6], [char; 6]) = match info.base {
        VowelBase::A => (
            ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
            ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
        ),
        VowelBase::ABreve => (
            ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
            ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
        ),
        VowelBase::ACircumflex => (
            ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
            ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
        ),
        VowelBase::E => (
            ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
            ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
        ),
        VowelBase::ECircumflex => (
            ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
            ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
        ),
        VowelBase::I => (
            ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
            ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
        ),
        VowelBase::O => (
            ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
            ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
        ),
        VowelBase::OCircumflex => (
            ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
            ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
        ),
        VowelBase::OHorn => (
            ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
            ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
        ),
        VowelBase::U => (
            ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
            ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
        ),
        VowelBase::UHorn => (
            ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
            ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
        ),
        VowelBase::Y => (
            ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
            ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
        ),
    };
    let idx = info.tone as usize;
    if info.upper {
        row.1[idx]
    } else {
        row.0[idx]
    }
}

fn has_special_mark(base: VowelBase) -> bool {
    matches!(
        base,
        VowelBase::ABreve
            | VowelBase::ACircumflex
            | VowelBase::ECircumflex
            | VowelBase::OCircumflex
            | VowelBase::OHorn
            | VowelBase::UHorn
    )
}

fn apply_tone_to_word(word: &str, tone: Tone, style: ToneStyle, raw_key: char) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();
    let vowel_positions: Vec<(usize, VowelInfo)> = chars
        .iter()
        .enumerate()
        .filter_map(|(i, &c)| decompose_vowel(c).map(|v| (i, v)))
        .collect();

    if vowel_positions.is_empty() {
        return None;
    }

    // Xử lý âm đầu `qu` hoặc `gi` (nếu còn nguyên âm phía sau thì `u`/`i` thuộc âm đầu)
    let mut effective_vowels = vowel_positions.clone();
    if vowel_positions.len() >= 2 {
        let first_idx = vowel_positions[0].0;
        if first_idx > 0 {
            let prev_char = chars[first_idx - 1].to_ascii_lowercase();
            if (prev_char == 'q' && vowel_positions[0].1.base == VowelBase::U)
                || (prev_char == 'g' && vowel_positions[0].1.base == VowelBase::I)
            {
                effective_vowels.remove(0);
            }
        }
    }

    if effective_vowels.is_empty() {
        return None;
    }

    // Kiểm tra xem từ đã có đúng dấu thanh này chưa -> nếu gõ lặp, hoàn nguyên dấu + trả lại phím thô
    let existing_tone = effective_vowels
        .iter()
        .find(|(_, v)| v.tone != Tone::None)
        .map(|(_, v)| v.tone);

    if tone != Tone::None && existing_tone == Some(tone) {
        for (idx, mut info) in vowel_positions {
            info.tone = Tone::None;
            chars[idx] = compose_vowel(info);
        }
        chars.push(raw_key);
        return Some(chars.into_iter().collect());
    }

    // Xóa dấu cũ trước khi đặt dấu mới
    for &(idx, mut info) in &vowel_positions {
        info.tone = Tone::None;
        chars[idx] = compose_vowel(info);
    }

    if tone == Tone::None {
        return Some(chars.into_iter().collect());
    }

    // Chọn vị trí nguyên âm nhận dấu thanh
    let target_pos = choose_tone_target(&chars, &effective_vowels, style);
    let mut target_info = decompose_vowel(chars[target_pos])?;
    target_info.tone = tone;
    chars[target_pos] = compose_vowel(target_info);

    Some(chars.into_iter().collect())
}

fn choose_tone_target(chars: &[char], vowels: &[(usize, VowelInfo)], style: ToneStyle) -> usize {
    // Ưu tiên nguyên âm có dấu phụ (ă, â, ê, ô, ơ, ư); nếu có `ươ`, ưu tiên `ơ`
    let marked: Vec<(usize, VowelInfo)> = vowels
        .iter()
        .copied()
        .filter(|(_, v)| has_special_mark(v.base))
        .collect();

    if !marked.is_empty() {
        if marked.len() >= 2 {
            if let Some((idx, _)) = marked.iter().find(|(_, v)| v.base == VowelBase::OHorn) {
                return *idx;
            }
        }
        return marked[0].0;
    }

    if vowels.len() == 1 {
        return vowels[0].0;
    }

    if vowels.len() >= 3 {
        return vowels[1].0;
    }

    // Có đúng 2 nguyên âm không dấu phụ
    let (idx0, v0) = vowels[0];
    let (idx1, v1) = vowels[1];
    let has_coda = idx1 + 1 < chars.len();

    if has_coda {
        return idx1;
    }

    // Vần mở: xét các cặp oa, oe, uy
    let is_oa_oe_uy = matches!(
        (v0.base, v1.base),
        (VowelBase::O, VowelBase::A) | (VowelBase::O, VowelBase::E) | (VowelBase::U, VowelBase::Y)
    );

    if is_oa_oe_uy {
        match style {
            ToneStyle::Modern => idx1,
            ToneStyle::Traditional => idx0,
        }
    } else {
        idx0
    }
}

fn toggle_d_stroke(word: &str) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let first = chars[0];
    match first {
        'd' => {
            chars[0] = 'đ';
            Some(chars.into_iter().collect())
        }
        'D' => {
            chars[0] = 'Đ';
            Some(chars.into_iter().collect())
        }
        'đ' => {
            chars[0] = 'd';
            chars.push('d');
            Some(chars.into_iter().collect())
        }
        'Đ' => {
            chars[0] = 'D';
            chars.push('d');
            Some(chars.into_iter().collect())
        }
        _ => None,
    }
}

fn toggle_circumflex(word: &str, target: char) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();
    let (plain, circumflex) = match target {
        'a' => (VowelBase::A, VowelBase::ACircumflex),
        'e' => (VowelBase::E, VowelBase::ECircumflex),
        'o' => (VowelBase::O, VowelBase::OCircumflex),
        _ => return None,
    };

    for i in (0..chars.len()).rev() {
        if let Some(mut info) = decompose_vowel(chars[i]) {
            if info.base == plain {
                info.base = circumflex;
                chars[i] = compose_vowel(info);
                return Some(chars.into_iter().collect());
            } else if info.base == circumflex {
                info.base = plain;
                chars[i] = compose_vowel(info);
                chars.push(target);
                return Some(chars.into_iter().collect());
            }
        }
    }
    None
}

fn toggle_breve(word: &str) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();
    for i in (0..chars.len()).rev() {
        if let Some(mut info) = decompose_vowel(chars[i]) {
            if info.base == VowelBase::A {
                info.base = VowelBase::ABreve;
                chars[i] = compose_vowel(info);
                return Some(chars.into_iter().collect());
            } else if info.base == VowelBase::ABreve {
                info.base = VowelBase::A;
                chars[i] = compose_vowel(info);
                return Some(chars.into_iter().collect());
            }
        }
    }
    None
}

fn apply_horn(word: &str) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();

    // Kiểm tra cụm `uo` hoặc `uô` -> `ươ`
    for i in 0..chars.len().saturating_sub(1) {
        if let (Some(mut v1), Some(mut v2)) =
            (decompose_vowel(chars[i]), decompose_vowel(chars[i + 1]))
        {
            if v1.base == VowelBase::U && matches!(v2.base, VowelBase::O | VowelBase::OCircumflex) {
                v1.base = VowelBase::UHorn;
                v2.base = VowelBase::OHorn;
                chars[i] = compose_vowel(v1);
                chars[i + 1] = compose_vowel(v2);
                return Some(chars.into_iter().collect());
            }
        }
    }

    // Đơn lẻ: `o` -> `ơ`, `u` -> `ư`
    for i in (0..chars.len()).rev() {
        if let Some(mut info) = decompose_vowel(chars[i]) {
            match info.base {
                VowelBase::O => {
                    info.base = VowelBase::OHorn;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::U => {
                    info.base = VowelBase::UHorn;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                _ => {}
            }
        }
    }
    None
}

fn apply_telex_w(word: &str, raw_key: char) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();

    // 1. Cụm `uo` -> `ươ`
    for i in 0..chars.len().saturating_sub(1) {
        if let (Some(mut v1), Some(mut v2)) =
            (decompose_vowel(chars[i]), decompose_vowel(chars[i + 1]))
        {
            if v1.base == VowelBase::U && matches!(v2.base, VowelBase::O | VowelBase::OCircumflex) {
                v1.base = VowelBase::UHorn;
                v2.base = VowelBase::OHorn;
                chars[i] = compose_vowel(v1);
                chars[i + 1] = compose_vowel(v2);
                return Some(chars.into_iter().collect());
            }
        }
    }

    // 2. `a` -> `ă`, `o` -> `ơ`, `u` -> `ư` (hoặc hoàn nguyên nếu đã có móc/trăng)
    for i in (0..chars.len()).rev() {
        if let Some(mut info) = decompose_vowel(chars[i]) {
            match info.base {
                VowelBase::A => {
                    info.base = VowelBase::ABreve;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::O => {
                    info.base = VowelBase::OHorn;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::U => {
                    info.base = VowelBase::UHorn;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::ABreve => {
                    info.base = VowelBase::A;
                    chars[i] = compose_vowel(info);
                    chars.push(raw_key);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::OHorn => {
                    info.base = VowelBase::O;
                    chars[i] = compose_vowel(info);
                    chars.push(raw_key);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::UHorn => {
                    info.base = VowelBase::U;
                    chars[i] = compose_vowel(info);
                    chars.push(raw_key);
                    return Some(chars.into_iter().collect());
                }
                _ => {}
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telex_basic_vietnamese() {
        let mut engine = VietnameseEngine::default();
        assert_eq!(
            engine.process_str("Xone Type - Booj gox tieengs Vieetj dda neenf tangr"),
            "Xone Type - Bộ gõ tiếng Việt đa nền tảng"
        );
    }

    #[test]
    fn telex_uo_horn_cluster() {
        let mut engine = VietnameseEngine::default();
        assert_eq!(engine.process_str("duowngf"), "dường");
        assert_eq!(engine.process_str("nuowcs"), "nước");
        assert_eq!(engine.process_str("muowif"), "mười");
    }

    #[test]
    fn tone_style_modern_vs_traditional() {
        let mut modern = VietnameseEngine::new(EngineConfig {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            ..Default::default()
        });
        assert_eq!(modern.process_str("hoaf"), "hoà");
        assert_eq!(modern.process_str("thuys"), "thuý");

        let mut traditional = VietnameseEngine::new(EngineConfig {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Traditional,
            ..Default::default()
        });
        assert_eq!(traditional.process_str("hoaf"), "hòa");
        assert_eq!(traditional.process_str("thuys"), "thúy");
    }

    #[test]
    fn vni_basic_vietnamese() {
        let mut engine = VietnameseEngine::new(EngineConfig {
            method: InputMethod::Vni,
            tone_style: ToneStyle::Modern,
            ..Default::default()
        });
        assert_eq!(
            engine.process_str("Tie6ng1 Vie6t5 d9a ne6n2 tang3"),
            "Tiếng Việt đa nền tảng"
        );
        assert_eq!(engine.process_str("nu7o7c1"), "nước");
    }

    #[test]
    fn double_key_revert() {
        let mut engine = VietnameseEngine::default();
        assert_eq!(engine.process_str("aa"), "â");
        assert_eq!(engine.process_str("aaa"), "aa");
        assert_eq!(engine.process_str("dd"), "đ");
        assert_eq!(engine.process_str("ddd"), "dd");
    }

    #[test]
    fn english_auto_restore_and_phonotactics() {
        let mut engine = VietnameseEngine::default();
        assert_eq!(
            engine.process_str("what software browser windows"),
            "what software browser windows"
        );
        assert_eq!(
            engine.process_str("Tooi ddang dungf windows vaf vscode"),
            "Tôi đang dùng windows và vscode"
        );
    }

    #[test]
    fn macro_expansion_works() {
        let mut engine = VietnameseEngine::default();
        engine
            .macros_mut()
            .insert("xone", "XONE Media (https://xone.vn)");
        assert_eq!(engine.process_str("xone "), "XONE Media (https://xone.vn) ");
    }

    #[test]
    fn esc_restore_raw_word() {
        let mut engine = VietnameseEngine::default();
        engine.push_char('t');
        engine.push_char('e');
        engine.push_char('s');
        assert_eq!(engine.current_word(), "té");
        let restored = engine.restore_raw();
        assert_eq!(restored.output, "tes");
    }

    #[test]
    fn shortcut_profiles_per_os() {
        let mac = ShortcutProfile::default_for(OsPlatform::MacOS);
        let win = ShortcutProfile::default_for(OsPlatform::Windows);
        let lin = ShortcutProfile::default_for(OsPlatform::Linux);
        assert!(mac.toggle_ime.contains("Double-Shift"));
        assert!(win.toggle_ime.contains("Ctrl+Shift"));
        assert!(lin.toggle_ime.contains("Super+Space"));
    }
}
