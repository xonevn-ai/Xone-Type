#!/usr/bin/env python3
"""Sinh icon ứng dụng từ logo chuẩn của Xone (cần Pillow và iconutil trên macOS).

Cách dùng: scripts/make_app_icon.py <xone-large-icon.fw.png>
"""

import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw

ICONS = Path(__file__).resolve().parent.parent / "apps/settings/src-tauri/icons"


def tile(logo: Image.Image) -> Image.Image:
    size, scale = 1024, 4
    big = Image.new("RGBA", (size * scale, size * scale))
    # Lưới icon macOS: ô 824 px nằm giữa khung 1024 px.
    ImageDraw.Draw(big).rounded_rectangle(
        (100 * scale, 100 * scale, 924 * scale, 924 * scale), 185 * scale, fill="white"
    )
    icon = big.resize((size, size), Image.LANCZOS)
    mark = logo.crop(logo.getbbox())
    width = 560
    mark = mark.resize((width, round(width * mark.height / mark.width)), Image.LANCZOS)
    icon.alpha_composite(mark, ((size - width) // 2, (size - mark.height) // 2))
    return icon


def main() -> None:
    icon = tile(Image.open(sys.argv[1]).convert("RGBA"))
    for name, px in (("32x32", 32), ("128x128", 128), ("icon", 512)):
        icon.resize((px, px), Image.LANCZOS).save(ICONS / f"{name}.png")
    with tempfile.TemporaryDirectory() as tmp:
        iconset = Path(tmp) / "icon.iconset"
        iconset.mkdir()
        for px in (16, 32, 128, 256, 512):
            icon.resize((px, px), Image.LANCZOS).save(iconset / f"icon_{px}x{px}.png")
            icon.resize((px * 2, px * 2), Image.LANCZOS).save(iconset / f"icon_{px}x{px}@2x.png")
        subprocess.run(
            ["iconutil", "-c", "icns", str(iconset), "-o", str(ICONS / "icon.icns")], check=True
        )


if __name__ == "__main__":
    main()
