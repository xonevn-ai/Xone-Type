use xone_ime_core::config::{EngineConfig, InputMethod, ToneStyle};
use xone_ime_core::engine::{type_keys, Engine, Key};

#[test]
fn edit_is_minimal() {
    let mut eng = Engine::new(EngineConfig::default());
    for ch in ['t', 'i', 'e', 'n', 'g'] {
        let ed = eng.press(Key::Char(ch));
        assert!(!ed.consume, "ch={ch}");
        assert_eq!(ed.delete, 0);
        assert_eq!(ed.insert, "");
    }
    let ed = eng.press(Key::Char('s'));
    assert!(ed.consume);
    assert_eq!(ed.delete, 3);
    assert_eq!(ed.insert, "éng");
    assert_eq!(eng.displayed(), "tiéng");
}

#[test]
fn type_sentence() {
    let mut eng = Engine::new(EngineConfig::default());
    assert_eq!(
        type_keys(&mut eng, "tooi ddang gox tieengs vieetj"),
        "tôi đang gõ tiếng việt"
    );
}

#[test]
fn backspace_keeps_tone() {
    let mut eng = Engine::new(EngineConfig::default());
    assert_eq!(type_keys(&mut eng, "tieengs\u{8}"), "tiến");
    eng.reset();
    assert_eq!(type_keys(&mut eng, "hoaf\u{8}"), "ho");
    eng.reset();
    assert_eq!(type_keys(&mut eng, "hoaf\u{8}e"), "hoè");
}

#[test]
fn backspace_horn_pair() {
    let mut eng = Engine::new(EngineConfig::default());
    assert_eq!(type_keys(&mut eng, "nuow\u{8}"), "nu");
    let mut eng2 = Engine::new(EngineConfig::default());
    assert_eq!(type_keys(&mut eng2, "nuow\u{8}i"), "nui");
}

#[test]
fn backspace_when_idle() {
    let mut eng = Engine::new(EngineConfig::default());
    let ed = eng.press(Key::Backspace);
    assert!(!ed.consume);
    assert_eq!(ed.delete, 0);
    assert_eq!(ed.insert, "");
    assert!(eng.is_idle());
}

#[test]
fn restore() {
    let mut eng = Engine::new(EngineConfig::default());
    assert_eq!(type_keys(&mut eng, "vieetj\u{1b}"), "vieetj");

    let mut eng2 = Engine::new(EngineConfig::default());
    for ch in ['b', 'a', 'n'] {
        eng2.press(Key::Char(ch));
    }
    let ed = eng2.press(Key::Restore);
    assert!(!ed.consume);
    assert_eq!(ed.delete, 0);
    assert_eq!(ed.insert, "");
}

#[test]
fn long_word() {
    let mut eng = Engine::new(EngineConfig::default());
    let keys = format!("{} vieetj", "a".repeat(200));
    let out = type_keys(&mut eng, &keys);
    assert!(out.ends_with(" việt"));
}

#[test]
fn disabled_keeps_nothing() {
    let mut eng = Engine::new(EngineConfig {
        enabled: false,
        ..Default::default()
    });
    for ch in "ssh root matkhau".chars() {
        if ch == ' ' {
            eng.press(Key::Boundary(ch));
        } else {
            eng.press(Key::Char(ch));
        }
        assert!(eng.is_idle());
    }
}

#[test]
fn set_config_mid_word_resets() {
    let mut eng = Engine::new(EngineConfig::default());
    for ch in ['v', 'i', 'e'] {
        eng.press(Key::Char(ch));
    }
    eng.set_config(EngineConfig {
        tone_style: ToneStyle::Traditional,
        ..Default::default()
    });
    assert!(eng.is_idle());
    let ed = eng.press(Key::Char('e'));
    assert!(!ed.consume);
    assert_eq!(ed.delete, 0);
    assert_eq!(ed.insert, "");
}

#[test]
fn backspace_mid_word_keeps_screen_synced_and_reverted_oo() {
    let mut eng = Engine::new(EngineConfig::default());
    // xooo -> xoo (Reverted), backspace -> xo, gõ o -> xô (theo luật Backspace thống nhất)
    assert_eq!(type_keys(&mut eng, "xooo\u{8}o"), "xô");
    // VNI + Traditional + Backspace
    let mut vni = Engine::new(EngineConfig {
        method: InputMethod::Vni,
        tone_style: ToneStyle::Traditional,
        ..Default::default()
    });
    assert_eq!(type_keys(&mut vni, "Tie6ng1\u{8}g"), "Tiếng");
    vni.reset();
    assert_eq!(type_keys(&mut vni, "hoa2\u{8}n"), "hòn");
    vni.reset();
    assert_eq!(type_keys(&mut vni, "hoa2\u{8}an"), "hoàn");
}

#[test]
fn backspace_unified_rule_cases() {
    let cases = [
        ("toot\u{8} ", "tô "),
        ("tieess\u{8}s", "tiế"),
        ("vieetjj\u{8}j", "việt"),
        ("thuowng\u{8}\u{8}f", "thườ"),
        ("wk\u{8}m", "wm"),
        ("exp\u{8}t", "ext"),
        ("tesst\u{8}t", "test"),
        ("xooong\u{8}g", "xoong"),
        ("sooocs\u{8}c", "soóc"),
        ("vieetj\u{1b}\u{8}j", "vieetj"),
        ("cast\u{8}e ", "case "),
        ("param\u{8}s ", "paras "),
        ("error\u{8}r ", "error "),
        ("hoaf\u{8}k", "hok"),
        ("hoaf\u{8}e", "hoè"),
    ];
    for (input, expected) in cases {
        let mut eng = Engine::new(EngineConfig::default());
        assert_eq!(type_keys(&mut eng, input), expected, "{input}");
    }

    let mut vni = Engine::new(EngineConfig {
        method: InputMethod::Vni,
        ..Default::default()
    });
    assert_eq!(type_keys(&mut vni, "a11\u{8}1"), "á");
}

#[test]
fn clear_override_restores_default() {
    use xone_ime_core::lexicon::Winner;
    let mut eng = Engine::new(EngineConfig::default());
    eng.set_word_override("rust", Winner::English);
    assert_eq!(type_keys(&mut eng, "rust "), "rust ");
    eng.clear_word_override("rust");
    assert_eq!(type_keys(&mut eng, "rust "), "rút ");
}

#[test]
fn english_wins_on_boundary() {
    let cases = [
        ("error ", "error "),
        ("params ", "params "),
        ("password ", "password "),
        ("test ", "test "),
        ("www.", "www."),
        ("rust ", "rút "),
        ("list ", "lít "),
        ("this ", "thí "),
        ("tesst ", "test "),
        ("data ", "data "),
        ("nasa ", "nasa "),
    ];
    for (input, expected) in cases {
        let mut eng = Engine::new(EngineConfig::default());
        assert_eq!(type_keys(&mut eng, input), expected, "{input}");
    }
}

#[test]
fn override_wins() {
    use xone_ime_core::lexicon::Winner;
    let mut eng = Engine::new(EngineConfig::default());
    eng.set_word_override("rust", Winner::English);
    assert_eq!(type_keys(&mut eng, "rust "), "rust ");
}

#[test]
fn macro_expands() {
    let mut eng = Engine::new(EngineConfig::default());
    eng.macros_mut().insert("vn", "Việt Nam");
    assert_eq!(type_keys(&mut eng, "vn "), "Việt Nam ");
}

#[test]
fn macro_off() {
    let mut eng = Engine::new(EngineConfig {
        enable_macros: false,
        ..Default::default()
    });
    eng.macros_mut().insert("vn", "Việt Nam");
    assert_eq!(type_keys(&mut eng, "vn "), "vn ");
}

#[test]
fn boundary_contract() {
    let mut eng = Engine::new(EngineConfig::default());
    for ch in ['t', 'e', 's', 't'] {
        eng.press(Key::Char(ch));
    }
    let ed = eng.press(Key::Boundary(' '));
    assert_eq!(ed.delete, 2);
    assert_eq!(ed.insert, "est");
    assert!(!ed.consume);
}

#[test]
fn auto_restore_off_keeps_displayed() {
    let mut eng = Engine::new(EngineConfig {
        auto_restore_english: false,
        ..Default::default()
    });
    assert_eq!(type_keys(&mut eng, "test "), "tét ");
}

#[test]
fn adr_0001_context_table() {
    // Mọi ca trong bảng Bối cảnh của ADR-0001
    let telex_cases = [
        ("pizza ", "pizza "),
        ("camera ", "camera "),
        ("java ", "java "),
        ("params ", "params "),
        ("rust ", "rút "),
        ("list ", "lít "),
        ("trust ", "trút "),
        ("tw", "tư"),
        ("sw", "sư"),
        ("nhw", "như"),
        ("dduwocj", "được"),
        ("thuowr", "thuở"),
        ("quow", "quơ"),
        ("AAA", "AA"),
        ("DDD", "DD"),
        ("uoww", "uow"),
    ];
    for (input, expected) in telex_cases {
        let mut eng = Engine::new(EngineConfig::default());
        assert_eq!(type_keys(&mut eng, input), expected, "telex {input}");
    }

    // Kiểu cũ: dời dấu khi có âm cuối
    for (input, expected) in [("hoafn", "hoàn"), ("toasn", "toán")] {
        let mut eng = Engine::new(EngineConfig {
            tone_style: ToneStyle::Traditional,
            ..Default::default()
        });
        assert_eq!(type_keys(&mut eng, input), expected, "trad {input}");
    }

    // VNI hoàn nguyên lặp phím
    for (input, expected) in [("a88", "a8"), ("d99", "d9")] {
        let mut eng = Engine::new(EngineConfig {
            method: InputMethod::Vni,
            ..Default::default()
        });
        assert_eq!(type_keys(&mut eng, input), expected, "vni {input}");
    }
}

#[test]
fn emoji_shortcode_basic_and_context_guards() {
    let mut eng = Engine::new(EngineConfig::default());
    assert_eq!(type_keys(&mut eng, ":tim "), "❤️ ");
    assert_eq!(type_keys(&mut eng, "chào :lua."), "chào 🔥.");

    eng.reset();
    // Không đổi khi `:` không đứng đầu hoặc không sau khoảng trắng
    assert_eq!(type_keys(&mut eng, "10:30 "), "10:30 ");
    assert_eq!(type_keys(&mut eng, "http:// "), "http:// ");
    assert_eq!(type_keys(&mut eng, "C:tim "), "C:tim ");
    assert_eq!(type_keys(&mut eng, "ghi chus:tim "), "ghi chú:tim ");
    assert_eq!(type_keys(&mut eng, ":) "), ":) ");
    assert_eq!(type_keys(&mut eng, ":khongtontai "), ":khongtontai ");
    assert_eq!(type_keys(&mut eng, "a,:tim "), "a,:tim ");
}

#[test]
fn emoji_shortcode_matches_raw_keys_and_user_macro_wins() {
    let mut vni = Engine::new(EngineConfig {
        method: InputMethod::Vni,
        ..Default::default()
    });
    // `:tho2` trong VNI tạo chữ `thò` trên màn hình, nhưng raw strokes là `tho2`
    assert_eq!(type_keys(&mut vni, ":tho2 "), "🐰 ");

    // Từ gõ tắt của người dùng ưu tiên hơn emoji shortcode
    let mut with_macro = Engine::new(EngineConfig::default());
    with_macro.macros_mut().insert("tim", "TÌM");
    assert_eq!(type_keys(&mut with_macro, ":tim "), ":TÌM ");

    // Tắt tuỳ chọn `:ten`
    let mut disabled = Engine::new(EngineConfig {
        enable_emoji_shortcodes: false,
        ..Default::default()
    });
    assert_eq!(type_keys(&mut disabled, ":tim "), ":tim ");
}

#[test]
fn backspace_and_esc_after_emoji_do_not_over_delete() {
    for (code, expected_emoji) in [("tim", "❤️"), ("giadinh", "👨‍👩‍👧"), ("vn", "🇻🇳")]
    {
        let mut eng = Engine::new(EngineConfig::default());
        let prefix = "truoc ";
        let mut screen = type_keys(&mut eng, prefix);
        screen.push_str(&type_keys(&mut eng, &format!(":{code} ")));
        assert_eq!(screen, format!("{prefix}{expected_emoji} "));

        // Esc sau khi đổi không sinh Edit xoá lẹm
        let esc = eng.press(Key::Restore);
        assert!(!esc.consume);
        assert_eq!(esc.delete, 0);
        assert_eq!(esc.insert, "");

        // Backspace sau khi đổi trả PassThrough (delete == 0), để OS tự xoá từng ký tự/cụm
        let bs = eng.press(Key::Backspace);
        assert!(!bs.consume);
        assert_eq!(bs.delete, 0);
        assert_eq!(bs.insert, "");
    }
}

#[test]
fn emoji_shortcode_still_works_after_deleting_a_mistyped_word() {
    let mut eng = Engine::new(EngineConfig::default());
    for (wrong, want_emoji) in [("x", true), ("chao x", true), ("a,x", false)] {
        eng.reset();
        type_keys(&mut eng, wrong);
        eng.press(Key::Backspace);
        let got = type_keys(&mut eng, ":tim ");
        assert_eq!(got, if want_emoji { "❤️ " } else { ":tim " }, "{wrong}");
    }
    // Xoá chữ ngay sau dấu `:` rồi gõ lại mã vẫn đổi được.
    eng.reset();
    type_keys(&mut eng, ":x");
    eng.press(Key::Backspace);
    type_keys(&mut eng, "tim");
    assert_eq!(eng.press(Key::Boundary(' ')).insert, "❤️");
}

#[test]
fn emoji_shortcode_swallows_closing_colon() {
    let mut eng = Engine::new(EngineConfig::default());
    type_keys(&mut eng, ":ok");
    let edit = eng.press(Key::Boundary(':'));
    assert_eq!((edit.delete, edit.insert, edit.consume), (3, "👌", true));
    // Mã không có thật thì dấu `:` vẫn đi qua bình thường.
    eng.reset();
    type_keys(&mut eng, ":khongtontai");
    assert!(!eng.press(Key::Boundary(':')).consume);
}
