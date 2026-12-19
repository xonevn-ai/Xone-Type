//! Vẽ icon RGBA 32×32 đơn giản cho Menu Bar (`V` / `E` / `!`).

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

    let (bg_r, bg_g, bg_b) = match badge {
        TrayBadge::Vietnamese => (16, 185, 129), // Emerald
        TrayBadge::English => (100, 116, 139),   // Slate
        TrayBadge::Blocked => (217, 119, 6),     // Amber
    };

    // Vẽ nền bo tròn
    for y in 0..H {
        for x in 0..W {
            let dx = if x < 6 {
                6 - x
            } else if x >= W - 6 {
                x - (W - 7)
            } else {
                0
            };
            let dy = if y < 6 {
                6 - y
            } else if y >= H - 6 {
                y - (H - 7)
            } else {
                0
            };
            if dx * dx + dy * dy <= 36 {
                let idx = (y * W + x) * 4;
                rgba[idx] = bg_r;
                rgba[idx + 1] = bg_g;
                rgba[idx + 2] = bg_b;
                rgba[idx + 3] = 255;
            }
        }
    }

    // Vẽ chữ V / E / ! màu trắng ở giữa (bitmap 5x7 phóng to 3x)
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
                        rgba[idx] = 255;
                        rgba[idx + 1] = 255;
                        rgba[idx + 2] = 255;
                        rgba[idx + 3] = 255;
                    }
                }
            }
        }
    }

    Icon::from_rgba(rgba, W as u32, H as u32).map_err(|e| e.to_string())
}
