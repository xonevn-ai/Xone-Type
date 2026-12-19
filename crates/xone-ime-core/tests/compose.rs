use xone_ime_core::compose::compose;
use xone_ime_core::config::{EngineConfig, ToneStyle};

fn t(s: &str) -> String {
    let strokes: Vec<char> = s.chars().collect();
    compose(&strokes, &EngineConfig::default()).text
}

fn t_trad(s: &str) -> String {
    let strokes: Vec<char> = s.chars().collect();
    let cfg = EngineConfig {
        tone_style: ToneStyle::Traditional,
        ..Default::default()
    };
    compose(&strokes, &cfg).text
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
