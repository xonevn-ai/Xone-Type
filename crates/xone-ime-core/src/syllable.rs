//! Bảng âm tiết tiếng Việt, phân loại Valid/Plausible/Invalid và đặt dấu thanh.
//! Dùng bảng tĩnh dựng một lần và lọc vần theo chữ cái đầu, không cấp phát bộ nhớ trong `classify`.

use std::sync::OnceLock;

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

struct OnsetEntry {
    letters: Vec<Letter>,
    valid_rimes_by_vowel: [Vec<usize>; 6], // a, e, i, o, u, y
}

struct RimeEntry {
    letters: Vec<Letter>,
    stop_coda: bool,
    has_uo_horn: bool,
}

struct StaticTables {
    onsets: Vec<OnsetEntry>,
    rimes: Vec<RimeEntry>,
}

fn vowel_bucket(base: char) -> Option<usize> {
    match base {
        'a' => Some(0),
        'e' => Some(1),
        'i' => Some(2),
        'o' => Some(3),
        'u' => Some(4),
        'y' => Some(5),
        _ => None,
    }
}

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
        "gi" => {
            if first_rime == Some('i') {
                return false;
            }
        }
        "qu" => {
            if matches!(first_rime, Some('u' | 'ư')) {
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

fn tables() -> &'static StaticTables {
    static TABLES: OnceLock<StaticTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut rimes = Vec::with_capacity(RIMES.len() + QU_ONLY_RIMES.len());
        let all_rime_strs: Vec<(&str, bool)> = RIMES
            .iter()
            .map(|&r| (r, false))
            .chain(QU_ONLY_RIMES.iter().map(|&r| (r, true)))
            .collect();

        for &(rime, _) in &all_rime_strs {
            let letters = str_to_letters(rime);
            let has_uo_horn = letters.windows(2).any(|w| {
                w[0].base == 'u'
                    && w[0].mark == Mark::Horn
                    && w[1].base == 'o'
                    && w[1].mark == Mark::Horn
            });
            rimes.push(RimeEntry {
                letters,
                stop_coda: is_stop_coda(rime),
                has_uo_horn,
            });
        }

        let mut onsets = Vec::with_capacity(ONSETS.len());
        for &onset in ONSETS {
            let mut buckets: [Vec<usize>; 6] = Default::default();
            for (r_idx, &(rime, qu_only)) in all_rime_strs.iter().enumerate() {
                if !is_valid_pair(onset, rime, qu_only) {
                    continue;
                }
                if let Some(first_letter) = rimes[r_idx].letters.first() {
                    if let Some(b) = vowel_bucket(first_letter.base) {
                        buckets[b].push(r_idx);
                    }
                }
            }
            onsets.push(OnsetEntry {
                letters: str_to_letters(onset),
                valid_rimes_by_vowel: buckets,
            });
        }

        StaticTables { onsets, rimes }
    })
}

fn is_vowel_base(base: char) -> bool {
    matches!(base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

fn prefix_compatible(
    typed: &[Letter],
    target: &[Letter],
    target_has_uo_horn: bool,
    exact_len: bool,
) -> bool {
    if exact_len && typed.len() != target.len() {
        return false;
    }
    if typed.len() > target.len() {
        return false;
    }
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
        if !exact_len && target_has_uo_horn && matches!(tl.base, 'u' | 'o') {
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

    if tone == Tone::None {
        if let Some(v) = is_abbr_d_consonants(letters) {
            return v;
        }
    }

    let has_vowel = letters.iter().any(|l| l.is_vowel());
    if tone != Tone::None && !has_vowel {
        return Verdict::Invalid;
    }

    let tbl = tables();

    // 1. Kiểm tra Valid (không cấp phát bộ nhớ)
    for onset in &tbl.onsets {
        let olen = onset.letters.len();
        if letters.len() <= olen {
            continue;
        }
        if !prefix_compatible(&letters[..olen], &onset.letters, false, true) {
            continue;
        }
        let rest = &letters[olen..];
        let Some(b) = vowel_bucket(rest[0].base) else {
            continue;
        };
        for &r_idx in &onset.valid_rimes_by_vowel[b] {
            let rime = &tbl.rimes[r_idx];
            if prefix_compatible(rest, &rime.letters, false, true)
                && (!rime.stop_coda || matches!(tone, Tone::Acute | Tone::DotBelow))
            {
                return Verdict::Valid;
            }
        }
    }

    // 2. Kiểm tra Plausible (không cấp phát bộ nhớ)
    for onset in &tbl.onsets {
        let olen = onset.letters.len();
        if letters.len() <= olen {
            if prefix_compatible(letters, &onset.letters, false, false) {
                return Verdict::Plausible;
            }
            continue;
        }
        if !prefix_compatible(&letters[..olen], &onset.letters, false, true) {
            continue;
        }
        let rest = &letters[olen..];
        let Some(b) = vowel_bucket(rest[0].base) else {
            continue;
        };
        for &r_idx in &onset.valid_rimes_by_vowel[b] {
            let rime = &tbl.rimes[r_idx];
            if prefix_compatible(rest, &rime.letters, rime.has_uo_horn, false)
                && (tone == Tone::None
                    || !rime.stop_coda
                    || matches!(tone, Tone::Acute | Tone::DotBelow))
            {
                return Verdict::Plausible;
            }
        }
    }

    Verdict::Invalid
}

pub fn tone_index(letters: &[Letter], style: ToneStyle) -> Option<usize> {
    let mut vowels = [0usize; 8];
    let mut vlen = 0usize;
    for (i, l) in letters.iter().enumerate() {
        if l.is_vowel() && vlen < vowels.len() {
            vowels[vlen] = i;
            vlen += 1;
        }
    }

    if vlen == 0 {
        return None;
    }

    let mut start = 0usize;
    if vlen >= 2 && vowels[0] == 1 {
        let prev = letters[0];
        let first_v = letters[1];
        if ((prev.base == 'q' && first_v.base == 'u') || (prev.base == 'g' && first_v.base == 'i'))
            && first_v.mark == Mark::None
        {
            start = 1;
        }
    }

    let slice = &vowels[start..vlen];
    if slice.is_empty() {
        return None;
    }

    if let Some(&idx) = slice.iter().rev().find(|&&i| letters[i].mark != Mark::None) {
        return Some(idx);
    }

    if slice.len() == 1 {
        return Some(slice[0]);
    }

    let last_v = *slice.last()?;
    if last_v + 1 < letters.len() {
        return Some(last_v);
    }

    if slice.len() >= 3 {
        return Some(slice[1]);
    }

    let v0 = letters[slice[0]].base;
    let v1 = letters[slice[1]].base;
    let is_oa_oe_uy = matches!((v0, v1), ('o', 'a') | ('o', 'e') | ('u', 'y'));

    if is_oa_oe_uy {
        match style {
            ToneStyle::Modern => Some(slice[1]),
            ToneStyle::Traditional => Some(slice[0]),
        }
    } else {
        Some(slice[0])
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
        for s in [
            "càc", "cáe", "ưh", "pz", "gê", "kà", "ễp", "bânn", "giì", "quu",
        ] {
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
