//! Bộ máy xử lý phím theo từng từ (`Engine`, `Key`, `Edit`) với hợp đồng tối giản cho tầng OS.

use zeroize::Zeroize;

use crate::chars::{parse_char, Letter, Mark, Tone};
use crate::compose::{compose, Outcome};
use crate::config::{EngineConfig, InputMethod};
use crate::lexicon::{Lexicon, Winner};
use crate::macros::MacroTable;

const MAX_WORD_STROKES: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    Boundary(char),
    Restore,
}

pub struct Edit<'a> {
    pub delete: u8,
    pub insert: &'a str,
    pub consume: bool,
}

pub struct Engine {
    cfg: EngineConfig,
    lexicon: Lexicon,
    macros: MacroTable,
    strokes: Vec<char>,
    displayed: String,
    edit_buf: String,
    last_outcome: Outcome,
    last_tone: Tone,
    locked_reverted: bool,
    over_limit: bool,
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.clear_sensitive();
    }
}

impl Engine {
    pub fn new(cfg: EngineConfig) -> Self {
        Self {
            cfg,
            lexicon: Lexicon::new(),
            macros: MacroTable::new(),
            strokes: Vec::with_capacity(64),
            displayed: String::with_capacity(128),
            edit_buf: String::with_capacity(128),
            last_outcome: Outcome::Plausible,
            last_tone: Tone::None,
            locked_reverted: false,
            over_limit: false,
        }
    }

    pub fn set_word_override(&mut self, raw: &str, winner: Winner) {
        self.lexicon.set_override(raw, winner);
    }

    pub fn macros_mut(&mut self) -> &mut MacroTable {
        &mut self.macros
    }

    fn clear_sensitive(&mut self) {
        self.strokes.zeroize();
        self.displayed.zeroize();
        self.edit_buf.zeroize();
    }

    pub fn reset(&mut self) {
        self.clear_sensitive();
        self.last_outcome = Outcome::Plausible;
        self.last_tone = Tone::None;
        self.locked_reverted = false;
        self.over_limit = false;
    }

    pub fn set_config(&mut self, cfg: EngineConfig) {
        self.reset();
        self.cfg = cfg;
    }

    pub fn displayed(&self) -> &str {
        &self.displayed
    }

    pub fn is_idle(&self) -> bool {
        self.strokes.is_empty() && self.displayed.is_empty()
    }

    fn empty_edit(&self) -> Edit<'_> {
        Edit {
            delete: 0,
            insert: "",
            consume: false,
        }
    }

    fn diff_into_edit_buf(&mut self, new_text: &str) -> u8 {
        let common_bytes = common_prefix_bytes(&self.displayed, new_text);
        let delete_chars = self.displayed[common_bytes..].chars().count() as u8;
        self.edit_buf.zeroize();
        self.edit_buf.push_str(&new_text[common_bytes..]);
        delete_chars
    }

    pub fn press(&mut self, key: Key) -> Edit<'_> {
        if !self.cfg.enabled {
            self.reset();
            return self.empty_edit();
        }

        match key {
            Key::Boundary(_) => {
                if self.over_limit || self.strokes.is_empty() {
                    self.reset();
                    return self.empty_edit();
                }

                let raw: String = self.strokes.iter().collect();
                let macro_hit = if self.cfg.enable_macros {
                    self.macros
                        .resolve(&self.displayed)
                        .or_else(|| self.macros.resolve(&raw))
                        .map(str::to_string)
                } else {
                    None
                };

                let final_text = if let Some(expanded) = macro_hit {
                    expanded
                } else if !self.cfg.auto_restore_english {
                    self.displayed.clone()
                } else if self.locked_reverted {
                    if self.lexicon.english_wins(&raw) {
                        raw
                    } else {
                        self.displayed.clone()
                    }
                } else {
                    match self.last_outcome {
                        Outcome::Valid | Outcome::Reverted => {
                            if self.lexicon.english_wins(&raw) {
                                raw
                            } else {
                                self.displayed.clone()
                            }
                        }
                        Outcome::Plausible | Outcome::Literal => raw,
                    }
                };

                let delete = self.diff_into_edit_buf(&final_text);
                self.strokes.zeroize();
                self.displayed.zeroize();
                self.last_outcome = Outcome::Plausible;
                self.last_tone = Tone::None;
                self.locked_reverted = false;
                self.over_limit = false;

                Edit {
                    delete,
                    insert: &self.edit_buf,
                    consume: false,
                }
            }
            Key::Char(ch) => {
                if self.over_limit {
                    return self.empty_edit();
                }
                if self.strokes.len() >= MAX_WORD_STROKES {
                    self.reset();
                    self.over_limit = true;
                    return self.empty_edit();
                }

                self.strokes.push(ch);

                if self.locked_reverted {
                    self.displayed.push(ch);
                    self.last_outcome = Outcome::Reverted;
                    return self.empty_edit();
                }

                let res = compose(&self.strokes, &self.cfg);
                self.last_outcome = res.outcome;
                self.last_tone = res.tone;

                // Nếu chỉ nối thêm đúng ký tự `ch` vào cuối `displayed` -> không cần nuốt phím
                if res.text.len() == self.displayed.len() + ch.len_utf8()
                    && res.text.starts_with(&self.displayed)
                    && res.text.ends_with(ch)
                {
                    self.displayed.push(ch);
                    return self.empty_edit();
                }

                let delete = self.diff_into_edit_buf(&res.text);
                self.displayed.zeroize();
                self.displayed.push_str(&res.text);

                Edit {
                    delete,
                    insert: &self.edit_buf,
                    consume: true,
                }
            }
            Key::Backspace => {
                if self.over_limit || self.strokes.is_empty() {
                    return self.empty_edit();
                }

                self.displayed.pop();
                if self.displayed.is_empty() {
                    self.reset();
                    return self.empty_edit();
                }

                if self.locked_reverted || self.last_outcome == Outcome::Reverted {
                    self.locked_reverted = true;
                    self.last_outcome = Outcome::Reverted;
                    self.strokes.zeroize();
                    self.strokes.extend(self.displayed.chars());
                    return self.empty_edit();
                }

                if self.last_outcome == Outcome::Literal {
                    self.strokes.pop();
                    return self.empty_edit();
                }

                // Valid hoặc Plausible: mã hoá ngược từ `displayed` + giữ phím thanh nếu còn nguyên âm
                let kept_tone = self.last_tone;
                reverse_encode_into(&self.displayed, kept_tone, self.cfg, &mut self.strokes);
                self.last_tone = if self.strokes_have_vowel() {
                    kept_tone
                } else {
                    Tone::None
                };
                self.empty_edit()
            }
            Key::Restore => {
                if self.over_limit || self.strokes.is_empty() || self.locked_reverted {
                    return self.empty_edit();
                }
                let raw: String = self.strokes.iter().collect();
                if raw == self.displayed {
                    return self.empty_edit();
                }
                let delete = self.diff_into_edit_buf(&raw);
                self.displayed.zeroize();
                self.displayed.push_str(&raw);
                self.locked_reverted = true;
                self.last_outcome = Outcome::Reverted;
                self.last_tone = Tone::None;

                Edit {
                    delete,
                    insert: &self.edit_buf,
                    consume: true,
                }
            }
        }
    }

    fn strokes_have_vowel(&self) -> bool {
        self.strokes
            .iter()
            .any(|c| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y'))
    }
}

fn common_prefix_bytes(a: &str, b: &str) -> usize {
    let mut bytes = 0usize;
    for (ca, cb) in a.chars().zip(b.chars()) {
        if ca != cb {
            break;
        }
        bytes += ca.len_utf8();
    }
    bytes
}

fn tone_to_key(tone: Tone, method: InputMethod) -> Option<char> {
    match method {
        InputMethod::Telex => match tone {
            Tone::None => None,
            Tone::Acute => Some('s'),
            Tone::Grave => Some('f'),
            Tone::Hook => Some('r'),
            Tone::Tilde => Some('x'),
            Tone::DotBelow => Some('j'),
        },
        InputMethod::Vni => match tone {
            Tone::None => None,
            Tone::Acute => Some('1'),
            Tone::Grave => Some('2'),
            Tone::Hook => Some('3'),
            Tone::Tilde => Some('4'),
            Tone::DotBelow => Some('5'),
        },
    }
}

/// Mã hoá ngược chuỗi đang hiển thị thành `strokes` (cộng phím thanh nếu còn nguyên âm).
fn reverse_encode_into(displayed: &str, kept_tone: Tone, cfg: EngineConfig, out: &mut Vec<char>) {
    out.zeroize();
    let mut has_vowel = false;
    let mut active_tone = Tone::None;
    let mut letters: Vec<Letter> = Vec::with_capacity(displayed.chars().count());

    for ch in displayed.chars() {
        if let Some((l, t)) = parse_char(ch) {
            if l.is_vowel() {
                has_vowel = true;
            }
            if t != Tone::None {
                active_tone = t;
            }
            letters.push(l);
        } else {
            out.extend(displayed.chars());
            return;
        }
    }

    let mut i = 0usize;
    while i < letters.len() {
        let l = letters[i];
        let base_ch = if l.upper {
            l.base.to_ascii_uppercase()
        } else {
            l.base
        };

        // Cụm `ươ` -> viết `u o w` (Telex) hoặc `u o 7` (VNI)
        if l.base == 'u'
            && l.mark == Mark::Horn
            && i + 1 < letters.len()
            && letters[i + 1].base == 'o'
            && letters[i + 1].mark == Mark::Horn
        {
            let next_ch = if letters[i + 1].upper { 'O' } else { 'o' };
            out.push(if l.upper { 'U' } else { 'u' });
            out.push(next_ch);
            out.push(match cfg.method {
                InputMethod::Telex => 'w',
                InputMethod::Vni => '7',
            });
            i += 2;
            continue;
        }

        match (l.base, l.mark) {
            ('d', Mark::Stroke) => {
                out.push(base_ch);
                out.push(match cfg.method {
                    InputMethod::Telex => 'd',
                    InputMethod::Vni => '9',
                });
            }
            ('a', Mark::Breve) => {
                out.push(base_ch);
                out.push(match cfg.method {
                    InputMethod::Telex => 'w',
                    InputMethod::Vni => '8',
                });
            }
            ('a' | 'e' | 'o', Mark::Circumflex) => {
                out.push(base_ch);
                out.push(match cfg.method {
                    InputMethod::Telex => l.base,
                    InputMethod::Vni => '6',
                });
            }
            ('o' | 'u', Mark::Horn) => {
                out.push(base_ch);
                out.push(match cfg.method {
                    InputMethod::Telex => 'w',
                    InputMethod::Vni => '7',
                });
            }
            _ => {
                out.push(base_ch);
            }
        }
        i += 1;
    }

    let tone_to_push = if active_tone != Tone::None {
        active_tone
    } else if has_vowel {
        kept_tone
    } else {
        Tone::None
    };

    if let Some(tk) = tone_to_key(tone_to_push, cfg.method) {
        out.push(tk);
    }
}

/// Áp `Edit` lên màn hình giả; dùng cho test và playground.
/// `\u{8}` = Backspace, `\u{1b}` = Restore (`Esc`).
pub fn type_keys(engine: &mut Engine, keys: &str) -> String {
    let mut screen = String::new();
    for ch in keys.chars() {
        let key = match ch {
            '\u{8}' => Key::Backspace,
            '\u{1b}' => Key::Restore,
            c if c.is_ascii_alphanumeric() => Key::Char(c),
            c => Key::Boundary(c),
        };
        let ed = engine.press(key);
        for _ in 0..ed.delete {
            screen.pop();
        }
        screen.push_str(ed.insert);
        if !ed.consume {
            match key {
                Key::Char(c) | Key::Boundary(c) => screen.push(c),
                Key::Backspace => {
                    screen.pop();
                }
                Key::Restore => {}
            }
        }
    }
    screen
}
