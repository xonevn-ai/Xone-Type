//! Vẽ icon 32×32 cho khay (`V` / `E` / `!`).
//! - macOS: template đơn sắc (đen + alpha), hệ thống tự đổi màu theo menu bar.
//! - Windows: cùng chữ, không nền; thanh tác vụ không tự đổi màu icon nên chữ trắng khi thanh
//!   tác vụ tối, đen khi sáng.

#![cfg(any(target_os = "macos", target_os = "windows"))]

use tray_icon::Icon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayBadge {
    Vietnamese,
    English,
    Blocked,
}

/// Màu chữ và viền (RGBA).
fn glyph_color() -> [u8; 4] {
    #[cfg(target_os = "windows")]
    {
        if !xone_os_windows::compat::taskbar_uses_light_theme() {
            return [0xFF, 0xFF, 0xFF, 0xFF];
        }
    }
    [0, 0, 0, 0xFF]
}

pub fn build_tray_icon(badge: TrayBadge) -> Result<Icon, String> {
    const W: usize = 32;
    const H: usize = 32;
    let mut rgba = vec![0u8; W * H * 4];
    let fg = glyph_color();

    // Vẽ khung viền mảnh cùng màu chữ (macOS: đen alpha cho template image)
    for y in 2..(H - 2) {
        for x in 2..(W - 2) {
            let is_border = x <= 3 || x >= W - 4 || y <= 3 || y >= H - 4;
            if is_border {
                let idx = (y * W + x) * 4;
                rgba[idx..idx + 4].copy_from_slice(&fg);
            }
        }
    }

    let glyph: [&str; 7] = match badge {
        TrayBadge::Vietnamese => [
            "#...#", "#...#", "#...#", "#...#", ".#.#.", ".#.#.", "..#..",
        ],
        TrayBadge::English => [
            "#####", "#....", "#....", "####.", "#....", "#....", "#####",
        ],
        TrayBadge::Blocked => [
            "..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#..",
        ],
    };

    let scale = 3usize;
    let ox = (W - 5 * scale) / 2;
    let oy = (H - 7 * scale) / 2;
    for (gy, row) in glyph.iter().enumerate() {
        for (gx, ch) in row.chars().enumerate() {
            if ch == '#' {
                for sy in 0..scale {
                    for sx in 0..scale {
                        let px = ox + gx * scale + sx;
                        let py = oy + gy * scale + sy;
                        let idx = (py * W + px) * 4;
                        rgba[idx..idx + 4].copy_from_slice(&fg);
                    }
                }
            }
        }
    }

    Icon::from_rgba(rgba, W as u32, H as u32).map_err(|e| e.to_string())
}
