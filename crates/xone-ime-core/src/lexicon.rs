//! Từ điển phân xử các từ mơ hồ giữa tiếng Anh và tiếng Việt lúc ngắt từ.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winner {
    Vietnamese,
    English,
}

fn default_english_wins() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| {
        include_str!("../data/english_wins.txt")
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect()
    })
}

/// Quản lý danh sách từ mặc định (tiếng Anh thắng) và tuỳ chỉnh của người dùng.
#[derive(Clone, Default)]
pub struct Lexicon {
    overrides: HashMap<String, Winner>,
}

impl Lexicon {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_override(&mut self, raw: &str, winner: Winner) {
        self.overrides.insert(raw.to_ascii_lowercase(), winner);
    }

    pub fn clear_override(&mut self, raw: &str) {
        self.overrides.remove(&raw.to_ascii_lowercase());
    }

    pub fn clear_overrides(&mut self) {
        self.overrides.clear();
    }

    /// Trả về `true` nếu phím thô tiếng Anh thắng.
    pub fn english_wins(&self, raw: &str) -> bool {
        let lower = raw.to_ascii_lowercase();
        if let Some(&winner) = self.overrides.get(&lower) {
            return winner == Winner::English;
        }
        default_english_wins()
            .binary_search(&lower.as_str())
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_wins_sorted_unique_lowercase() {
        let words = default_english_wins();
        assert!(!words.is_empty());
        for (i, &w) in words.iter().enumerate() {
            assert_eq!(w, w.to_ascii_lowercase(), "not lowercase: {w}");
            assert!(
                w.chars().all(|c| c.is_ascii_lowercase()),
                "non a-z char in {w}"
            );
            if i > 0 {
                assert!(
                    words[i - 1] < w,
                    "not strictly sorted/unique at {i}: {} >= {w}",
                    words[i - 1]
                );
            }
        }
    }
}
