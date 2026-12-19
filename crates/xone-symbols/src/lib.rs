//! Danh mục emoji Unicode, ký hiệu và mã tắt `:ten` tiếng Việt (không phụ thuộc hệ điều hành).

mod generated;
mod stickers;

use std::collections::HashMap;
use std::sync::OnceLock;

pub use generated::{SHORTCODES, SYMBOLS};
pub use stickers::{
    all_stickers, find_sticker_by_id, search_stickers, validate_sticker_id, StickerEntry, STICKERS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    Recent,
    Unicode,
    CustomSymbols,
    /// Nhóm sticker ảnh XONE (Bé Phím & Mèo Mướp Xô).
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
        id: "xone",
        name_vi: "Xone",
        kind: GroupKind::ImagePack,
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
    fn xone_group_is_second_and_visible() {
        let visible: Vec<_> = visible_groups().collect();
        assert_eq!(visible[0].id, "recent");
        assert_eq!(visible[1].id, "xone");
        assert_eq!(visible[1].name_vi, "Xone");
        assert_eq!(visible[1].kind, GroupKind::ImagePack);
        assert!(visible[1].visible_in_picker);
    }

    #[test]
    fn sticker_ids_reject_unknown_and_traversal() {
        assert!(validate_sticker_id("").is_none());
        assert!(validate_sticker_id("unknown-sticker").is_none());
        assert!(validate_sticker_id("../secret").is_none());
        assert!(validate_sticker_id("..").is_none());
        assert!(validate_sticker_id("be-phim/cam-on").is_none());
        assert!(validate_sticker_id("be-phim\\cam-on").is_none());
        assert!(validate_sticker_id("be-phim-cam-on").is_some());
    }

    #[test]
    fn all_28_stickers_match_assets_on_disk_under_20mb() {
        assert_eq!(all_stickers().len(), 28);
        let assets_dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/stickers/xone");
        assert!(
            assets_dir.is_dir(),
            "Thiếu thư mục sticker tại {}",
            assets_dir.display()
        );

        let mut total_bytes: u64 = 0;
        let mut expected_files = HashSet::new();
        for sticker in all_stickers() {
            assert_eq!(sticker.group_id, "xone");
            for ext in ["gif", "png", "webp"] {
                let name = format!("{}.{ext}", sticker.id);
                let path = assets_dir.join(&name);
                assert!(path.is_file(), "Thiếu tệp sticker {}", path.display());
                total_bytes += std::fs::metadata(&path).unwrap().len();
                expected_files.insert(name);
            }
        }

        for entry in std::fs::read_dir(&assets_dir).unwrap() {
            let entry = entry.unwrap();
            let fname = entry.file_name().to_string_lossy().into_owned();
            assert!(
                expected_files.contains(&fname),
                "Tệp thừa chưa khai báo trong STICKERS: {fname}"
            );
        }
        assert!(
            total_bytes <= 20 * 1024 * 1024,
            "Tổng dung lượng sticker vượt 20 MB: {total_bytes} bytes"
        );
    }

    #[test]
    fn search_stickers_finds_vietnamese_ascii_and_english() {
        let het_tien_ascii = search_stickers("het tien", 10);
        assert!(het_tien_ascii.iter().any(|s| s.id == "be-phim-het-tien"));

        let het_tien_vi = search_stickers("hết tiền", 10);
        assert!(het_tien_vi.iter().any(|s| s.id == "be-phim-het-tien"));

        let deadline = search_stickers("deadline", 10);
        assert!(deadline.iter().any(|s| s.id == "be-phim-deadline"));

        let luong_ve = search_stickers("luong ve", 10);
        assert!(luong_ve.iter().any(|s| s.id == "be-phim-luong-ve"));
    }
}
