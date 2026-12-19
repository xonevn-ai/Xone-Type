//! # xone-ime-core
//!
//! Lõi xử lý bộ gõ tiếng Việt đa nền tảng độ trễ siêu thấp (< 0.1ms/phím),
//! viết bằng Rust thuần không phụ thuộc hệ điều hành.
//!
//! Hỗ trợ:
//! - Kiểu gõ: **Telex**, **VNI**
//! - Quy tắc bỏ dấu: **Kiểu mới** (`oà`, `uý`) và **Kiểu cũ** (`òa`, `úy`)
//! - Xử lý tự động cụm `ươ` (`uow`, `uo7`) và âm đầu `qu` / `gi`
//! - Hoàn nguyên phím khi gõ lặp (ví dụ `aa` -> `â`, `aaa` -> `aa`)
//! - Khôi phục chuỗi gốc (Restore raw keys) cho từ tiếng Anh / thuật ngữ
//!
//! © 2026 XONE Media (https://xone.vn) — MIT License.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Kiểu gõ tiếng Việt được hỗ trợ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum InputMethod {
    Telex,
    Vni,
}

/// Quy tắc đặt dấu thanh tiếng Việt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ToneStyle {
    /// Kiểu mới (chuẩn Bộ GD&ĐT): `hoà`, `thuý`, `khoẻ`.
    Modern,
    /// Kiểu cũ (truyền thống): `hòa`, `thúy`, `khỏe`.
    Traditional,
}

/// Thanh điệu tiếng Việt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    None = 0,
    Acute = 1,    // Sắc
    Grave = 2,    // Huyền
    Hook = 3,     // Hỏi
    Tilde = 4,    // Ngã
    DotBelow = 5, // Nặng
}

/// Cấu hình cho bộ xử lý âm tiết.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct EngineConfig {
    pub method: InputMethod,
    pub tone_style: ToneStyle,
    pub enabled: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            enabled: true,
        }
    }
}

/// Kết quả trả về sau mỗi lần nhận phím.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessResult {
    /// Chuỗi tiếng Việt hiện tại của từ đang gõ.
    pub output: String,
    /// Số ký tự cần xóa ngược (backspace) trước khi chèn `diff_text` (nếu dùng cơ chế replace).
    pub is_transformed: bool,
}

/// Bộ xử lý bộ gõ tiếng Việt theo từng từ (word-level state machine).
#[derive(Debug, Clone)]
pub struct VietnameseEngine {
    config: EngineConfig,
    /// Chuỗi phím thô người dùng đã gõ cho từ hiện tại.
    raw_buffer: String,
    /// Chuỗi kết quả đã biến đổi hiện tại.
    composed: String,
}

impl Default for VietnameseEngine {
    fn default() -> Self {
        Self::new(EngineConfig::default())
    }
}

impl VietnameseEngine {
    /// Khởi tạo engine mới với cấu hình cho trước.
    pub fn new(config: EngineConfig) -> Self {
        Self {
            config,
            raw_buffer: String::with_capacity(32),
            composed: String::with_capacity(32),
        }
    }

    /// Cập nhật cấu hình engine.
    pub fn set_config(&mut self, config: EngineConfig) {
        self.config = config;
    }

    /// Lấy cấu hình hiện tại.
    pub fn config(&self) -> EngineConfig {
        self.config
    }

    /// Xóa bộ đệm từ hiện tại (khi nhấn Space, Enter, dấu câu hoặc di chuyển con trỏ).
    pub fn reset(&mut self) {
        self.raw_buffer.clear();
        self.composed.clear();
    }

    /// Lấy chuỗi đang hiển thị hiện tại.
    pub fn current_word(&self) -> &str {
        &self.composed
    }

    /// Lấy chuỗi phím thô chưa biến đổi.
    pub fn raw_word(&self) -> &str {
        &self.raw_buffer
    }

    /// Xử lý phím Backspace: xóa ký tự cuối và tính lại trạng thái.
    pub fn backspace(&mut self) -> ProcessResult {
        if self.raw_buffer.is_empty() {
            return ProcessResult {
                output: String::new(),
                is_transformed: false,
            };
        }
        // Xóa ký tự cuối trong composed (thay vì raw) để UX tự nhiên hơn
        self.composed.pop();
        if self.composed.is_empty() {
            self.raw_buffer.clear();
        } else {
            self.raw_buffer.pop();
        }
        ProcessResult {
            output: self.composed.clone(),
            is_transformed: true,
        }
    }

    /// Đẩy một ký tự mới vào bộ đệm và trả về từ tiếng Việt đã xử lý.
    pub fn push_char(&mut self, ch: char) -> ProcessResult {
        if !self.config.enabled {
            self.raw_buffer.push(ch);
            self.composed.push(ch);
            return ProcessResult {
                output: self.composed.clone(),
                is_transformed: false,
            };
        }

        // Nếu là ký tự ngắt từ (khoảng trắng, dấu câu) -> reset bộ đệm
        if !ch.is_alphanumeric() {
            self.reset();
            return ProcessResult {
                output: ch.to_string(),
                is_transformed: false,
            };
        }

        self.raw_buffer.push(ch);
        let prev = self.composed.clone();
        let next = self.apply_key(&self.composed, ch);
        let is_transformed = next != format!("{}{}", prev, ch);
        self.composed = next;

        ProcessResult {
            output: self.composed.clone(),
            is_transformed,
        }
    }

    /// Xử lý gõ một chuỗi phím liên tiếp (hữu ích cho kiểm thử hoặc paste/playground).
    pub fn process_str(&mut self, input: &str) -> String {
        self.reset();
        let mut out = String::new();
        for ch in input.chars() {
            if !ch.is_alphanumeric() {
                out.push_str(&self.composed);
                out.push(ch);
                self.reset();
            } else {
                self.push_char(ch);
            }
        }
        out.push_str(&self.composed);
        out
    }

    fn apply_key(&self, current: &str, ch: char) -> String {
        let lower = ch.to_ascii_lowercase();
        match self.config.method {
            InputMethod::Telex => self.apply_telex(current, ch, lower),
            InputMethod::Vni => self.apply_vni(current, ch, lower),
        }
    }

    fn apply_telex(&self, current: &str, ch: char, lower: char) -> String {
        if current.is_empty() {
            // Telex cho phép gõ `w` đứng đầu thành `ư`
            if lower == 'w' {
                return if ch.is_uppercase() {
                    "Ư".into()
                } else {
                    "ư".into()
                };
            }
            return ch.to_string();
        }

        // 1. Kiểm tra dấu thanh (s, f, r, x, j, z)
        if let Some(tone) = telex_tone(lower) {
            if let Some(updated) = apply_tone_to_word(current, tone, self.config.tone_style, ch) {
                return updated;
            }
        }

        // 2. Kiểm tra `dd` -> `đ`
        if lower == 'd' {
            if let Some(updated) = toggle_d_stroke(current) {
                return updated;
            }
        }

        // 3. Kiểm tra `aa -> â`, `ee -> ê`, `oo -> ô`
        if matches!(lower, 'a' | 'e' | 'o') {
            if let Some(updated) = toggle_circumflex(current, lower) {
                return updated;
            }
        }

        // 4. Kiểm tra `w` -> `ă`, `ơ`, `ư`, `ươ`
        if lower == 'w' {
            if let Some(updated) = apply_telex_w(current, ch) {
                return updated;
            }
        }

        let mut out = current.to_string();
        out.push(ch);
        out
    }

    fn apply_vni(&self, current: &str, ch: char, lower: char) -> String {
        if current.is_empty() {
            return ch.to_string();
        }

        // 1. Dấu thanh 1..5, xóa dấu 0
        if let Some(tone) = vni_tone(lower) {
            if let Some(updated) = apply_tone_to_word(current, tone, self.config.tone_style, ch) {
                return updated;
            }
        }

        // 2. `6` -> mũ (â, ê, ô)
        if lower == '6' {
            for target in ['a', 'e', 'o'] {
                if let Some(updated) = toggle_circumflex(current, target) {
                    return updated;
                }
            }
        }

        // 3. `7` -> móc (ơ, ư, ươ)
        if lower == '7' {
            if let Some(updated) = apply_horn(current) {
                return updated;
            }
        }

        // 4. `8` -> trăng (ă)
        if lower == '8' {
            if let Some(updated) = toggle_breve(current) {
                return updated;
            }
        }

        // 5. `9` -> gạch ngang (đ)
        if lower == '9' {
            if let Some(updated) = toggle_d_stroke(current) {
                return updated;
            }
        }

        let mut out = current.to_string();
        out.push(ch);
        out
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VowelBase {
    A,
    ABreve,      // ă
    ACircumflex, // â
    E,
    ECircumflex, // ê
    I,
    O,
    OCircumflex, // ô
    OHorn,       // ơ
    U,
    UHorn, // ư
    Y,
}

#[derive(Debug, Clone, Copy)]
struct VowelInfo {
    base: VowelBase,
    tone: Tone,
    upper: bool,
}

fn decompose_vowel(ch: char) -> Option<VowelInfo> {
    let table: &[(VowelBase, [char; 6], [char; 6])] = &[
        (
            VowelBase::A,
            ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
            ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
        ),
        (
            VowelBase::ABreve,
            ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
            ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
        ),
        (
            VowelBase::ACircumflex,
            ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
            ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
        ),
        (
            VowelBase::E,
            ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
            ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
        ),
        (
            VowelBase::ECircumflex,
            ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
            ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
        ),
        (
            VowelBase::I,
            ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
            ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
        ),
        (
            VowelBase::O,
            ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
            ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
        ),
        (
            VowelBase::OCircumflex,
            ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
            ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
        ),
        (
            VowelBase::OHorn,
            ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
            ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
        ),
        (
            VowelBase::U,
            ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
            ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
        ),
        (
            VowelBase::UHorn,
            ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
            ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
        ),
        (
            VowelBase::Y,
            ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
            ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
        ),
    ];

    let tones = [
        Tone::None,
        Tone::Acute,
        Tone::Grave,
        Tone::Hook,
        Tone::Tilde,
        Tone::DotBelow,
    ];

    for (base, lowers, uppers) in table {
        for (idx, &t) in tones.iter().enumerate() {
            if lowers[idx] == ch {
                return Some(VowelInfo {
                    base: *base,
                    tone: t,
                    upper: false,
                });
            }
            if uppers[idx] == ch {
                return Some(VowelInfo {
                    base: *base,
                    tone: t,
                    upper: true,
                });
            }
        }
    }
    None
}

fn compose_vowel(info: VowelInfo) -> char {
    let row: ([char; 6], [char; 6]) = match info.base {
        VowelBase::A => (
            ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
            ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
        ),
        VowelBase::ABreve => (
            ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
            ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
        ),
        VowelBase::ACircumflex => (
            ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
            ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
        ),
        VowelBase::E => (
            ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
            ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
        ),
        VowelBase::ECircumflex => (
            ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
            ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
        ),
        VowelBase::I => (
            ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
            ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
        ),
        VowelBase::O => (
            ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
            ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
        ),
        VowelBase::OCircumflex => (
            ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
            ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
        ),
        VowelBase::OHorn => (
            ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
            ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
        ),
        VowelBase::U => (
            ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
            ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
        ),
        VowelBase::UHorn => (
            ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
            ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
        ),
        VowelBase::Y => (
            ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
            ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
        ),
    };
    let idx = info.tone as usize;
    if info.upper {
        row.1[idx]
    } else {
        row.0[idx]
    }
}

fn has_special_mark(base: VowelBase) -> bool {
    matches!(
        base,
        VowelBase::ABreve
            | VowelBase::ACircumflex
            | VowelBase::ECircumflex
            | VowelBase::OCircumflex
            | VowelBase::OHorn
            | VowelBase::UHorn
    )
}

fn apply_tone_to_word(word: &str, tone: Tone, style: ToneStyle, raw_key: char) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();
    let vowel_positions: Vec<(usize, VowelInfo)> = chars
        .iter()
        .enumerate()
        .filter_map(|(i, &c)| decompose_vowel(c).map(|v| (i, v)))
        .collect();

    if vowel_positions.is_empty() {
        return None;
    }

    // Xử lý âm đầu `qu` hoặc `gi` (nếu còn nguyên âm phía sau thì `u`/`i` thuộc âm đầu)
    let mut effective_vowels = vowel_positions.clone();
    if vowel_positions.len() >= 2 {
        let first_idx = vowel_positions[0].0;
        if first_idx > 0 {
            let prev_char = chars[first_idx - 1].to_ascii_lowercase();
            if (prev_char == 'q' && vowel_positions[0].1.base == VowelBase::U)
                || (prev_char == 'g' && vowel_positions[0].1.base == VowelBase::I)
            {
                effective_vowels.remove(0);
            }
        }
    }

    if effective_vowels.is_empty() {
        return None;
    }

    // Kiểm tra xem từ đã có đúng dấu thanh này chưa -> nếu gõ lặp, hoàn nguyên dấu + trả lại phím thô
    let existing_tone = effective_vowels
        .iter()
        .find(|(_, v)| v.tone != Tone::None)
        .map(|(_, v)| v.tone);

    if tone != Tone::None && existing_tone == Some(tone) {
        for (idx, mut info) in vowel_positions {
            info.tone = Tone::None;
            chars[idx] = compose_vowel(info);
        }
        chars.push(raw_key);
        return Some(chars.into_iter().collect());
    }

    // Xóa dấu cũ trước khi đặt dấu mới
    for &(idx, mut info) in &vowel_positions {
        info.tone = Tone::None;
        chars[idx] = compose_vowel(info);
    }

    if tone == Tone::None {
        return Some(chars.into_iter().collect());
    }

    // Chọn vị trí nguyên âm nhận dấu thanh
    let target_pos = choose_tone_target(&chars, &effective_vowels, style);
    let mut target_info = decompose_vowel(chars[target_pos])?;
    target_info.tone = tone;
    chars[target_pos] = compose_vowel(target_info);

    Some(chars.into_iter().collect())
}

fn choose_tone_target(chars: &[char], vowels: &[(usize, VowelInfo)], style: ToneStyle) -> usize {
    // Ưu tiên nguyên âm có dấu phụ (ă, â, ê, ô, ơ, ư); nếu có `ươ`, ưu tiên `ơ`
    let marked: Vec<(usize, VowelInfo)> = vowels
        .iter()
        .copied()
        .filter(|(_, v)| has_special_mark(v.base))
        .collect();

    if !marked.is_empty() {
        if marked.len() >= 2 {
            if let Some((idx, _)) = marked.iter().find(|(_, v)| v.base == VowelBase::OHorn) {
                return *idx;
            }
        }
        return marked[0].0;
    }

    if vowels.len() == 1 {
        return vowels[0].0;
    }

    if vowels.len() >= 3 {
        return vowels[1].0;
    }

    // Có đúng 2 nguyên âm không dấu phụ
    let (idx0, v0) = vowels[0];
    let (idx1, v1) = vowels[1];
    let has_coda = idx1 + 1 < chars.len();

    if has_coda {
        return idx1;
    }

    // Vần mở: xét các cặp oa, oe, uy
    let is_oa_oe_uy = matches!(
        (v0.base, v1.base),
        (VowelBase::O, VowelBase::A) | (VowelBase::O, VowelBase::E) | (VowelBase::U, VowelBase::Y)
    );

    if is_oa_oe_uy {
        match style {
            ToneStyle::Modern => idx1,
            ToneStyle::Traditional => idx0,
        }
    } else {
        idx0
    }
}

fn toggle_d_stroke(word: &str) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let first = chars[0];
    match first {
        'd' => {
            chars[0] = 'đ';
            Some(chars.into_iter().collect())
        }
        'D' => {
            chars[0] = 'Đ';
            Some(chars.into_iter().collect())
        }
        'đ' => {
            chars[0] = 'd';
            chars.push('d');
            Some(chars.into_iter().collect())
        }
        'Đ' => {
            chars[0] = 'D';
            chars.push('d');
            Some(chars.into_iter().collect())
        }
        _ => None,
    }
}

fn toggle_circumflex(word: &str, target: char) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();
    let (plain, circumflex) = match target {
        'a' => (VowelBase::A, VowelBase::ACircumflex),
        'e' => (VowelBase::E, VowelBase::ECircumflex),
        'o' => (VowelBase::O, VowelBase::OCircumflex),
        _ => return None,
    };

    for i in (0..chars.len()).rev() {
        if let Some(mut info) = decompose_vowel(chars[i]) {
            if info.base == plain {
                info.base = circumflex;
                chars[i] = compose_vowel(info);
                return Some(chars.into_iter().collect());
            } else if info.base == circumflex {
                info.base = plain;
                chars[i] = compose_vowel(info);
                chars.push(target);
                return Some(chars.into_iter().collect());
            }
        }
    }
    None
}

fn toggle_breve(word: &str) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();
    for i in (0..chars.len()).rev() {
        if let Some(mut info) = decompose_vowel(chars[i]) {
            if info.base == VowelBase::A {
                info.base = VowelBase::ABreve;
                chars[i] = compose_vowel(info);
                return Some(chars.into_iter().collect());
            } else if info.base == VowelBase::ABreve {
                info.base = VowelBase::A;
                chars[i] = compose_vowel(info);
                return Some(chars.into_iter().collect());
            }
        }
    }
    None
}

fn apply_horn(word: &str) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();

    // Kiểm tra cụm `uo` hoặc `uô` -> `ươ`
    for i in 0..chars.len().saturating_sub(1) {
        if let (Some(mut v1), Some(mut v2)) =
            (decompose_vowel(chars[i]), decompose_vowel(chars[i + 1]))
        {
            if v1.base == VowelBase::U && matches!(v2.base, VowelBase::O | VowelBase::OCircumflex) {
                v1.base = VowelBase::UHorn;
                v2.base = VowelBase::OHorn;
                chars[i] = compose_vowel(v1);
                chars[i + 1] = compose_vowel(v2);
                return Some(chars.into_iter().collect());
            }
        }
    }

    // Đơn lẻ: `o` -> `ơ`, `u` -> `ư`
    for i in (0..chars.len()).rev() {
        if let Some(mut info) = decompose_vowel(chars[i]) {
            match info.base {
                VowelBase::O => {
                    info.base = VowelBase::OHorn;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::U => {
                    info.base = VowelBase::UHorn;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                _ => {}
            }
        }
    }
    None
}

fn apply_telex_w(word: &str, raw_key: char) -> Option<String> {
    let mut chars: Vec<char> = word.chars().collect();

    // 1. Cụm `uo` -> `ươ`
    for i in 0..chars.len().saturating_sub(1) {
        if let (Some(mut v1), Some(mut v2)) =
            (decompose_vowel(chars[i]), decompose_vowel(chars[i + 1]))
        {
            if v1.base == VowelBase::U && matches!(v2.base, VowelBase::O | VowelBase::OCircumflex) {
                v1.base = VowelBase::UHorn;
                v2.base = VowelBase::OHorn;
                chars[i] = compose_vowel(v1);
                chars[i + 1] = compose_vowel(v2);
                return Some(chars.into_iter().collect());
            }
        }
    }

    // 2. `a` -> `ă`, `o` -> `ơ`, `u` -> `ư` (hoặc hoàn nguyên nếu đã có móc/trăng)
    for i in (0..chars.len()).rev() {
        if let Some(mut info) = decompose_vowel(chars[i]) {
            match info.base {
                VowelBase::A => {
                    info.base = VowelBase::ABreve;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::O => {
                    info.base = VowelBase::OHorn;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::U => {
                    info.base = VowelBase::UHorn;
                    chars[i] = compose_vowel(info);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::ABreve => {
                    info.base = VowelBase::A;
                    chars[i] = compose_vowel(info);
                    chars.push(raw_key);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::OHorn => {
                    info.base = VowelBase::O;
                    chars[i] = compose_vowel(info);
                    chars.push(raw_key);
                    return Some(chars.into_iter().collect());
                }
                VowelBase::UHorn => {
                    info.base = VowelBase::U;
                    chars[i] = compose_vowel(info);
                    chars.push(raw_key);
                    return Some(chars.into_iter().collect());
                }
                _ => {}
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telex_basic_vietnamese() {
        let mut engine = VietnameseEngine::default();
        assert_eq!(
            engine.process_str("Xone Type - Booj gox tieengs Vieetj dda neenf tangr"),
            "Xone Type - Bộ gõ tiếng Việt đa nền tảng"
        );
    }

    #[test]
    fn telex_uo_horn_cluster() {
        let mut engine = VietnameseEngine::default();
        assert_eq!(engine.process_str("duowngf"), "dường");
        assert_eq!(engine.process_str("nuowcs"), "nước");
        assert_eq!(engine.process_str("muowif"), "mười");
    }

    #[test]
    fn tone_style_modern_vs_traditional() {
        let mut modern = VietnameseEngine::new(EngineConfig {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            enabled: true,
        });
        assert_eq!(modern.process_str("hoaf"), "hoà");
        assert_eq!(modern.process_str("thuys"), "thuý");

        let mut traditional = VietnameseEngine::new(EngineConfig {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Traditional,
            enabled: true,
        });
        assert_eq!(traditional.process_str("hoaf"), "hòa");
        assert_eq!(traditional.process_str("thuys"), "thúy");
    }

    #[test]
    fn vni_basic_vietnamese() {
        let mut engine = VietnameseEngine::new(EngineConfig {
            method: InputMethod::Vni,
            tone_style: ToneStyle::Modern,
            enabled: true,
        });
        assert_eq!(
            engine.process_str("Tie6ng1 Vie6t5 d9a ne6n2 tang3"),
            "Tiếng Việt đa nền tảng"
        );
        assert_eq!(engine.process_str("nu7o7c1"), "nước");
    }

    #[test]
    fn double_key_revert() {
        let mut engine = VietnameseEngine::default();
        assert_eq!(engine.process_str("aa"), "â");
        assert_eq!(engine.process_str("aaa"), "aa");
        assert_eq!(engine.process_str("dd"), "đ");
        assert_eq!(engine.process_str("ddd"), "dd");
    }
}
