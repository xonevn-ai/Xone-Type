//! Biểu diễn chữ cái, dấu phụ, thanh điệu và chuẩn hoá ký tự NFC.

use zeroize::Zeroize;

/// Dấu phụ trên chữ cái tiếng Việt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    None,
    Breve,      // ă
    Circumflex, // â, ê, ô
    Horn,       // ơ, ư
    Stroke,     // đ
}

/// Thanh điệu tiếng Việt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    None = 0,
    Acute = 1,    // Sắc
    Grave = 2,    // Huyền
    Hook = 3,     // Hỏi
    Tilde = 4,    // Ngã
    DotBelow = 5, // Nặng
}

/// Một chữ cái đã tách dấu phụ và trạng thái hoa/thường.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Letter {
    /// Chữ cái ASCII thường, chưa có dấu phụ (`a`..`z`).
    pub base: char,
    pub mark: Mark,
    pub upper: bool,
}

impl Zeroize for Letter {
    fn zeroize(&mut self) {
        self.base = '\0';
        self.mark = Mark::None;
        self.upper = false;
    }
}

impl Letter {
    pub const fn new(base: char, mark: Mark, upper: bool) -> Self {
        Self { base, mark, upper }
    }

    pub const fn plain(c: char) -> Self {
        Self {
            base: c.to_ascii_lowercase(),
            mark: Mark::None,
            upper: c.is_ascii_uppercase(),
        }
    }

    pub fn is_vowel(self) -> bool {
        matches!(self.base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    }

    /// Ghép thành ký tự Unicode NFC.
    pub fn to_char(self, tone: Tone) -> char {
        if self.base == 'd' && self.mark == Mark::Stroke && tone == Tone::None {
            return if self.upper { 'Đ' } else { 'đ' };
        }
        if self.mark == Mark::None && tone == Tone::None {
            return if self.upper {
                self.base.to_ascii_uppercase()
            } else {
                self.base
            };
        }
        for &(base, mark, lowers, uppers) in VOWEL_TABLE {
            if base == self.base && mark == self.mark {
                let idx = tone as usize;
                return if self.upper { uppers[idx] } else { lowers[idx] };
            }
        }
        if self.upper {
            self.base.to_ascii_uppercase()
        } else {
            self.base
        }
    }
}

/// Phân tích một ký tự Unicode tiếng Việt thành `(Letter, Tone)`.
pub fn parse_char(c: char) -> Option<(Letter, Tone)> {
    if c == 'đ' {
        return Some((Letter::new('d', Mark::Stroke, false), Tone::None));
    }
    if c == 'Đ' {
        return Some((Letter::new('d', Mark::Stroke, true), Tone::None));
    }
    for &(base, mark, lowers, uppers) in VOWEL_TABLE {
        for (idx, tone) in TONES.iter().enumerate() {
            if lowers[idx] == c {
                return Some((Letter::new(base, mark, false), *tone));
            }
            if uppers[idx] == c {
                return Some((Letter::new(base, mark, true), *tone));
            }
        }
    }
    if c.is_ascii_alphabetic() {
        return Some((Letter::plain(c), Tone::None));
    }
    None
}

const TONES: [Tone; 6] = [
    Tone::None,
    Tone::Acute,
    Tone::Grave,
    Tone::Hook,
    Tone::Tilde,
    Tone::DotBelow,
];

type VowelEntry = (char, Mark, [char; 6], [char; 6]);

const VOWEL_TABLE: &[VowelEntry] = &[
    (
        'a',
        Mark::None,
        ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
        ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
    ),
    (
        'a',
        Mark::Breve,
        ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
        ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
    ),
    (
        'a',
        Mark::Circumflex,
        ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
        ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
    ),
    (
        'e',
        Mark::None,
        ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
        ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
    ),
    (
        'e',
        Mark::Circumflex,
        ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
        ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
    ),
    (
        'i',
        Mark::None,
        ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
        ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
    ),
    (
        'o',
        Mark::None,
        ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
        ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
    ),
    (
        'o',
        Mark::Circumflex,
        ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
        ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
    ),
    (
        'o',
        Mark::Horn,
        ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
        ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
    ),
    (
        'u',
        Mark::None,
        ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
        ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
    ),
    (
        'u',
        Mark::Horn,
        ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
        ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
    ),
    (
        'y',
        Mark::None,
        ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
        ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
    ),
];
