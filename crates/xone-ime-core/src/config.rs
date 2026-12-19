//! Cấu hình cho bộ xử lý âm tiết XONE Type.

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

/// Cấu hình cho bộ xử lý âm tiết.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct EngineConfig {
    pub method: InputMethod,
    pub tone_style: ToneStyle,
    pub enabled: bool,
    /// Tự động phát hiện và khôi phục từ tiếng Anh lúc ngắt từ.
    pub auto_restore_english: bool,
    /// Cho phép gõ tắt phụ âm đầu: `f -> ph`, `j -> gi`, `w -> qu`.
    pub quick_consonant_start: bool,
    /// Cho phép gõ tắt phụ âm cuối: `g -> ng`, `h -> nh`, `k -> ch`.
    pub quick_consonant_end: bool,
    /// Bật bộ gõ tắt (Macro / Snippets).
    pub enable_macros: bool,
    /// Bật gõ emoji nhanh dạng `:ten` (mặc định bật).
    pub enable_emoji_shortcodes: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            enabled: true,
            auto_restore_english: true,
            quick_consonant_start: false,
            quick_consonant_end: false,
            enable_macros: true,
            enable_emoji_shortcodes: true,
        }
    }
}
