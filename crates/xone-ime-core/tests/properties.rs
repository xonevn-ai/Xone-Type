use proptest::prelude::*;
use xone_ime_core::chars::{parse_char, Letter, Tone};
use xone_ime_core::config::{EngineConfig, InputMethod, ToneStyle};
use xone_ime_core::engine::{Engine, Key};

#[derive(Debug, Clone, Copy)]
enum TestKey {
    Char(char),
    Backspace,
    Boundary(char),
    Restore,
}

impl From<TestKey> for Key {
    fn from(tk: TestKey) -> Self {
        match tk {
            TestKey::Char(c) => Key::Char(c),
            TestKey::Backspace => Key::Backspace,
            TestKey::Boundary(c) => Key::Boundary(c),
            TestKey::Restore => Key::Restore,
        }
    }
}

fn key_strategy() -> impl Strategy<Value = TestKey> {
    prop_oneof![
        40 => prop::char::range('a', 'z').prop_map(TestKey::Char),
        10 => prop::char::range('A', 'Z').prop_map(TestKey::Char),
        10 => prop::char::range('0', '9').prop_map(TestKey::Char),
        2 => Just(TestKey::Char('é')),
        2 => Just(TestKey::Char('😀')),
        5 => Just(TestKey::Backspace),
        4 => Just(TestKey::Boundary(' ')),
        2 => Just(TestKey::Restore),
    ]
}

fn config_strategy() -> impl Strategy<Value = EngineConfig> {
    (
        prop_oneof![Just(InputMethod::Telex), Just(InputMethod::Vni)],
        prop_oneof![Just(ToneStyle::Modern), Just(ToneStyle::Traditional)],
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|(method, tone_style, qs, qe)| EngineConfig {
            method,
            tone_style,
            enabled: true,
            auto_restore_english: true,
            quick_consonant_start: qs,
            quick_consonant_end: qe,
            enable_macros: false,
            enable_emoji_shortcodes: false,
        })
}

fn strip_tones_for_compare(s: &str) -> Vec<(char, bool)> {
    s.chars()
        .map(|c| match parse_char(c) {
            Some((Letter { base, mark, upper }, _)) => {
                let ch = Letter::new(base, mark, upper).to_char(Tone::None);
                (ch, true)
            }
            None => (c, false),
        })
        .collect()
}

proptest! {
    #[test]
    fn screen_matches_displayed(
        cfg in config_strategy(),
        keys in prop::collection::vec(key_strategy(), 0..80),
    ) {
        let mut eng = Engine::new(cfg);
        let mut word_screen = String::new();
        for tk in keys {
            let key: Key = tk.into();
            let ed = eng.press(key);
            for _ in 0..ed.delete {
                word_screen.pop();
            }
            word_screen.push_str(ed.insert);
            if !ed.consume {
                match key {
                    Key::Char(c) => word_screen.push(c),
                    Key::Boundary(_) => word_screen.clear(),
                    Key::Backspace => { word_screen.pop(); }
                    Key::Restore => {}
                }
            }
            if eng.is_idle() {
                prop_assert_eq!(eng.displayed(), "");
            } else if word_screen.chars().count() <= 32 {
                prop_assert_eq!(word_screen.as_str(), eng.displayed());
            }
        }
    }

    #[test]
    fn output_is_nfc(
        cfg in config_strategy(),
        keys in prop::collection::vec(key_strategy(), 0..64),
    ) {
        let mut eng = Engine::new(cfg);
        for tk in keys {
            let ed = eng.press(tk.into());
            for ch in ed.insert.chars() {
                prop_assert!(!('\u{0300}'..='\u{036F}').contains(&ch), "combining mark found");
            }
            for ch in eng.displayed().chars() {
                prop_assert!(!('\u{0300}'..='\u{036F}').contains(&ch), "combining mark found");
            }
        }
    }

    #[test]
    fn disabled_is_always_idle(
        keys in prop::collection::vec(key_strategy(), 0..64),
    ) {
        let mut eng = Engine::new(EngineConfig {
            enabled: false,
            ..Default::default()
        });
        for tk in keys {
            let ed = eng.press(tk.into());
            prop_assert!(!ed.consume);
            prop_assert_eq!(ed.delete, 0);
            prop_assert!(eng.is_idle());
        }
    }

    #[test]
    fn backspace_then_m_does_not_alter_prefix(
        cfg in config_strategy(),
        prefix in prop::collection::vec(
            prop_oneof![prop::char::range('a', 'z'), prop::char::range('0', '9')],
            1..12
        ),
    ) {
        let mut eng = Engine::new(cfg);
        for ch in prefix {
            eng.press(Key::Char(ch));
        }
        eng.press(Key::Backspace);
        let before = eng.displayed().to_string();
        if !before.is_empty() && !eng.is_idle() {
            let before_stripped = strip_tones_for_compare(&before);
            eng.press(Key::Char('m'));
            let after = eng.displayed().to_string();
            let after_chars: Vec<char> = after.chars().collect();
            prop_assert!(!after_chars.is_empty());
            let after_prefix: String = after_chars[..after_chars.len() - 1].iter().collect();
            let after_stripped = strip_tones_for_compare(&after_prefix);

            let prefix_unchanged = after_stripped == before_stripped;
            let uo_to_uoh = after_prefix.replace("ươ", "ưo") == before
                || after_prefix.replace("Ươ", "Ưo") == before
                || after_prefix.replace("ƯƠ", "ƯO") == before;
            let restore_ed = eng.press(Key::Restore);
            let already_raw = !restore_ed.consume && eng.displayed() == after;

            prop_assert!(
                prefix_unchanged || already_raw || uo_to_uoh,
                "before={before}, after={after}"
            );
        }
    }
}
