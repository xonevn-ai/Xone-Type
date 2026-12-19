//! Dựng lại âm tiết tiếng Việt từ chuỗi phím thô (`compose`).

use zeroize::Zeroize;

use crate::chars::{Letter, Mark, Tone};
use crate::config::{EngineConfig, InputMethod};
use crate::syllable::{classify, render, Verdict};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Valid,
    Plausible,
    Literal,
    Reverted,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Composed {
    pub text: String,
    pub outcome: Outcome,
    pub letters: Vec<Letter>,
    pub tone: Tone,
}

impl Drop for Composed {
    fn drop(&mut self) {
        self.text.zeroize();
        self.letters.zeroize();
    }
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

fn is_qu_u(letters: &[Letter], idx: usize) -> bool {
    idx == 1 && letters[0].base == 'q' && letters[1].base == 'u'
}

/// Chuẩn hoá cụm `uo` có móc (không tính `u` của `qu`) trước khi phân loại/hiển thị.
fn normalize_uo_horn(letters: &mut [Letter], explicit_u_horn: bool) {
    for i in 0..letters.len().saturating_sub(1) {
        if is_qu_u(letters, i) {
            continue;
        }
        if letters[i].base == 'u'
            && letters[i + 1].base == 'o'
            && (letters[i].mark == Mark::Horn || letters[i + 1].mark == Mark::Horn)
        {
            let has_trailing = i + 2 < letters.len();
            if has_trailing {
                letters[i].mark = Mark::Horn;
                letters[i + 1].mark = Mark::Horn;
            } else if !explicit_u_horn {
                letters[i].mark = Mark::None;
                letters[i + 1].mark = Mark::Horn;
            }
        }
    }
}

fn classify_normalized(letters: &[Letter], tone: Tone, explicit_u_horn: bool) -> Verdict {
    if letters.len() <= 32 {
        let mut buf = [Letter::plain('a'); 32];
        let len = letters.len();
        buf[..len].copy_from_slice(letters);
        normalize_uo_horn(&mut buf[..len], explicit_u_horn);
        classify(&buf[..len], tone)
    } else {
        let mut norm = letters.to_vec();
        normalize_uo_horn(&mut norm, explicit_u_horn);
        classify(&norm, tone)
    }
}

pub fn compose(strokes: &[char], cfg: &EngineConfig) -> Composed {
    let raw_text: String = strokes.iter().collect();

    if strokes.is_empty() {
        return Composed {
            text: String::new(),
            outcome: Outcome::Plausible,
            letters: Vec::new(),
            tone: Tone::None,
        };
    }

    if strokes.iter().any(|c| !c.is_ascii_alphanumeric()) {
        return compose_literal(strokes, &raw_text);
    }

    compose_with_method(strokes, cfg, &raw_text)
}

fn compose_literal(strokes: &[char], raw_text: &str) -> Composed {
    Composed {
        text: raw_text.to_string(),
        outcome: Outcome::Literal,
        letters: strokes.iter().map(|&c| Letter::plain(c)).collect(),
        tone: Tone::None,
    }
}

fn push_quick_consonant_start(letters: &mut Vec<Letter>, ch: char) -> bool {
    let upper = ch.is_ascii_uppercase();
    match ch.to_ascii_lowercase() {
        'f' => {
            letters.push(Letter::new('p', Mark::None, upper));
            letters.push(Letter::new('h', Mark::None, false));
            true
        }
        'j' => {
            letters.push(Letter::new('g', Mark::None, upper));
            letters.push(Letter::new('i', Mark::None, false));
            true
        }
        'w' => {
            letters.push(Letter::new('q', Mark::None, upper));
            letters.push(Letter::new('u', Mark::None, false));
            true
        }
        _ => false,
    }
}

fn push_quick_consonant_end(letters: &mut Vec<Letter>, ch: char) -> bool {
    let Some(&prev) = letters.last() else {
        return false;
    };
    if !prev.is_vowel() {
        return false;
    }
    let upper = ch.is_ascii_uppercase();
    match ch.to_ascii_lowercase() {
        'g' => {
            letters.push(Letter::new('n', Mark::None, upper));
            letters.push(Letter::new('g', Mark::None, upper));
            true
        }
        'h' => {
            letters.push(Letter::new('n', Mark::None, upper));
            letters.push(Letter::new('h', Mark::None, upper));
            true
        }
        'k' => {
            if prev.base == 'a' && prev.mark == Mark::Breve {
                return false;
            }
            letters.push(Letter::new('c', Mark::None, upper));
            letters.push(Letter::new('h', Mark::None, upper));
            true
        }
        _ => false,
    }
}

fn compose_with_method(strokes: &[char], cfg: &EngineConfig, raw_text: &str) -> Composed {
    let mut letters: Vec<Letter> = Vec::with_capacity(strokes.len() + 2);
    let mut tone = Tone::None;
    let mut locked = false;
    let mut explicit_u_horn = false;
    let mut standalone_w_idx: Option<usize> = None;
    let mut expanded_start = false;
    let mut prev_key_lower: Option<char> = None;

    for &ch in strokes {
        let lower = ch.to_ascii_lowercase();
        let is_adjacent_repeat = prev_key_lower == Some(lower);

        // Nếu đang khoá (Reverted): bỏ qua dấu phụ, vẫn cho phép đặt thanh chỉ khi kết quả là Valid
        if locked {
            let has_vowel = letters.iter().any(|l| l.is_vowel());
            if has_vowel && tone == Tone::None {
                let tone_key = match cfg.method {
                    InputMethod::Telex => telex_tone(lower),
                    InputMethod::Vni => vni_tone(lower),
                };
                if let Some(t) = tone_key {
                    if t != Tone::None
                        && classify_normalized(&letters, t, explicit_u_horn) == Verdict::Valid
                    {
                        tone = t;
                        prev_key_lower = Some(lower);
                        continue;
                    }
                }
            }
            letters.push(Letter::plain(ch));
            prev_key_lower = Some(lower);
            continue;
        }

        // Tốc ký phụ âm đầu
        if letters.is_empty()
            && cfg.quick_consonant_start
            && push_quick_consonant_start(&mut letters, ch)
        {
            expanded_start = true;
            prev_key_lower = Some(lower);
            continue;
        }

        // Chữ thứ hai của tốc ký đầu từ viết hoa nếu phím chữ kế tiếp viết hoa
        if expanded_start && letters.len() == 2 && letters[0].upper && ch.is_ascii_uppercase() {
            letters[1].upper = true;
        }

        let current_verdict = classify_normalized(&letters, tone, explicit_u_horn);
        if current_verdict == Verdict::Invalid {
            return compose_literal(strokes, raw_text);
        }

        let has_vowel = letters.iter().any(|l| l.is_vowel());

        // 1. Phím thanh khi đã có nguyên âm
        if has_vowel {
            let tone_key = match cfg.method {
                InputMethod::Telex => telex_tone(lower),
                InputMethod::Vni => vni_tone(lower),
            };
            if let Some(t) = tone_key {
                if t == Tone::None {
                    if tone != Tone::None {
                        tone = Tone::None;
                        prev_key_lower = Some(lower);
                        continue;
                    }
                    letters.push(Letter::plain(ch));
                    prev_key_lower = Some(lower);
                    continue;
                }
                if tone == t {
                    if is_adjacent_repeat {
                        tone = Tone::None;
                        letters.push(Letter::plain(ch));
                        locked = true;
                    } else {
                        letters.push(Letter::plain(ch));
                    }
                    prev_key_lower = Some(lower);
                    continue;
                }
                if classify_normalized(&letters, t, explicit_u_horn) != Verdict::Invalid {
                    tone = t;
                    prev_key_lower = Some(lower);
                    continue;
                }
                letters.push(Letter::plain(ch));
                prev_key_lower = Some(lower);
                continue;
            }
        }

        match cfg.method {
            InputMethod::Telex => {
                // 2. `d` khi chữ đầu là `d/đ`
                if lower == 'd' && !letters.is_empty() && letters[0].base == 'd' {
                    if letters[0].mark == Mark::Stroke {
                        if is_adjacent_repeat {
                            letters[0].mark = Mark::None;
                            letters.push(Letter::plain(ch));
                            locked = true;
                        } else {
                            letters.push(Letter::plain(ch));
                        }
                        prev_key_lower = Some(lower);
                        continue;
                    }
                    if letters[0].mark == Mark::None {
                        let mut trial = letters.clone();
                        trial[0].mark = Mark::Stroke;
                        if classify_normalized(&trial, tone, explicit_u_horn) != Verdict::Invalid {
                            letters = trial;
                            prev_key_lower = Some(lower);
                            continue;
                        }
                    }
                }

                // 3. Phím dấu phụ mũ: `a`, `e`, `o`
                if matches!(lower, 'a' | 'e' | 'o')
                    && try_circumflex(
                        &mut letters,
                        lower,
                        ch,
                        tone,
                        explicit_u_horn,
                        is_adjacent_repeat,
                        &mut locked,
                    )
                {
                    prev_key_lower = Some(lower);
                    continue;
                }

                // 4. Phím `w`
                if lower == 'w'
                    && try_telex_w(
                        &mut letters,
                        ch,
                        tone,
                        is_adjacent_repeat,
                        &mut explicit_u_horn,
                        &mut standalone_w_idx,
                        &mut locked,
                    )
                {
                    prev_key_lower = Some(lower);
                    continue;
                }
            }
            InputMethod::Vni => match lower {
                '6' => {
                    let mut applied = false;
                    for target in ['a', 'e', 'o'] {
                        if try_circumflex(
                            &mut letters,
                            target,
                            ch,
                            tone,
                            explicit_u_horn,
                            is_adjacent_repeat,
                            &mut locked,
                        ) {
                            applied = true;
                            break;
                        }
                    }
                    if applied {
                        prev_key_lower = Some(lower);
                        continue;
                    }
                }
                '7' => {
                    if try_vni_horn(
                        &mut letters,
                        ch,
                        tone,
                        is_adjacent_repeat,
                        &mut explicit_u_horn,
                        &mut locked,
                    ) {
                        prev_key_lower = Some(lower);
                        continue;
                    }
                }
                '8' => {
                    if try_vni_breve(
                        &mut letters,
                        ch,
                        tone,
                        explicit_u_horn,
                        is_adjacent_repeat,
                        &mut locked,
                    ) {
                        prev_key_lower = Some(lower);
                        continue;
                    }
                }
                '9' if !letters.is_empty() && letters[0].base == 'd' => {
                    if letters[0].mark == Mark::Stroke {
                        if is_adjacent_repeat {
                            letters[0].mark = Mark::None;
                            letters.push(Letter::plain(ch));
                            locked = true;
                        } else {
                            letters.push(Letter::plain(ch));
                        }
                        prev_key_lower = Some(lower);
                        continue;
                    }
                    if letters[0].mark == Mark::None {
                        let mut trial = letters.clone();
                        trial[0].mark = Mark::Stroke;
                        if classify_normalized(&trial, tone, explicit_u_horn) != Verdict::Invalid {
                            letters = trial;
                            prev_key_lower = Some(lower);
                            continue;
                        }
                    }
                }
                _ => {}
            },
        }

        // Tốc ký phụ âm cuối (`g -> ng`, `h -> nh`, `k -> ch`)
        if cfg.quick_consonant_end && push_quick_consonant_end(&mut letters, ch) {
            prev_key_lower = Some(lower);
            continue;
        }

        // Nối chữ thường
        letters.push(Letter::plain(ch));
        prev_key_lower = Some(lower);
    }

    if locked {
        return Composed {
            text: render(&letters, tone, cfg.tone_style),
            outcome: Outcome::Reverted,
            letters,
            tone,
        };
    }

    normalize_uo_horn(&mut letters, explicit_u_horn);
    let verdict = classify(&letters, tone);
    match verdict {
        Verdict::Invalid => compose_literal(strokes, raw_text),
        Verdict::Valid => Composed {
            text: render(&letters, tone, cfg.tone_style),
            outcome: Outcome::Valid,
            letters,
            tone,
        },
        Verdict::Plausible => Composed {
            text: render(&letters, tone, cfg.tone_style),
            outcome: Outcome::Plausible,
            letters,
            tone,
        },
    }
}

fn try_circumflex(
    letters: &mut Vec<Letter>,
    target: char,
    raw_ch: char,
    tone: Tone,
    explicit_u_horn: bool,
    is_adjacent_repeat: bool,
    locked: &mut bool,
) -> bool {
    for i in (0..letters.len()).rev() {
        if letters[i].base != target {
            continue;
        }
        if letters[i].mark == Mark::Circumflex {
            if is_adjacent_repeat {
                letters[i].mark = Mark::None;
                letters.push(Letter::plain(raw_ch));
                *locked = true;
                return true;
            }
            return false;
        }
        if letters[i].mark == Mark::None {
            let mut trial = letters.clone();
            trial[i].mark = Mark::Circumflex;
            if classify_normalized(&trial, tone, explicit_u_horn) != Verdict::Invalid {
                *letters = trial;
                return true;
            }
        }
    }
    false
}

fn try_vni_breve(
    letters: &mut Vec<Letter>,
    raw_ch: char,
    tone: Tone,
    explicit_u_horn: bool,
    is_adjacent_repeat: bool,
    locked: &mut bool,
) -> bool {
    for i in (0..letters.len()).rev() {
        if letters[i].base != 'a' {
            continue;
        }
        if letters[i].mark == Mark::Breve {
            if is_adjacent_repeat {
                letters[i].mark = Mark::None;
                letters.push(Letter::plain(raw_ch));
                *locked = true;
                return true;
            }
            return false;
        }
        if letters[i].mark == Mark::None {
            let mut trial = letters.clone();
            trial[i].mark = Mark::Breve;
            if classify_normalized(&trial, tone, explicit_u_horn) != Verdict::Invalid {
                *letters = trial;
                return true;
            }
        }
    }
    false
}

fn try_vni_horn(
    letters: &mut Vec<Letter>,
    raw_ch: char,
    tone: Tone,
    is_adjacent_repeat: bool,
    explicit_u_horn: &mut bool,
    locked: &mut bool,
) -> bool {
    for i in (0..letters.len().saturating_sub(1)).rev() {
        if is_qu_u(letters, i) {
            continue;
        }
        if letters[i].base == 'u' && letters[i + 1].base == 'o' {
            if letters[i].mark == Mark::Horn && letters[i + 1].mark == Mark::Horn {
                if is_adjacent_repeat {
                    letters[i].mark = Mark::None;
                    letters[i + 1].mark = Mark::None;
                    letters.push(Letter::plain(raw_ch));
                    *locked = true;
                    return true;
                }
                return false;
            }
            let u_was_unmarked = letters[i].mark == Mark::None;
            let mut trial = letters.clone();
            trial[i].mark = Mark::Horn;
            trial[i + 1].mark = Mark::Horn;
            let new_explicit = if u_was_unmarked {
                false
            } else {
                *explicit_u_horn
            };
            if classify_normalized(&trial, tone, new_explicit) != Verdict::Invalid {
                *letters = trial;
                if u_was_unmarked {
                    *explicit_u_horn = false;
                }
                return true;
            }
        }
    }

    for i in (0..letters.len()).rev() {
        if !letters[i].is_vowel() {
            continue;
        }
        match (letters[i].base, letters[i].mark) {
            ('o', Mark::Horn) | ('u', Mark::Horn) => {
                if is_adjacent_repeat {
                    letters[i].mark = Mark::None;
                    letters.push(Letter::plain(raw_ch));
                    *locked = true;
                    return true;
                }
                return false;
            }
            ('o', Mark::None) => {
                let mut trial = letters.clone();
                trial[i].mark = Mark::Horn;
                if classify_normalized(&trial, tone, *explicit_u_horn) != Verdict::Invalid {
                    *letters = trial;
                    return true;
                }
            }
            ('u', Mark::None) => {
                if is_qu_u(letters, i) {
                    continue;
                }
                let mut trial = letters.clone();
                trial[i].mark = Mark::Horn;
                if classify_normalized(&trial, tone, true) != Verdict::Invalid {
                    *letters = trial;
                    *explicit_u_horn = true;
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn try_telex_w(
    letters: &mut Vec<Letter>,
    raw_ch: char,
    tone: Tone,
    is_adjacent_repeat: bool,
    explicit_u_horn: &mut bool,
    standalone_w_idx: &mut Option<usize>,
    locked: &mut bool,
) -> bool {
    if let Some(idx) = *standalone_w_idx {
        if idx + 1 == letters.len()
            && letters[idx].base == 'u'
            && letters[idx].mark == Mark::Horn
            && is_adjacent_repeat
        {
            letters[idx] = Letter::plain(if letters[idx].upper { 'W' } else { 'w' });
            *locked = true;
            return true;
        }
    }

    for i in (0..letters.len().saturating_sub(1)).rev() {
        if is_qu_u(letters, i) {
            continue;
        }
        if letters[i].base == 'u' && letters[i + 1].base == 'o' {
            if letters[i].mark == Mark::Horn && letters[i + 1].mark == Mark::Horn {
                if is_adjacent_repeat {
                    letters[i].mark = Mark::None;
                    letters[i + 1].mark = Mark::None;
                    letters.push(Letter::plain(raw_ch));
                    *locked = true;
                    return true;
                }
                return false;
            }
            let u_was_unmarked = letters[i].mark == Mark::None;
            let mut trial = letters.clone();
            trial[i].mark = Mark::Horn;
            trial[i + 1].mark = Mark::Horn;
            let new_explicit = if u_was_unmarked {
                false
            } else {
                *explicit_u_horn
            };
            if classify_normalized(&trial, tone, new_explicit) != Verdict::Invalid {
                *letters = trial;
                if u_was_unmarked {
                    *explicit_u_horn = false;
                }
                return true;
            }
        }
    }

    for i in (0..letters.len()).rev() {
        if !letters[i].is_vowel() {
            continue;
        }
        match (letters[i].base, letters[i].mark) {
            ('a', Mark::Breve) | ('o', Mark::Horn) | ('u', Mark::Horn) => {
                if is_adjacent_repeat {
                    letters[i].mark = Mark::None;
                    letters.push(Letter::plain(raw_ch));
                    *locked = true;
                    return true;
                }
                return false;
            }
            ('a', Mark::None) => {
                let mut trial = letters.clone();
                trial[i].mark = Mark::Breve;
                if classify_normalized(&trial, tone, *explicit_u_horn) != Verdict::Invalid {
                    *letters = trial;
                    return true;
                }
            }
            ('o', Mark::None) => {
                let mut trial = letters.clone();
                trial[i].mark = Mark::Horn;
                if classify_normalized(&trial, tone, *explicit_u_horn) != Verdict::Invalid {
                    *letters = trial;
                    return true;
                }
            }
            ('u', Mark::None) => {
                if is_qu_u(letters, i) {
                    continue;
                }
                let mut trial = letters.clone();
                trial[i].mark = Mark::Horn;
                if classify_normalized(&trial, tone, true) != Verdict::Invalid {
                    *letters = trial;
                    *explicit_u_horn = true;
                    return true;
                }
            }
            _ => {}
        }
    }

    let has_vowel = letters.iter().any(|l| l.is_vowel());
    if !has_vowel {
        let mut trial = letters.clone();
        trial.push(Letter::new('u', Mark::Horn, raw_ch.is_ascii_uppercase()));
        if classify_normalized(&trial, tone, true) != Verdict::Invalid {
            *standalone_w_idx = Some(letters.len());
            *letters = trial;
            *explicit_u_horn = true;
            return true;
        }
    }

    false
}
