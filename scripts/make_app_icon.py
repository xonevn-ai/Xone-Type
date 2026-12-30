#!/usr/bin/env python3
"""Draws the app icon from its SVG files: icon.svg (64 px and up), icon-small.svg (24-63), icon-16.svg (below).

Needs headless Chromium (CHROME=/path, or the one Playwright installed); .icns needs macOS.
"""
import glob
import os
import pathlib
import re
import struct
import subprocess
import tempfile

ICO = (16, 20, 24, 32, 40, 48, 64, 128, 256)


def chromium():
    found = sorted(glob.glob(os.path.expanduser("~/Library/Caches/ms-playwright/chromium_headless_shell-*/*/chrome-headless-shell")))
    path = os.environ.get("CHROME") or (found[-1] if found else None)
    if not path:
        raise SystemExit("error: set CHROME to a Chromium that runs headless")
    return path


def png(folder, px, crop=False, square=False):
    """crop: only the tile, without the margin macOS wants. square: no round corners either; the phone cuts its own."""
    name = "icon.svg" if px >= 64 else "icon-small.svg" if px >= 24 else "icon-16.svg"
    svg = (pathlib.Path(folder) / name).read_text(encoding="utf-8")
    if name == "icon.svg" and (crop or square):
        svg = svg.replace('viewBox="0 0 1024 1024"', 'viewBox="100 100 824 824"', 1)
        if square:
            svg, tile = re.subn(r'd="M285 100 H739 A185[^"]*"', 'd="M0 0 H1024 V1024 H0 Z"', svg)
            svg, rim = re.subn(r'<path [^>]*stroke-opacity="\.18"[^>]*/>', "", svg)
            assert (tile, rim) == (1, 1), "the tile's outline in icon.svg changed; fix square here"
    with tempfile.TemporaryDirectory() as tmp:
        page, out = pathlib.Path(tmp, "i.html"), pathlib.Path(tmp, "i.png")
        page.write_text(f"<style>*{{margin:0}}svg{{display:block;width:{px}px;height:{px}px}}</style>{svg}", encoding="utf-8")
        subprocess.run([chromium(), f"--screenshot={out}", f"--window-size={px},{px}", "--hide-scrollbars",
                        "--default-background-color=00000000", page.as_uri()], check=True, capture_output=True)
        return out.read_bytes()


def ico(folder):
    images = [png(folder, px, crop=True) for px in ICO]
    head, at = struct.pack("<HHH", 0, 1, len(ICO)), 6 + 16 * len(ICO)
    for px, data in zip(ICO, images):
        head += struct.pack("<BBBBHHII", px % 256, px % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    return head + b"".join(images)


def icns(folder, target):
    with tempfile.TemporaryDirectory() as tmp:
        iconset = pathlib.Path(tmp, "i.iconset")
        iconset.mkdir()
        for px in (16, 32, 128, 256, 512):
            (iconset / f"icon_{px}x{px}.png").write_bytes(png(folder, px))
            (iconset / f"icon_{px}x{px}@2x.png").write_bytes(png(folder, px * 2))
        subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(target)], check=True)


if __name__ == "__main__":
    root = pathlib.Path(__file__).resolve().parent.parent
    source, out = root / "assets/icon", root / "apps/settings/src-tauri/icons"
    for name, px in (("32x32", 32), ("128x128", 128), ("icon", 512)):
        (out / f"{name}.png").write_bytes(png(source, px))
    icns(source, out / "icon.icns")
