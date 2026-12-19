//! Vẽ icon template monochrome (đen + alpha) 32×32 cho Menu Bar macOS (`V` / `E` / `!`).

#![cfg(any(target_os = "macos", target_os = "windows"))]

use tray_icon::Icon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayBadge {
    Vietnamese,
    English,
    Blocked,
}

pub fn build_tray_icon(badge: TrayBadge) -> Result<Icon, String> {
    const W: usize = 32;
    const H: usize = 32;
    let mut rgba = vec![0u8; W * H * 4];

    // Vẽ khung viền bo tròn mảnh (màu đen alpha cho template image)
    for y in 2..(H - 2) {
        for x in 2..(W - 2) {
            let is_border = x <= 3 || x >= W - 4 || y <= 3 || y >= H - 4;
            if is_border {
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
                        rgba[idx] = 0;
                        rgba[idx + 1] = 0;
                        rgba[idx + 2] = 0;
                        rgba[idx + 3] = 255;
                    }
                }
            }
        }
    }

    Icon::from_rgba(rgba, W as u32, H as u32).map_err(|e| e.to_string())
}
