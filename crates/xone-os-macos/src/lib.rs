//! Tầng nhận và chèn phím macOS (`CGEventTap`).
//! Trên hệ điều hành khác ngoài macOS, crate chỉ cung cấp stub rỗng để CI biên dịch sạch.

#[cfg(target_os = "macos")]
pub mod apps;
#[cfg(target_os = "macos")]
pub mod autostart;
#[cfg(target_os = "macos")]
mod ffi;
#[cfg(target_os = "macos")]
pub mod focus;
#[cfg(target_os = "macos")]
pub mod hotkey;
#[cfg(target_os = "macos")]
pub mod inject;
#[cfg(target_os = "macos")]
pub mod input_source;
#[cfg(target_os = "macos")]
pub mod permission;
#[cfg(target_os = "macos")]
pub mod secure;
pub mod sticker_paste;
#[cfg(target_os = "macos")]
pub mod tap;

#[cfg(not(target_os = "macos"))]
pub mod stub {
    use std::collections::HashMap;
    use xone_ime_core::{EngineConfig, Winner};
    use xone_session::SessionOptions;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TapNotice {
        ToggledEnabled(bool),
        DisabledByTimeout,
        OpenEmojiPicker,
    }

    pub struct MacOsTap;

    impl MacOsTap {
        pub fn start(
            _cfg: EngineConfig,
            _on_notice: Box<dyn Fn(TapNotice) + Send + Sync>,
        ) -> Result<Self, &'static str> {
            Err("xone-os-macos chỉ chạy trên macOS")
        }

        pub fn set_trusted(&self, _trusted: bool) {}
        pub fn set_config(&self, _cfg: EngineConfig) {}
        pub fn add_macro(&self, _trigger: &str, _expansion: &str) {}
        pub fn replace_macros(&self, _items: Vec<(String, String)>) {}
        pub fn set_session_options(&self, _options: SessionOptions) {}
        pub fn replace_word_overrides(&self, _items: Vec<(String, Winner)>) {}
        pub fn replace_app_states(&self, _items: HashMap<String, bool>, _base_enabled: bool) {}
        pub fn set_raw_entry(&self, _active: bool) {}
        pub fn set_current_app(&self, _app_id: String) -> Option<bool> {
            None
        }
        pub fn set_secure_input(&self, _active: bool) {}
        pub fn set_external_ime(&self, _active: bool) {}
        pub fn set_inject_vk(&self, _vk: u16) {}
        pub fn is_disabled_by_timeout(&self) -> bool {
            false
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub use stub::{MacOsTap, TapNotice};

#[cfg(target_os = "macos")]
pub use apps::{fallback_app_name, resolve_app_info};

#[cfg(target_os = "macos")]
pub use focus::{activate_app_pid, bundle_app_pid, frontmost_app, is_process_alive};

#[cfg(target_os = "macos")]
pub use inject::{post_unicode_session, DEFAULT_UNICODE_KEYCODE};

#[cfg(not(target_os = "macos"))]
pub const DEFAULT_UNICODE_KEYCODE: u16 = 0x0A;

#[cfg(not(target_os = "macos"))]
pub fn frontmost_app() -> Option<(String, i32)> {
    None
}

#[cfg(not(target_os = "macos"))]
pub fn bundle_app_pid(_bundle_id: &str) -> Option<i32> {
    None
}

#[cfg(not(target_os = "macos"))]
pub fn is_process_alive(_pid: i32) -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn activate_app_pid(_pid: i32) -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn post_unicode_session(_unicode_vk: u16, _insert: &str) -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn fallback_app_name(bundle_id: &str) -> String {
    let trimmed = bundle_id.trim();
    if trimmed.is_empty() {
        return "Ứng dụng không rõ".to_string();
    }
    trimmed
        .rsplit('.')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

#[cfg(not(target_os = "macos"))]
pub fn resolve_app_info(bundle_id: &str) -> (String, Option<String>) {
    (fallback_app_name(bundle_id), None)
}

pub mod benchmark {
    pub struct BenchmarkWord {
        pub raw: &'static str,
        pub expected: &'static str,
        pub ends_with_newline: bool,
    }

    pub const BENCHMARK_CORPUS: &[BenchmarkWord] = &[
        BenchmarkWord {
            raw: "tieengs",
            expected: "tiếng",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "vieetj",
            expected: "việt",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "nguowif",
            expected: "người",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "thuowng",
            expected: "thương",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "duwowng",
            expected: "dương",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "quaan",
            expected: "quân",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "gieengs",
            expected: "giếng",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "dduowngf",
            expected: "đường",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "hoaf",
            expected: "hoà",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "thuys",
            expected: "thuý",
            ends_with_newline: true,
        },
        BenchmarkWord {
            raw: "error",
            expected: "error",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "windows",
            expected: "windows",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "software",
            expected: "software",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "system",
            expected: "system",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "xonevn",
            expected: "xone.vn",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "tieengs\x08g",
            expected: "tiếng",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "vieetjj\x08j",
            expected: "việt",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "thuowng\x08\x08ngf",
            expected: "thường",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "nguyeenx",
            expected: "nguyễn",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "khuyur",
            expected: "khuỷu",
            ends_with_newline: true,
        },
        BenchmarkWord {
            raw: "sooocs",
            expected: "soóc",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "booongs",
            expected: "boóng",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "xooong",
            expected: "xoong",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "caay",
            expected: "cây",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "bieern",
            expected: "biển",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "nhaf",
            expected: "nhà",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "cuwa",
            expected: "cưa",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "mawts",
            expected: "mắt",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "server",
            expected: "server",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "param",
            expected: "param",
            ends_with_newline: true,
        },
        BenchmarkWord {
            raw: "ddax",
            expected: "đã",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "toot",
            expected: "toot",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "been",
            expected: "bên",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "laau",
            expected: "lâu",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "mowis",
            expected: "mới",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "xanh",
            expected: "xanh",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "trawngs",
            expected: "trắng",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "vaang",
            expected: "vâng",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "test",
            expected: "test",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "macos",
            expected: "macos",
            ends_with_newline: true,
        },
        BenchmarkWord {
            raw: "khas",
            expected: "khá",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "hoawcj",
            expected: "hoặc",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "hoacwj",
            expected: "hoặc",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "laf",
            expected: "là",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "vaf",
            expected: "và",
            ends_with_newline: false,
        },
        BenchmarkWord {
            raw: "hoas",
            expected: "hoá",
            ends_with_newline: false,
        },
    ];

    #[cfg(test)]
    mod tests {
        use super::*;
        use xone_ime_core::{EngineConfig, InputMethod, ToneStyle};
        use xone_session::{Session, SessionAction, SessionEvent};

        #[test]
        fn benchmark_corpus_matches_session() {
            let cfg = EngineConfig {
                enabled: true,
                method: InputMethod::Telex,
                tone_style: ToneStyle::Modern,
                quick_consonant_start: false,
                quick_consonant_end: false,
                auto_restore_english: true,
                enable_macros: true,
                enable_emoji_shortcodes: true,
            };
            let mut session = Session::new(cfg);
            session.add_macro("xonevn", "xone.vn");

            let mut actual = String::new();
            let mut expected = String::new();

            for item in BENCHMARK_CORPUS {
                let mut feed = |ev: SessionEvent, ch: char| match session.handle(ev) {
                    SessionAction::PassThrough => {
                        if ch == '\x08' {
                            actual.pop();
                        } else {
                            actual.push(ch);
                        }
                    }
                    SessionAction::Replace {
                        delete,
                        insert,
                        consume,
                    } => {
                        for _ in 0..delete {
                            actual.pop();
                        }
                        actual.push_str(&insert);
                        if !consume {
                            actual.push(ch);
                        }
                    }
                    SessionAction::ToggledEnabled(_) | SessionAction::OpenEmojiPicker => {
                        panic!("không mong đợi ToggledEnabled/OpenEmojiPicker trong benchmark")
                    }
                };

                for ch in item.raw.chars() {
                    if ch == '\x08' {
                        feed(SessionEvent::Backspace, ch);
                    } else {
                        feed(SessionEvent::Char(ch), ch);
                    }
                }
                let boundary = if item.ends_with_newline { '\n' } else { ' ' };
                feed(SessionEvent::Boundary(boundary), boundary);

                expected.push_str(item.expected);
                expected.push(boundary);
            }

            assert_eq!(actual, expected);
        }
    }
}
