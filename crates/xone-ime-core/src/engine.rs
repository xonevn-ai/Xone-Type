//! Bộ máy xử lý phím theo từng từ (`Engine`, `Key`, `Edit`) với hợp đồng tối giản cho tầng OS.

use zeroize::{Zeroize, Zeroizing};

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
    after_whitespace_or_start: bool,
    /// Từ đang gõ có bắt đầu sau khoảng trắng/đầu ô không; dùng khi người dùng xoá hết từ rồi gõ `:ten`.
    word_after_whitespace: bool,
    colon_emoji_armed: bool,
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
            after_whitespace_or_start: true,
            word_after_whitespace: true,
            colon_emoji_armed: false,
        }
    }

    pub fn set_word_override(&mut self, raw: &str, winner: Winner) {
        self.lexicon.set_override(raw, winner);
    }

    pub fn clear_word_override(&mut self, raw: &str) {
        self.lexicon.clear_override(raw);
    }

    pub fn replace_word_overrides<I, S>(&mut self, items: I)
    where
        I: IntoIterator<Item = (S, Winner)>,
        S: AsRef<str>,
    {
        self.lexicon.clear_overrides();
        for (raw, winner) in items {
            self.lexicon.set_override(raw.as_ref(), winner);
        }
    }

    pub fn macros_mut(&mut self) -> &mut MacroTable {
        &mut self.macros
    }

    fn clear_sensitive(&mut self) {
        self.strokes.zeroize();
        self.displayed.zeroize();
        self.edit_buf.zeroize();
    }

    fn clear_word_state(&mut self, after_whitespace: bool) {
        self.strokes.zeroize();
        self.displayed.zeroize();
        self.last_outcome = Outcome::Plausible;
        self.last_tone = Tone::None;
        self.locked_reverted = false;
        self.over_limit = false;
        self.after_whitespace_or_start = after_whitespace;
        self.colon_emoji_armed = false;
    }

    pub fn reset(&mut self) {
        self.clear_sensitive();
        self.last_outcome = Outcome::Plausible;
        self.last_tone = Tone::None;
        self.locked_reverted = false;
        self.over_limit = false;
        self.after_whitespace_or_start = true;
        self.colon_emoji_armed = false;
    }

    pub fn set_config(&mut self, cfg: EngineConfig) {
        self.reset();
        self.cfg = cfg;
    }

    /// Bật/tắt riêng mã tắt `:ten` theo ứng dụng đang hoạt động (ví dụ tắt trong Terminal).
    pub fn set_emoji_shortcodes_enabled(&mut self, enabled: bool) {
        self.cfg.enable_emoji_shortcodes = enabled;
        if !enabled {
            self.colon_emoji_armed = false;
        }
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

    /// Xử lý một phím. Tầng OS phải gọi `reset()` khi mất focus hoặc đổi ô nhập.
    pub fn press(&mut self, key: Key) -> Edit<'_> {
        self.edit_buf.zeroize();

        if !self.cfg.enabled {
            self.reset();
            return self.empty_edit();
        }

        match key {
            Key::Boundary(boundary_ch) => {
                if self.over_limit || self.strokes.is_empty() {
                    let was_after_space = self.after_whitespace_or_start;
                    self.reset();
                    if boundary_ch == ':' && was_after_space && self.cfg.enable_emoji_shortcodes {
                        self.colon_emoji_armed = true;
                        self.after_whitespace_or_start = false;
                    } else {
                        self.after_whitespace_or_start = boundary_ch.is_whitespace();
                    }
                    return self.empty_edit();
                }

                let raw = Zeroizing::new(self.strokes.iter().collect::<String>());
                let macro_hit = if self.cfg.enable_macros {
                    self.macros
                        .resolve(&self.displayed)
                        .or_else(|| self.macros.resolve(&raw))
                        .map(|s| Zeroizing::new(s.to_string()))
                } else {
                    None
                };

                if macro_hit.is_none()
                    && self.cfg.enable_emoji_shortcodes
                    && self.colon_emoji_armed
                    && !self.locked_reverted
                {
                    if let Some(emoji) = xone_symbols::lookup_shortcode(&raw) {
                        let delete = (1usize + self.displayed.chars().count()) as u8;
                        self.edit_buf.zeroize();
                        self.edit_buf.push_str(emoji.glyph);
                        self.clear_word_state(boundary_ch.is_whitespace());
                        // `:ten:` (thói quen từ Slack, Discord): nuốt dấu `:` đóng để không còn sót.
                        return Edit {
                            delete,
                            insert: &self.edit_buf,
                            consume: boundary_ch == ':',
                        };
                    }
                }

                let final_text = if let Some(expanded) = macro_hit {
                    expanded
                } else if !self.cfg.auto_restore_english {
                    Zeroizing::new(self.displayed.clone())
                } else if self.locked_reverted {
                    if self.lexicon.english_wins(&raw) {
                        Zeroizing::new((*raw).clone())
                    } else {
                        Zeroizing::new(self.displayed.clone())
                    }
                } else {
                    match self.last_outcome {
                        Outcome::Valid | Outcome::Reverted => {
                            if self.lexicon.english_wins(&raw) {
                                Zeroizing::new((*raw).clone())
                            } else {
                                Zeroizing::new(self.displayed.clone())
                            }
                        }
                        Outcome::Plausible | Outcome::Literal => Zeroizing::new((*raw).clone()),
                    }
                };

                let delete = self.diff_into_edit_buf(&final_text);
                self.clear_word_state(boundary_ch.is_whitespace());

                Edit {
                    delete,
                    insert: &self.edit_buf,
                    consume: false,
                }
            }
            Key::Char(ch) => {
                if self.strokes.is_empty() && !self.over_limit {
                    self.word_after_whitespace = self.after_whitespace_or_start;
                }
                self.after_whitespace_or_start = false;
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
                if self.last_tone != Tone::None
                    && extract_tone(&self.displayed) == Tone::None
                    && res.outcome == Outcome::Literal
                {
                    self.locked_reverted = true;
                    self.last_outcome = Outcome::Reverted;
                    self.displayed.push(ch);
                    self.strokes.zeroize();
                    self.strokes.extend(self.displayed.chars());
                    return self.empty_edit();
                }

                self.last_outcome = res.outcome;
                self.last_tone = res.tone;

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
                    if self.colon_emoji_armed {
                        self.colon_emoji_armed = false;
                        self.after_whitespace_or_start = true;
                    }
                    return self.empty_edit();
                }

                self.displayed.pop();
                if self.displayed.is_empty() {
                    let armed = self.colon_emoji_armed;
                    self.reset();
                    self.colon_emoji_armed = armed;
                    self.after_whitespace_or_start = self.word_after_whitespace;
                    return self.empty_edit();
                }

                // Nếu chưa locked_reverted, thử bỏ phím cuối của strokes trước khi mã hoá ngược
                if !self.locked_reverted && !self.strokes.is_empty() {
                    let popped = self.strokes.pop();
                    let trial = compose(&self.strokes, &self.cfg);
                    if trial.text == self.displayed {
                        self.last_outcome = trial.outcome;
                        self.last_tone = trial.tone;
                        return self.empty_edit();
                    }
                    if let Some(c) = popped {
                        self.strokes.push(c);
                    }
                }

                // Một luật chung duy nhất: mã hoá ngược -> compose -> so các chữ kèm dấu phụ (bỏ qua thanh)
                let kept_tone = self.last_tone;
                reverse_encode_into(&self.displayed, kept_tone, self.cfg, &mut self.strokes);
                let res = compose(&self.strokes, &self.cfg);

                if letters_match_ignoring_tone(&res.letters, &self.displayed) {
                    self.last_outcome = res.outcome;
                    self.last_tone = res.tone;
                    self.locked_reverted = false;
                } else {
                    self.strokes.zeroize();
                    self.strokes.extend(self.displayed.chars());
                    self.locked_reverted = true;
                    self.last_outcome = Outcome::Reverted;
                    self.last_tone = extract_tone(&self.displayed);
                }

                self.empty_edit()
            }
            Key::Restore => {
                if self.over_limit || self.strokes.is_empty() || self.locked_reverted {
                    self.colon_emoji_armed = false;
                    return self.empty_edit();
                }
                let raw = Zeroizing::new(self.strokes.iter().collect::<String>());
                if *raw == self.displayed {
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

fn letters_match_ignoring_tone(letters: &[Letter], displayed: &str) -> bool {
    let mut count = 0usize;
    for (i, ch) in displayed.chars().enumerate() {
        let Some((dl, _)) = parse_char(ch) else {
            return false;
        };
        let Some(&rl) = letters.get(i) else {
            return false;
        };
        if rl.base != dl.base || rl.mark != dl.mark || rl.upper != dl.upper {
            return false;
        }
        count += 1;
    }
    count == letters.len()
}

fn extract_tone(displayed: &str) -> Tone {
    for ch in displayed.chars() {
        if let Some((_, t)) = parse_char(ch) {
            if t != Tone::None {
                return t;
            }
        }
    }
    Tone::None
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

/// Mã hoá ngược chuỗi đang hiển thị thành `strokes` (cụm `ươ` -> `u w o w` / `u 7 o 7`),
/// cộng phím thanh nếu từ còn nguyên âm.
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

    for l in &letters {
        let base_ch = if l.upper {
            l.base.to_ascii_uppercase()
        } else {
            l.base
        };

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
    }

    letters.zeroize();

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
