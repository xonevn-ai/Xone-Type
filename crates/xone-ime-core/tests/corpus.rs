use xone_ime_core::chars::{parse_char, Letter, Mark, Tone};
use xone_ime_core::compose::compose;
use xone_ime_core::config::{EngineConfig, InputMethod, ToneStyle};
use xone_ime_core::engine::{type_keys, Engine};
use xone_ime_core::syllable::{classify, render, Verdict};

fn to_telex(s: &str, tone_at_end: bool) -> String {
    let has_oo = s
        .chars()
        .filter(|c| parse_char(*c).is_some_and(|(l, _)| l.base == 'o' && l.mark == Mark::None))
        .count()
        >= 2;
    let effective_tone_at_end = tone_at_end || has_oo;
    let mut out = String::new();
    let mut tone_ch = None;
    let mut prev_u_horn = false;
    for ch in s.chars() {
        let Some((l, t)) = parse_char(ch) else {
            out.push(ch);
            continue;
        };
        if t != Tone::None {
            tone_ch = Some(match t {
                Tone::Acute => 's',
                Tone::Grave => 'f',
                Tone::Hook => 'r',
                Tone::Tilde => 'x',
                Tone::DotBelow => 'j',
                Tone::None => unreachable!(),
            });
        }
        let base = if l.upper {
            l.base.to_ascii_uppercase()
        } else {
            l.base
        };
        out.push(base);
        match (l.base, l.mark) {
            ('d', Mark::Stroke) => out.push('d'),
            ('a', Mark::Breve) => out.push('w'),
            ('a' | 'e' | 'o', Mark::Circumflex) => out.push(l.base),
            ('u', Mark::Horn) => {
                out.push('w');
                prev_u_horn = true;
                continue;
            }
            ('o', Mark::Horn) if !prev_u_horn => {
                out.push('w');
            }
            _ => {}
        }
        prev_u_horn = false;
        if !effective_tone_at_end {
            if let Some(tc) = tone_ch.take() {
                out.push(tc);
            }
        }
    }
    if let Some(tc) = tone_ch {
        out.push(tc);
    }
    // Vần oong, ooc phải gõ ooo
    if has_oo {
        out = out.replacen("oo", "ooo", 1);
    }
    out
}

fn to_vni(s: &str, tone_at_end: bool) -> String {
    let mut out = String::new();
    let mut tone_ch = None;
    let mut prev_u_horn = false;
    for ch in s.chars() {
        let Some((l, t)) = parse_char(ch) else {
            out.push(ch);
            continue;
        };
        if t != Tone::None {
            tone_ch = Some(match t {
                Tone::Acute => '1',
                Tone::Grave => '2',
                Tone::Hook => '3',
                Tone::Tilde => '4',
                Tone::DotBelow => '5',
                Tone::None => unreachable!(),
            });
        }
        let base = if l.upper {
            l.base.to_ascii_uppercase()
        } else {
            l.base
        };
        out.push(base);
        match (l.base, l.mark) {
            ('d', Mark::Stroke) => out.push('9'),
            ('a', Mark::Breve) => out.push('8'),
            ('a' | 'e' | 'o', Mark::Circumflex) => out.push('6'),
            ('u', Mark::Horn) => {
                out.push('7');
                prev_u_horn = true;
                continue;
            }
            ('o', Mark::Horn) if !prev_u_horn => {
                out.push('7');
            }
            _ => {}
        }
        prev_u_horn = false;
        if !tone_at_end {
            if let Some(tc) = tone_ch.take() {
                out.push(tc);
            }
        }
    }
    if let Some(tc) = tone_ch {
        out.push(tc);
    }
    out
}

#[test]
fn every_table_syllable_roundtrips() {
    let onsets = [
        "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "kr", "l", "m", "n", "ng",
        "ngh", "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
    ];
    let rimes = [
        "a", "ac", "ach", "ai", "am", "an", "ang", "anh", "ao", "ap", "at", "au", "ay", "ăc", "ăk",
        "ăm", "ăn", "ăng", "ăp", "ăt", "âc", "âm", "ân", "âng", "âp", "ât", "âu", "ây", "e", "ec",
        "em", "en", "eng", "eo", "ep", "et", "ê", "êch", "êm", "ên", "ênh", "êp", "êt", "êu", "i",
        "ia", "ich", "im", "in", "inh", "ip", "it", "iu", "iêc", "iêm", "iên", "iêng", "iêp",
        "iêt", "iêu", "o", "oc", "oi", "om", "on", "ong", "ooc", "oong", "op", "ot", "oa", "oac",
        "oach", "oai", "oam", "oan", "oang", "oanh", "oao", "oap", "oat", "oay", "oăc", "oăm",
        "oăn", "oăng", "oăt", "oe", "oen", "oeo", "oet", "ô", "ôc", "ôi", "ôm", "ôn", "ông", "ôp",
        "ôt", "ơ", "ơi", "ơm", "ơn", "ơp", "ơt", "u", "ua", "uc", "ui", "um", "un", "ung", "up",
        "ut", "uân", "uâng", "uât", "uây", "uê", "uêch", "uênh", "uôc", "uôi", "uôm", "uôn",
        "uông", "uôt", "uơ", "uy", "uya", "uych", "uyên", "uyêt", "uyn", "uynh", "uyp", "uyt",
        "uyu", "ư", "ưa", "ưc", "ưi", "ưm", "ưng", "ưt", "ưu", "ươc", "ươi", "ươm", "ươn", "ương",
        "ươp", "ươt", "ươu", "y", "yêm", "yên", "yêng", "yêt", "yêu", "ych", "ynh", "yp", "yt",
    ];
    let tones = [
        Tone::None,
        Tone::Acute,
        Tone::Grave,
        Tone::Hook,
        Tone::Tilde,
        Tone::DotBelow,
    ];

    for onset in onsets {
        for rime in rimes {
            let first = rime.chars().next();
            if onset == "gi" && first == Some('i') {
                continue;
            }
            if onset == "qu" && matches!(first, Some('u' | 'ư')) {
                continue;
            }
            let word_base = format!("{onset}{rime}");
            let letters: Vec<Letter> = word_base
                .chars()
                .filter_map(|c| parse_char(c).map(|(l, _)| l))
                .collect();

            for tone in tones {
                if classify(&letters, tone) != Verdict::Valid {
                    continue;
                }
                for style in [ToneStyle::Modern, ToneStyle::Traditional] {
                    let expected = render(&letters, tone, style);
                    for tone_end in [false, true] {
                        let telex = to_telex(&expected, tone_end);
                        let cfg_t = EngineConfig {
                            method: InputMethod::Telex,
                            tone_style: style,
                            ..Default::default()
                        };
                        let res_t = compose(&telex.chars().collect::<Vec<_>>(), &cfg_t);
                        assert_eq!(res_t.text, expected, "Telex {expected} <- {telex}");

                        let vni = to_vni(&expected, tone_end);
                        let cfg_v = EngineConfig {
                            method: InputMethod::Vni,
                            tone_style: style,
                            ..Default::default()
                        };
                        let res_v = compose(&vni.chars().collect::<Vec<_>>(), &cfg_v);
                        assert_eq!(res_v.text, expected, "VNI {expected} <- {vni}");
                    }
                }
            }
        }
    }
}

#[test]
fn real_syllables_roundtrip() {
    let data = include_str!("data/vi_syllables.txt");
    let mut total = 0usize;
    let mut skipped = 0usize;
    for line in data.lines() {
        let word = line.trim();
        if word.is_empty() {
            continue;
        }
        total += 1;
        // Chỉ test nếu hợp lệ theo bảng chuẩn (hỗ trợ cả Modern/Traditional ở đây bằng cách kiểm tra đúng dạng)
        let style = if word.contains("òa")
            || word.contains("óa")
            || word.contains("ỏa")
            || word.contains("õa")
            || word.contains("ọa")
            || word.contains("òe")
            || word.contains("óe")
            || word.contains("ỏe")
            || word.contains("õe")
            || word.contains("ọe")
            || word.contains("úy")
            || word.contains("ùy")
            || word.contains("ủy")
            || word.contains("ũy")
            || word.contains("ụy")
        {
            ToneStyle::Traditional
        } else {
            ToneStyle::Modern
        };

        let letters: Vec<Letter> = word
            .chars()
            .filter_map(|c| parse_char(c).map(|(l, _)| l))
            .collect();
        let tone = word
            .chars()
            .filter_map(|c| parse_char(c).map(|(_, t)| t))
            .find(|&t| t != Tone::None)
            .unwrap_or(Tone::None);
        // Bỏ qua từ sai chính tả vị trí dấu thanh trong Tatoeba (như "cuả")
        if render(&letters, tone, style) != word {
            skipped += 1;
            continue;
        }

        for tone_end in [false, true] {
            let telex = to_telex(word, tone_end);
            let cfg_t = EngineConfig {
                method: InputMethod::Telex,
                tone_style: style,
                ..Default::default()
            };
            let res_t = compose(&telex.chars().collect::<Vec<_>>(), &cfg_t);
            assert_eq!(res_t.text, word, "Telex real {word} <- {telex}");

            let vni = to_vni(word, tone_end);
            let cfg_v = EngineConfig {
                method: InputMethod::Vni,
                tone_style: style,
                ..Default::default()
            };
            let res_v = compose(&vni.chars().collect::<Vec<_>>(), &cfg_v);
            assert_eq!(res_v.text, word, "VNI real {word} <- {vni}");
        }
    }
    println!("real_syllables_roundtrip: total={total}, skipped={skipped}");
    assert!(
        skipped * 50 <= total,
        "skipped {skipped}/{total} exceeds 2%"
    );

    // Ca gõ dấu thanh ngay sau nguyên âm mang dấu khi từ còn âm cuối
    let res_tieesng = compose(
        &"tieesng".chars().collect::<Vec<_>>(),
        &EngineConfig::default(),
    );
    assert_eq!(res_tieesng.text, "tiếng");
}

#[test]
fn english_words_survive() {
    let en_data = include_str!("data/en_words.txt");
    let tech_data = include_str!("data/tech_words.txt");
    let vw_data = include_str!("data/vietnamese_wins.txt");
    let vw: std::collections::HashSet<&str> = vw_data
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    let mut failures = Vec::new();
    for line in en_data.lines().chain(tech_data.lines()) {
        let w = line.trim();
        if w.is_empty() || vw.contains(w) {
            continue;
        }
        let mut eng = Engine::new(EngineConfig::default());
        let input = format!("{w} ");
        let out = type_keys(&mut eng, &input);
        if out != input {
            failures.push(format!("{w} -> {}", out.trim_end()));
        }
    }
    assert!(
        failures.is_empty(),
        "{} English/tech words transformed:\n{}",
        failures.len(),
        failures
            .iter()
            .take(50)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn vietnamese_wins_is_exact() {
    let vw_data = include_str!("data/vietnamese_wins.txt");
    for line in vw_data.lines() {
        let w = line.trim();
        if w.is_empty() {
            continue;
        }
        let mut eng = Engine::new(EngineConfig::default());
        let input = format!("{w} ");
        let out = type_keys(&mut eng, &input);
        assert_ne!(out, input, "vietnamese_wins entry '{w}' did not transform");
    }
}
