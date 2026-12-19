//! Danh mục emoji Unicode, ký hiệu và mã tắt `:ten` tiếng Việt (không phụ thuộc hệ điều hành).

mod generated;

use std::collections::HashMap;
use std::sync::OnceLock;

pub use generated::{SHORTCODES, SYMBOLS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    Recent,
    Unicode,
    CustomSymbols,
    /// Dành cho gói sticker ảnh XONE trong các bản phát hành sau; chưa bật ở M3c.
    ImagePack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolPayload {
    Text(&'static str),
    ImageAsset(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolGroupMeta {
    pub id: &'static str,
    pub name_vi: &'static str,
    pub kind: GroupKind,
    pub visible_in_picker: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolEntry {
    pub id: &'static str,
    pub group_id: &'static str,
    pub glyph: &'static str,
    pub skin_variants: &'static [&'static str],
    pub name_vi: &'static str,
    pub name_en: &'static str,
    pub shortcode: Option<&'static str>,
    pub search_vi: &'static str,
    pub search_ascii: &'static str,
}

impl SymbolEntry {
    pub fn payload_for_skin(&self, skin_tone: u8) -> Option<SymbolPayload> {
        self.resolve_text(skin_tone).map(SymbolPayload::Text)
    }

    pub fn resolve_text(&self, skin_tone: u8) -> Option<&'static str> {
        match skin_tone {
            0 => Some(self.glyph),
            1..=5 => {
                if self.skin_variants.len() == 5 {
                    Some(self.skin_variants[(skin_tone - 1) as usize])
                } else {
                    Some(self.glyph)
                }
            }
            _ => None,
        }
    }

    pub fn supports_skin_tone(&self) -> bool {
        self.skin_variants.len() == 5
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcodeEntry {
    pub code: &'static str,
    pub symbol_id: &'static str,
    pub glyph: &'static str,
}

pub static GROUPS: &[SymbolGroupMeta] = &[
    SymbolGroupMeta {
        id: "recent",
        name_vi: "Hay dùng",
        kind: GroupKind::Recent,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "smileys",
        name_vi: "Mặt cười & Cảm xúc",
        kind: GroupKind::Unicode,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "people",
        name_vi: "Con người & Cơ thể",
        kind: GroupKind::Unicode,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "animals",
        name_vi: "Động vật & Thiên nhiên",
        kind: GroupKind::Unicode,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "food",
        name_vi: "Ẩm thực",
        kind: GroupKind::Unicode,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "travel",
        name_vi: "Du lịch & Địa điểm",
        kind: GroupKind::Unicode,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "activities",
        name_vi: "Hoạt động",
        kind: GroupKind::Unicode,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "objects",
        name_vi: "Đồ vật",
        kind: GroupKind::Unicode,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "symbols",
        name_vi: "Biểu tượng",
        kind: GroupKind::Unicode,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "flags",
        name_vi: "Cờ",
        kind: GroupKind::Unicode,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "math_symbols",
        name_vi: "Ký hiệu",
        kind: GroupKind::CustomSymbols,
        visible_in_picker: true,
    },
    SymbolGroupMeta {
        id: "xone",
        name_vi: "Xone",
        kind: GroupKind::ImagePack,
        visible_in_picker: false,
    },
];

fn id_index() -> &'static HashMap<&'static str, usize> {
    static MAP: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::with_capacity(SYMBOLS.len());
        for (idx, item) in SYMBOLS.iter().enumerate() {
            map.insert(item.id, idx);
        }
        map
    })
}

pub fn all_groups() -> &'static [SymbolGroupMeta] {
    GROUPS
}

pub fn visible_groups() -> impl Iterator<Item = &'static SymbolGroupMeta> {
    GROUPS.iter().filter(|g| g.visible_in_picker)
}

pub fn all_symbols() -> &'static [SymbolEntry] {
    SYMBOLS
}

pub fn all_shortcodes() -> &'static [ShortcodeEntry] {
    SHORTCODES
}

pub fn lookup_shortcode(raw_code: &str) -> Option<&'static ShortcodeEntry> {
    let idx = SHORTCODES
        .binary_search_by(|entry| entry.code.cmp(raw_code))
        .ok()?;
    Some(&SHORTCODES[idx])
}

pub fn find_by_id(symbol_id: &str) -> Option<&'static SymbolEntry> {
    let &idx = id_index().get(symbol_id)?;
    Some(&SYMBOLS[idx])
}

/// Tra chuỗi cần chèn từ mã biểu tượng hợp lệ trong danh mục. Trả `None` nếu mã lạ.
pub fn resolve_for_insert(symbol_id: &str, skin_tone: u8) -> Option<&'static str> {
    find_by_id(symbol_id)?.resolve_text(skin_tone)
}

pub fn search(query: &str, group_id: Option<&str>, limit: usize) -> Vec<&'static SymbolEntry> {
    let trimmed = query.trim();
    let trimmed = trimmed.strip_prefix(':').unwrap_or(trimmed).trim();

    if trimmed.is_empty() {
        return SYMBOLS
            .iter()
            .filter(|item| group_id.is_none_or(|gid| item.group_id == gid))
            .take(limit)
            .collect();
    }

    let q_lower = trimmed.to_lowercase();
    let q_ascii = q_lower.is_ascii();

    let mut ranked: Vec<(u8, usize, &'static SymbolEntry)> = Vec::new();
    for (idx, item) in SYMBOLS.iter().enumerate() {
        if let Some(gid) = group_id {
            if item.group_id != gid {
                continue;
            }
        }

        let rank = if item.glyph == trimmed {
            Some(0)
        } else if item.shortcode == Some(q_lower.as_str()) {
            Some(1)
        } else if item
            .shortcode
            .is_some_and(|code| code.starts_with(q_lower.as_str()))
        {
            Some(2)
        } else if q_ascii {
            if item.search_ascii.starts_with(&q_lower) {
                Some(3)
            } else if item.search_ascii.contains(&q_lower) {
                Some(4)
            } else {
                None
            }
        } else if item.search_vi.starts_with(&q_lower) {
            Some(3)
        } else if item.search_vi.contains(&q_lower) {
            Some(4)
        } else {
            None
        };

        if let Some(r) = rank {
            ranked.push((r, idx, item));
        }
    }

    ranked.sort_by_key(|(rank, idx, _)| (*rank, *idx));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, _, item)| item)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::time::Instant;

    #[test]
    fn shortcodes_count_is_between_150_and_200_and_unique() {
        assert!(
            (150..=200).contains(&SHORTCODES.len()),
            "Số mã tắt hiện là {}, phải nằm trong 150..=200",
            SHORTCODES.len()
        );
        let mut seen = HashSet::new();
        for entry in SHORTCODES {
            assert!(
                entry
                    .code
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
                "Mã '{}' phải là ASCII chữ thường hoặc số",
                entry.code
            );
            assert!(seen.insert(entry.code), "Trùng mã tắt '{}'", entry.code);
            assert!(
                find_by_id(entry.symbol_id).is_some(),
                "Mã tắt '{}' trỏ tới id không tồn tại '{}'",
                entry.code,
                entry.symbol_id
            );
        }

        for (code, expected_glyph) in [
            ("tim", "❤️"),
            ("cuoi", "😄"),
            ("khoc", "😭"),
            ("lua", "🔥"),
            ("phao", "🎉"),
            ("ok", "👌"),
            ("camon", "🙏"),
            ("pho", "🍜"),
            ("caphe", "☕"),
            ("vn", "🇻🇳"),
            ("giadinh", "👨‍👩‍👧"),
        ] {
            let hit = lookup_shortcode(code).unwrap_or_else(|| panic!("Thiếu mã {code}"));
            assert_eq!(hit.glyph, expected_glyph, "Sai emoji cho :{code}");
        }
    }

    #[test]
    fn all_symbol_ids_unique_and_custom_group_has_required_categories() {
        let mut ids = HashSet::new();
        for sym in SYMBOLS {
            assert!(ids.insert(sym.id), "Trùng symbol id '{}'", sym.id);
        }

        let math_glyphs: HashSet<&str> = SYMBOLS
            .iter()
            .filter(|s| s.group_id == "math_symbols")
            .map(|s| s.glyph)
            .collect();
        for req in ["→", "±", "∑", "₫", "—", "★", "✓", "²", "₂"] {
            assert!(
                math_glyphs.contains(req),
                "Thiếu ký hiệu '{req}' trong nhóm Ký hiệu"
            );
        }
    }

    #[test]
    fn resolve_for_insert_rejects_arbitrary_strings_and_supports_skin_tones() {
        assert_eq!(resolve_for_insert("arbitrary<script>text", 0), None);
        assert_eq!(resolve_for_insert("not_an_id", 2), None);
        assert_eq!(resolve_for_insert("u_1f44b", 0), Some("👋"));
        assert_eq!(resolve_for_insert("u_1f44b", 1), Some("👋🏻"));
        assert_eq!(resolve_for_insert("u_1f44b", 5), Some("👋🏿"));
        assert_eq!(resolve_for_insert("u_1f44b", 6), None);
        assert_eq!(resolve_for_insert("sym_vnd", 0), Some("₫"));
    }

    #[test]
    fn search_finds_diacritic_ascii_english_and_runs_fast() {
        let pho_vi = search("phở", None, 20);
        assert!(pho_vi.iter().any(|s| s.glyph == "🍜"));

        let pho_ascii = search("pho", None, 20);
        assert!(pho_ascii.iter().any(|s| s.glyph == "🍜"));

        let love_en = search("love", None, 30);
        assert!(!love_en.is_empty());

        let dong = search("dong", Some("math_symbols"), 20);
        assert!(dong.iter().any(|s| s.glyph == "₫"));

        let t0 = Instant::now();
        let _ = search("cuoi", None, 100);
        assert!(t0.elapsed().as_millis() < 50);
    }

    #[test]
    fn groups_include_future_xone_pack_hidden_in_picker() {
        assert!(visible_groups().all(|g| g.id != "xone"));
        let xone = all_groups().iter().find(|g| g.id == "xone").unwrap();
        assert_eq!(xone.kind, GroupKind::ImagePack);
        assert!(!xone.visible_in_picker);
    }
}
