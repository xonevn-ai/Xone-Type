//! # xone-ime-core
//!
//! Lõi xử lý bộ gõ tiếng Việt đa nền tảng v2 — bảng luật âm tiết và lệnh sửa `Edit`.
//! Không phụ thuộc hệ điều hành, không lưu phím khi tắt, đầu ra Unicode NFC.
//!
//! © 2026 XONE Media (https://xone.vn) — MIT License.

pub mod chars;
pub mod compose;
pub mod config;
pub mod engine;
pub mod lexicon;
pub mod macros;
pub mod syllable;
pub mod text;

pub use chars::{parse_char, Letter, Mark, Tone};
pub use compose::{compose, Composed, Outcome};
pub use config::{EngineConfig, InputMethod, ToneStyle};
pub use engine::{type_keys, Edit, Engine, Key};
pub use lexicon::Winner;
pub use macros::MacroTable;
pub use syllable::{classify, render, tone_index, Verdict};
pub use text::{strip_diacritics, to_lower, to_nfc, to_upper};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telex_basic_vietnamese() {
        let mut engine = Engine::new(EngineConfig::default());
        assert_eq!(
            type_keys(
                &mut engine,
                "Xone Type - Booj gox tieengs Vieetj dda neenf tangr"
            ),
            "Xone Type - Bộ gõ tiếng Việt đa nền tảng"
        );
    }

    #[test]
    fn telex_uo_horn_cluster() {
        let mut engine = Engine::new(EngineConfig::default());
        assert_eq!(type_keys(&mut engine, "duowngf"), "dường");
        engine.reset();
        assert_eq!(type_keys(&mut engine, "nuowcs"), "nước");
        engine.reset();
        assert_eq!(type_keys(&mut engine, "muowif"), "mười");
    }

    #[test]
    fn tone_style_modern_vs_traditional() {
        let mut modern = Engine::new(EngineConfig {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            ..Default::default()
        });
        assert_eq!(type_keys(&mut modern, "hoaf"), "hoà");
        modern.reset();
        assert_eq!(type_keys(&mut modern, "thuys"), "thuý");

        let mut traditional = Engine::new(EngineConfig {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Traditional,
            ..Default::default()
        });
        assert_eq!(type_keys(&mut traditional, "hoaf"), "hòa");
        traditional.reset();
        assert_eq!(type_keys(&mut traditional, "thuys"), "thúy");
    }

    #[test]
    fn vni_basic_vietnamese() {
        let mut engine = Engine::new(EngineConfig {
            method: InputMethod::Vni,
            tone_style: ToneStyle::Modern,
            ..Default::default()
        });
        assert_eq!(
            type_keys(&mut engine, "Tie6ng1 Vie6t5 d9a ne6n2 tang3"),
            "Tiếng Việt đa nền tảng"
        );
        engine.reset();
        assert_eq!(type_keys(&mut engine, "nu7o7c1"), "nước");
    }

    #[test]
    fn double_key_revert() {
        let mut engine = Engine::new(EngineConfig::default());
        assert_eq!(type_keys(&mut engine, "aa"), "â");
        engine.reset();
        assert_eq!(type_keys(&mut engine, "aaa"), "aa");
        engine.reset();
        assert_eq!(type_keys(&mut engine, "dd"), "đ");
        engine.reset();
        assert_eq!(type_keys(&mut engine, "ddd"), "dd");
    }

    #[test]
    fn english_auto_restore_and_phonotactics() {
        let mut engine = Engine::new(EngineConfig::default());
        assert_eq!(
            type_keys(&mut engine, "what software browser windows"),
            "what software browser windows"
        );
        engine.reset();
        assert_eq!(
            type_keys(&mut engine, "Tooi ddang dungf windows vaf vscode"),
            "Tôi đang dùng windows và vscode"
        );
    }

    #[test]
    fn macro_expansion_works() {
        let mut engine = Engine::new(EngineConfig::default());
        engine
            .macros_mut()
            .insert("xone", "XONE Media (https://xone.vn)");
        assert_eq!(
            type_keys(&mut engine, "xone "),
            "XONE Media (https://xone.vn) "
        );
    }

    #[test]
    fn esc_restore_raw_word() {
        let mut engine = Engine::new(EngineConfig::default());
        assert_eq!(type_keys(&mut engine, "tes"), "té");
        let restored = engine.press(Key::Restore);
        assert_eq!(restored.insert, "es");
        assert_eq!(engine.displayed(), "tes");
    }
}
