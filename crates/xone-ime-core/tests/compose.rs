use xone_ime_core::compose::{compose, Outcome};
use xone_ime_core::config::{EngineConfig, InputMethod, ToneStyle};

fn t(s: &str) -> String {
    let strokes: Vec<char> = s.chars().collect();
    compose(&strokes, &EngineConfig::default()).text.clone()
}

fn t_trad(s: &str) -> String {
    let strokes: Vec<char> = s.chars().collect();
    let cfg = EngineConfig {
        tone_style: ToneStyle::Traditional,
        ..Default::default()
    };
    compose(&strokes, &cfg).text.clone()
}

#[test]
fn compose_telex_vietnamese() {
    let cases = [
        ("dduwocj", "được"),
        ("thuowr", "thuở"),
        ("quow", "quơ"),
        ("thuowngf", "thường"),
        ("tw", "tư"),
        ("nhw", "như"),
        ("wr", "ử"),
        ("muaw", "mưa"),
        ("luuw", "lưu"),
        ("tieesng", "tiếng"),
        ("tiengse", "tiếng"),
        ("hoafn", "hoàn"),
        ("khuyur", "khuỷu"),
        ("gif", "gì"),
        ("ddawsk", "đắk"),
        ("ddc", "đc"),
    ];
    for (input, expected) in cases {
        assert_eq!(t(input), expected, "{input}");
    }
}

#[test]
fn compose_telex_literal_english() {
    for w in [
        "pizza", "camera", "java", "banana", "tesla", "expect", "window", "what", "case", "exit",
    ] {
        assert_eq!(t(w), w, "{w}");
    }
}

#[test]
fn compose_telex_reverted() {
    let cases = [
        ("aaa", "aa"),
        ("AAA", "AA"),
        ("ddd", "dd"),
        ("DDD", "DD"),
        ("uoww", "uow"),
        ("ass", "as"),
        ("tesst", "test"),
    ];
    for (input, expected) in cases {
        assert_eq!(t(input), expected, "{input}");
    }
}

#[test]
fn compose_caps_and_non_ascii() {
    assert_eq!(t("VIEETJ"), "VIỆT");
    assert_eq!(t("DDHQG"), "ĐHQG");
    assert_eq!(t("caés"), "caés");
}

#[test]
fn compose_traditional_tone() {
    assert_eq!(t_trad("hoafn"), "hoàn");
    assert_eq!(t_trad("toasn"), "toán");
    assert_eq!(t_trad("hoaf"), "hòa");
}

fn t_vni(s: &str) -> String {
    let strokes: Vec<char> = s.chars().collect();
    let cfg = EngineConfig {
        method: InputMethod::Vni,
        ..Default::default()
    };
    compose(&strokes, &cfg).text.clone()
}

fn t_quick(s: &str) -> String {
    let strokes: Vec<char> = s.chars().collect();
    let cfg = EngineConfig {
        quick_consonant_start: true,
        quick_consonant_end: true,
        ..Default::default()
    };
    compose(&strokes, &cfg).text.clone()
}

#[test]
fn compose_vni() {
    let cases = [
        ("Vie6t5", "Việt"),
        ("nu7o7c1", "nước"),
        ("d9a", "đa"),
        ("a66", "a6"),
        ("a88", "a8"),
        ("o77", "o7"),
        ("d99", "d9"),
        ("a10", "a"),
        ("covid19", "covid19"),
        ("windows11", "windows11"),
        ("mp3", "mp3"),
        ("co2", "cò"),
    ];
    for (input, expected) in cases {
        assert_eq!(t_vni(input), expected, "{input}");
    }
}

#[test]
fn compose_quick_consonants() {
    let cases = [
        ("far", "phả"),
        ("jaf", "già"),
        ("tags", "táng"),
        ("nhah", "nhanh"),
        ("saks", "sách"),
        ("ddawsk", "đắk"),
    ];
    for (input, expected) in cases {
        assert_eq!(t_quick(input), expected, "{input}");
    }
}

#[test]
fn compose_explicit_u_horn_preserved() {
    assert_eq!(t("uwow"), "ươ");
    assert_eq!(t("huwow"), "hươ");
    assert_eq!(t("wow"), "ươ");
    assert_eq!(t_vni("hu7o7"), "hươ");

    assert_eq!(t("thuow"), "thuơ");
    assert_eq!(t("uwowng"), "ương");
    assert_eq!(t("uoww"), "uow");
}

#[test]
fn compose_quick_consonant_start_uppercase() {
    assert_eq!(t_quick("FAN"), "PHAN");
    assert_eq!(t_quick("JAF"), "GIÀ");
    assert_eq!(t_quick("WAN"), "QUAN");
    assert_eq!(t_quick("Fan"), "Phan");
    assert_eq!(t_quick("Jaf"), "Già");
}

#[test]
fn compose_invalid_gi_and_qu_pairs() {
    let c_giif = compose(
        &"giif".chars().collect::<Vec<_>>(),
        &EngineConfig::default(),
    );
    assert_eq!(c_giif.text, "giif");
    assert_eq!(c_giif.outcome, Outcome::Literal);

    let cfg_q = EngineConfig {
        quick_consonant_start: true,
        ..Default::default()
    };
    let c_wuan = compose(&"wuan".chars().collect::<Vec<_>>(), &cfg_q);
    assert_eq!(c_wuan.text, "wuan");
    assert_eq!(c_wuan.outcome, Outcome::Literal);

    assert_eq!(t("gif"), "gì");
    assert_eq!(t("gins"), "gín");
    assert_eq!(t("gieengs"), "giếng");
    assert_eq!(t("quaan"), "quân");
}

#[test]
fn compose_adjacent_repeat_only() {
    for w in ["reference", "testes", "sonorosity", "horoscope"] {
        let res = compose(&w.chars().collect::<Vec<_>>(), &EngineConfig::default());
        assert_eq!(res.text, w, "{w}");
        assert_eq!(res.outcome, Outcome::Literal, "{w}");
    }
    assert_eq!(t("www"), "ww");
}

#[test]
fn compose_loanwords_with_oo() {
    for (input, expected) in [
        ("sooocs", "soóc"),
        ("booongs", "boóng"),
        ("xooong", "xoong"),
        ("tooo", "too"),
        ("booost", "boost"),
        ("tooos", "toos"),
    ] {
        let res = compose(&input.chars().collect::<Vec<_>>(), &EngineConfig::default());
        assert_eq!(res.text, expected, "{input}");
        assert_eq!(res.outcome, Outcome::Reverted, "{input}");
    }
}
