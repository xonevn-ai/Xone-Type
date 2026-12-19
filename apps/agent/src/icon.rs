//! Vẽ icon 32×32 cho khay (`V` / `E` / `!`).
//! - macOS: template đơn sắc (đen + alpha), hệ thống tự đổi màu theo menu bar.
//! - Windows: ô màu đặc chữ trắng, vì thanh tác vụ không đổi màu icon và nền tối sẽ nuốt
//!   icon đen.

#![cfg(any(target_os = "macos", target_os = "windows"))]

use tray_icon::Icon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayBadge {
    Vietnamese,
    English,
    Blocked,
}

/// (nền, chữ) theo RGBA. `None` = không tô nền (kiểu template macOS).
fn palette(badge: TrayBadge) -> (Option<[u8; 4]>, [u8; 4]) {
    if cfg!(target_os = "windows") {
        let bg = match badge {
            TrayBadge::Vietnamese => [0xC6, 0x28, 0x28, 0xFF],
            TrayBadge::English => [0x54, 0x6E, 0x7A, 0xFF],
            TrayBadge::Blocked => [0xEF, 0x8F, 0x00, 0xFF],
        };
        (Some(bg), [0xFF, 0xFF, 0xFF, 0xFF])
    } else {
        (None, [0, 0, 0, 0xFF])
    }
}

pub fn build_tray_icon(badge: TrayBadge) -> Result<Icon, String> {
    const W: usize = 32;
    const H: usize = 32;
    let mut rgba = vec![0u8; W * H * 4];
    let (bg, fg) = palette(badge);
    if let Some(bg) = bg {
        for y in 2..(H - 2) {
            for x in 2..(W - 2) {
                // Bo góc: bỏ 1 điểm ở mỗi góc.
                let corner = (x == 2 || x == W - 3) && (y == 2 || y == H - 3);
                if !corner {
                    let idx = (y * W + x) * 4;
                    rgba[idx..idx + 4].copy_from_slice(&bg);
                }
            }
        }
    }

    // Vẽ khung viền bo tròn mảnh (màu đen alpha cho template image)
    for y in 2..(H - 2) {
        for x in 2..(W - 2) {
            let is_border = x <= 3 || x >= W - 4 || y <= 3 || y >= H - 4;
            if is_border && bg.is_none() {
                let idx = (y * W + x) * 4;
                rgba[idx] = 0;
                rgba[idx + 1] = 0;
                rgba[idx + 2] = 0;
                rgba[idx + 3] = 255;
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
