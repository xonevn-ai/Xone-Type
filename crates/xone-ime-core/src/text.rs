//! Các hàm thuần chuyển đổi văn bản tiếng Việt và chuẩn hoá Unicode NFC.

use unicode_normalization::UnicodeNormalization;

pub fn to_nfc(s: &str) -> String {
    s.nfc().collect()
}

pub fn to_upper(s: &str) -> String {
    let upper: String = s.nfc().flat_map(char::to_uppercase).collect();
    upper.nfc().collect()
}

pub fn to_lower(s: &str) -> String {
    let lower: String = s.nfc().flat_map(char::to_lowercase).collect();
    lower.nfc().collect()
}

pub fn strip_diacritics(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.nfc() {
        match ch {
            'đ' => out.push('d'),
            'Đ' => out.push('D'),
            other => {
                for d in other.nfd() {
                    if !('\u{0300}'..='\u{036F}').contains(&d) {
                        out.push(d);
                    }
                }
            }
        }
    }
    out.nfc().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_conversions() {
        assert_eq!(to_upper("đường"), "ĐƯỜNG");
        assert_eq!(to_lower("VIỆT"), "việt");
        assert_eq!(strip_diacritics("Đường phố Huế"), "Duong pho Hue");
        assert_eq!(to_nfc("vie\u{302}\u{323}t"), "việt");
        assert_eq!(to_upper("a😀\nb"), "A😀\nB");
        assert_eq!(strip_diacritics("Hà Nội 😀\nSài Gòn"), "Ha Noi 😀\nSai Gon");
    }
}
