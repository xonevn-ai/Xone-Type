//! Bảng âm tiết tiếng Việt, phân loại Valid/Plausible/Invalid và đặt dấu thanh.

use crate::chars::{parse_char, Letter, Mark, Tone};
use crate::config::ToneStyle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Valid,
    Plausible,
    Invalid,
}

const ONSETS: &[&str] = &[
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "kr", "l", "m", "n", "ng",
    "ngh", "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
];

const RIMES: &[&str] = &[
    "a", "ac", "ach", "ai", "am", "an", "ang", "anh", "ao", "ap", "at", "au", "ay", "ă", "ăc",
    "ăk", "ăm", "ăn", "ăng", "ăp", "ăt", "âc", "âm", "ân", "âng", "âp", "ât", "âu", "ây", "e",
    "ec", "em", "en", "eng", "eo", "ep", "et", "ê", "êch", "êm", "ên", "ênh", "êp", "êt", "êu",
    "i", "ia", "ich", "im", "in", "inh", "ip", "it", "iu", "iêc", "iêm", "iên", "iêng", "iêp",
    "iêt", "iêu", "o", "oc", "oi", "om", "on", "ong", "ooc", "oong", "op", "ot", "oa", "oac",
    "oach", "oai", "oam", "oan", "oang", "oanh", "oao", "oap", "oat", "oay", "oăc", "oăm", "oăn",
    "oăng", "oăt", "oe", "oen", "oeo", "oet", "ô", "ôc", "ôi", "ôm", "ôn", "ông", "ôp", "ôt", "ơ",
    "ơi", "ơm", "ơn", "ơp", "ơt", "u", "ua", "uc", "ui", "um", "un", "ung", "up", "ut", "uân",
    "uâng", "uât", "uây", "uê", "uêch", "uênh", "uôc", "uôi", "uôm", "uôn", "uông", "uôt", "uơ",
    "uy", "uya", "uych", "uyên", "uyêt", "uyn", "uynh", "uyp", "uyt", "uyu", "ư", "ưa", "ưc", "ưi",
    "ưm", "ưng", "ưt", "ưu", "ươc", "ươi", "ươm", "ươn", "ương", "ươp", "ươt", "ươu", "y", "yêm",
    "yên", "yêng", "yêt", "yêu",
];

const QU_ONLY_RIMES: &[&str] = &["ych", "ynh", "yp", "yt"];

fn str_to_letters(s: &str) -> Vec<Letter> {
    s.chars()
        .filter_map(|c| parse_char(c).map(|(l, _)| l))
        .collect()
}

fn is_stop_coda(rime: &str) -> bool {
    rime.ends_with('c')
        || rime.ends_with("ch")
        || rime.ends_with('k')
        || rime.ends_with('p')
        || rime.ends_with('t')
}

fn is_valid_pair(onset: &str, rime: &str, qu_only: bool) -> bool {
    if qu_only && onset != "qu" {
        return false;
    }
    if rime == "ă" {
        return false;
    }
    let first_rime = rime.chars().next();
    let is_front_vowel = matches!(first_rime, Some('e' | 'ê' | 'i' | 'y'));
    match onset {
        "k" | "gh" | "ngh" => {
            if !is_front_vowel {
                return false;
            }
        }
        "c" | "ng" => {
            if is_front_vowel {
                return false;
            }
        }
        "g" => {
            if matches!(first_rime, Some('e' | 'ê' | 'y')) {
                return false;
            }
        }
        _ => {}
    }
    if rime.starts_with("yê") && !matches!(onset, "" | "qu") {
        return false;
    }
    true
}

fn tone_allowed_for_rime(tone: Tone, rime: &str) -> bool {
    if is_stop_coda(rime) {
        matches!(tone, Tone::Acute | Tone::DotBelow)
    } else {
        true
    }
}

fn is_vowel_base(base: char) -> bool {
    matches!(base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

fn prefix_compatible(typed: &[Letter], target: &[Letter], exact_len: bool) -> bool {
    if exact_len && typed.len() != target.len() {
        return false;
    }
    if typed.len() > target.len() {
        return false;
    }
    let target_is_uo_horn = target.windows(2).any(|w| {
        w[0].base == 'u' && w[0].mark == Mark::Horn && w[1].base == 'o' && w[1].mark == Mark::Horn
    });

    for (i, &tl) in typed.iter().enumerate() {
        let gl = target[i];
        if tl.base != gl.base {
            return false;
        }
        if tl.mark == gl.mark {
            continue;
        }
        if tl.mark == Mark::None {
            if exact_len {
                return false;
            }
            continue;
        }
        // Riêng uơ, ưo, ươ là tiền tố hợp lệ của nhóm ươ...
        if !exact_len && target_is_uo_horn && matches!(tl.base, 'u' | 'o') {
            continue;
        }
        return false;
    }
    true
}

fn is_abbr_d_consonants(letters: &[Letter]) -> Option<Verdict> {
    if letters.is_empty() {
        return None;
    }
    if letters[0].base == 'd' && letters[0].mark == Mark::Stroke {
        if letters.len() == 1 {
            return Some(Verdict::Plausible);
        }
        if letters[1..]
            .iter()
            .all(|l| !is_vowel_base(l.base) && l.mark == Mark::None)
        {
            return Some(Verdict::Valid);
        }
    }
    None
}

pub fn classify(letters: &[Letter], tone: Tone) -> Verdict {
    if letters.is_empty() {
        return Verdict::Plausible;
    }

    // Kiểm tra chữ viết tắt bắt đầu bằng `đ` chỉ gồm phụ âm (`đc`, `đk`, `ĐHQG`)
    if tone == Tone::None {
        if let Some(v) = is_abbr_d_consonants(letters) {
            return v;
        }
    }

    // Nếu đã có thanh điệu mà chưa có nguyên âm nào -> Invalid
    let has_vowel = letters.iter().any(|l| l.is_vowel());
    if tone != Tone::None && !has_vowel {
        return Verdict::Invalid;
    }

    // Kiểm tra Valid (khớp chính xác toàn bộ độ dài & dấu phụ & thanh)
    for &onset in ONSETS {
        let onset_letters = str_to_letters(onset);
        if letters.len() <= onset_letters.len() {
            continue;
        }
        if !prefix_compatible(&letters[..onset_letters.len()], &onset_letters, true) {
            continue;
        }
        let rest = &letters[onset_letters.len()..];
        for (rime, qu_only) in RIMES
            .iter()
            .map(|&r| (r, false))
            .chain(QU_ONLY_RIMES.iter().map(|&r| (r, true)))
        {
            if !is_valid_pair(onset, rime, qu_only) {
                continue;
            }
            let rime_letters = str_to_letters(rime);
            if prefix_compatible(rest, &rime_letters, true) && tone_allowed_for_rime(tone, rime) {
                return Verdict::Valid;
            }
        }
    }

    // Kiểm tra Plausible (là tiền tố tương thích của ít nhất một âm tiết Valid)
    for &onset in ONSETS {
        let onset_letters = str_to_letters(onset);
        if letters.len() <= onset_letters.len() {
            if prefix_compatible(letters, &onset_letters, false) {
                return Verdict::Plausible;
            }
            continue;
        }
        if !prefix_compatible(&letters[..onset_letters.len()], &onset_letters, true) {
            continue;
        }
        let rest = &letters[onset_letters.len()..];
        for (rime, qu_only) in RIMES
            .iter()
            .map(|&r| (r, false))
            .chain(QU_ONLY_RIMES.iter().map(|&r| (r, true)))
        {
            // `ă` chỉ là tiền tố của các vần `ăc`, `ăm`... nhưng vẫn kiểm tra qua các vần đầy đủ
            if !is_valid_pair(onset, rime, qu_only) {
                continue;
            }
            let rime_letters = str_to_letters(rime);
            if prefix_compatible(rest, &rime_letters, false) {
                if tone == Tone::None {
                    return Verdict::Plausible;
                }
                if !is_stop_coda(rime) || matches!(tone, Tone::Acute | Tone::DotBelow) {
                    return Verdict::Plausible;
                }
            }
        }
    }

    Verdict::Invalid
}

pub fn tone_index(letters: &[Letter], style: ToneStyle) -> Option<usize> {
    let mut vowels: Vec<usize> = letters
        .iter()
        .enumerate()
        .filter(|(_, l)| l.is_vowel())
        .map(|(i, _)| i)
        .collect();

    if vowels.is_empty() {
        return None;
    }

    // Loại bỏ `u` của `qu` và `i` của `gi` nếu sau nó còn nguyên âm
    if vowels.len() >= 2 && vowels[0] == 1 {
        let prev = letters[0];
        let first_v = letters[1];
        if ((prev.base == 'q' && first_v.base == 'u') || (prev.base == 'g' && first_v.base == 'i'))
            && first_v.mark == Mark::None
        {
            vowels.remove(0);
        }
    }

    if vowels.is_empty() {
        return None;
    }

    // Có dấu phụ: lấy chữ cuối cùng trong số đó (`ươ` -> `ơ`)
    if let Some(&idx) = vowels
        .iter()
        .rev()
        .find(|&&i| letters[i].mark != Mark::None)
    {
        return Some(idx);
    }

    if vowels.len() == 1 {
        return Some(vowels[0]);
    }

    let last_v = *vowels.last()?;
    let has_coda = last_v + 1 < letters.len();
    if has_coda {
        return Some(last_v);
    }

    if vowels.len() >= 3 {
        return Some(vowels[1]);
    }

    // 2 nguyên âm vần mở
    let v0 = letters[vowels[0]].base;
    let v1 = letters[vowels[1]].base;
    let is_oa_oe_uy = matches!((v0, v1), ('o', 'a') | ('o', 'e') | ('u', 'y'));

    if is_oa_oe_uy {
        match style {
            ToneStyle::Modern => Some(vowels[1]),
            ToneStyle::Traditional => Some(vowels[0]),
        }
    } else {
        Some(vowels[0])
    }
}

pub fn render(letters: &[Letter], tone: Tone, style: ToneStyle) -> String {
    let target = tone_index(letters, style);
    letters
        .iter()
        .enumerate()
        .map(|(i, &l)| l.to_char(if target == Some(i) { tone } else { Tone::None }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_word(s: &str) -> (Vec<Letter>, Tone) {
        let mut letters = Vec::new();
        let mut tone = Tone::None;
        for ch in s.chars() {
            let (l, t) = parse_char(ch).expect("valid char");
            if t != Tone::None {
                tone = t;
            }
            letters.push(l);
        }
        (letters, tone)
    }

    fn c(s: &str) -> Verdict {
        let (letters, tone) = parse_word(s);
        classify(&letters, tone)
    }

    #[test]
    fn classify_table() {
        for s in [
            "nước", "thuở", "quơ", "được", "giếng", "gì", "quýt", "khuỷu", "đắk", "krông", "đc",
            "yêu", "ủa",
        ] {
            assert_eq!(c(s), Verdict::Valid, "{s}");
        }
        for s in ["tieng", "ngh", "q", "ưo", "cac", "ă", "tiê"] {
            assert_eq!(c(s), Verdict::Plausible, "{s}");
        }
        for s in ["càc", "cáe", "ưh", "pz", "gê", "kà", "ễp", "bânn"] {
            assert_eq!(c(s), Verdict::Invalid, "{s}");
        }
    }

    #[test]
    fn tone_position() {
        let cases = [
            ("hoa", Tone::Grave, "hoà", "hòa"),
            ("hoan", Tone::Grave, "hoàn", "hoàn"),
            ("thuy", Tone::Acute, "thuý", "thúy"),
            ("toan", Tone::Acute, "toán", "toán"),
            ("quy", Tone::Acute, "quý", "quý"),
            ("gia", Tone::Grave, "già", "già"),
            ("mua", Tone::Grave, "mùa", "mùa"),
            ("ngoai", Tone::Grave, "ngoài", "ngoài"),
            ("thuơ", Tone::Hook, "thuở", "thuở"),
        ];
        for (raw, tone, modern, trad) in cases {
            let (letters, _) = parse_word(raw);
            assert_eq!(render(&letters, tone, ToneStyle::Modern), modern, "{raw}");
            assert_eq!(
                render(&letters, tone, ToneStyle::Traditional),
                trad,
                "{raw}"
            );
        }
    }
}
