#!/usr/bin/env python3
"""
Sinh `crates/xone-symbols/src/generated.rs` từ:
  - Unicode Emoji 16.0 (`emoji-test.txt`)
  - Unicode CLDR release-46 (`annotations/vi.xml`, `annotationsDerived/vi.xml`, `en.xml`, `annotationsDerived/en.xml`)
  - Bảng mã tắt viết tay `crates/xone-symbols/data/shortcodes.tsv`
  - Nhóm "Ký hiệu" (mũi tên, toán, tiền tệ ₫, dấu câu, ngôi sao, dấu tích, chỉ số trên/dưới)

Chạy lại nhiều lần cho kết quả giống nhau từng byte (deterministic).
"""

import hashlib
import pathlib
import re
import subprocess
import sys
import tempfile
import unicodedata
import urllib.request
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
CRATE_DIR = ROOT / "crates" / "xone-symbols"
SHORTCODES_TSV = CRATE_DIR / "data" / "shortcodes.tsv"
OUT_RS = CRATE_DIR / "src" / "generated.rs"
CACHE_DIR = pathlib.Path(tempfile.gettempdir()) / "xone-unicode-cache"

SOURCES = {
    "emoji-test.txt": (
        "https://unicode.org/Public/emoji/16.0/emoji-test.txt",
        "24f0c534e86cf142e2496953e8f0e46a3e702392911eddcd29c6cced85139697",
    ),
    "vi.xml": (
        "https://raw.githubusercontent.com/unicode-org/cldr/release-46/common/annotations/vi.xml",
        "76c891279647566f243fd3d2f8433479269fc561106821b55e7028a022508f58",
    ),
    "vi-derived.xml": (
        "https://raw.githubusercontent.com/unicode-org/cldr/release-46/common/annotationsDerived/vi.xml",
        "f49dac501c99f70c4fda7d0961a1ca68b531fc96cfd78790b76eefd2cb483302",
    ),
    "en.xml": (
        "https://raw.githubusercontent.com/unicode-org/cldr/release-46/common/annotations/en.xml",
        "7d491f1782480d50ee953d3943e8a65eacaa4394b41af9e9f89c9be418256ade",
    ),
    "en-derived.xml": (
        "https://raw.githubusercontent.com/unicode-org/cldr/release-46/common/annotationsDerived/en.xml",
        "461d1578079c5ebc947e506df6b5a55c93f006160e8dff3f05dcf917ce081604",
    ),
}

SKIN_TONE_CPS = ("1F3FB", "1F3FC", "1F3FD", "1F3FE", "1F3FF")
HAIR_CPS = {"1F9B0", "1F9B1", "1F9B2", "1F9B3"}

GROUP_MAP = {
    "Smileys & Emotion": ("smileys", "Mặt cười & Cảm xúc"),
    "People & Body": ("people", "Con người & Cơ thể"),
    "Animals & Nature": ("animals", "Động vật & Thiên nhiên"),
    "Food & Drink": ("food", "Ẩm thực"),
    "Travel & Places": ("travel", "Du lịch & Địa điểm"),
    "Activities": ("activities", "Hoạt động"),
    "Objects": ("objects", "Đồ vật"),
    "Symbols": ("symbols", "Biểu tượng"),
    "Flags": ("flags", "Cờ"),
}

# (id, glyph, name_vi, name_en, keywords_extra)
CUSTOM_SYMBOLS = [
    # Mũi tên
    ("sym_arrow_left", "←", "Mũi tên trái", "leftwards arrow", "mui ten trai"),
    ("sym_arrow_right", "→", "Mũi tên phải", "rightwards arrow", "mui ten phai"),
    ("sym_arrow_up", "↑", "Mũi tên lên", "upwards arrow", "mui ten len"),
    ("sym_arrow_down", "↓", "Mũi tên xuống", "downwards arrow", "mui ten xuong"),
    ("sym_arrow_lr", "↔", "Mũi tên hai chiều ngang", "left right arrow", "hai chieu ngang"),
    ("sym_arrow_ud", "↕", "Mũi tên hai chiều dọc", "up down arrow", "hai chieu doc"),
    ("sym_arrow_nw", "↖", "Mũi tên tây bắc", "north west arrow", "cheo len trai"),
    ("sym_arrow_ne", "↗", "Mũi tên đông bắc", "north east arrow", "cheo len phai"),
    ("sym_arrow_se", "↘", "Mũi tên đông nam", "south east arrow", "cheo xuong phai"),
    ("sym_arrow_sw", "↙", "Mũi tên tây nam", "south west arrow", "cheo xuong trai"),
    ("sym_darrow_left", "⇐", "Mũi tên kép trái", "leftwards double arrow", "suy ra trai"),
    ("sym_darrow_right", "⇒", "Mũi tên kép phải", "rightwards double arrow", "suy ra phai"),
    ("sym_darrow_lr", "⇔", "Mũi tên tương đương", "left right double arrow", "tuong duong"),
    ("sym_arrow_hook_l", "↩", "Mũi tên quay lại trái", "leftwards arrow with hook", "quay lai"),
    ("sym_arrow_hook_r", "↪", "Mũi tên chuyển tiếp phải", "rightwards arrow with hook", "chuyen tiep"),
    ("sym_arrow_ccw", "↺", "Mũi tên xoay ngược chiều kim đồng hồ", "anticlockwise open circle arrow", "xoay nguoc"),
    ("sym_arrow_cw", "↻", "Mũi tên xoay thuận chiều kim đồng hồ", "clockwise open circle arrow", "xoay thuan tai lai"),
    # Toán
    ("sym_plus_minus", "±", "Cộng trừ", "plus-minus sign", "cong tru toan"),
    ("sym_multiply", "×", "Dấu nhân", "multiplication sign", "nhan toan"),
    ("sym_divide", "÷", "Dấu chia", "division sign", "chia toan"),
    ("sym_not_equal", "≠", "Khác nhau", "not equal to", "khac bang toan"),
    ("sym_approx", "≈", "Xấp xỉ", "almost equal to", "xap xi gan bang"),
    ("sym_leq", "≤", "Nhỏ hơn hoặc bằng", "less-than or equal to", "nho hon bang"),
    ("sym_geq", "≥", "Lớn hơn hoặc bằng", "greater-than or equal to", "lon hon bang"),
    ("sym_infinity", "∞", "Vô cực", "infinity", "vo cuc vo han"),
    ("sym_sqrt", "√", "Căn bậc hai", "square root", "can bac hai"),
    ("sym_sum", "∑", "Tổng sigma", "n-ary summation", "tong sigma"),
    ("sym_prod", "∏", "Tích pi", "n-ary product", "tich pi"),
    ("sym_integral", "∫", "Tích phân", "integral", "tich phan"),
    ("sym_partial", "∂", "Đạo hàm riêng", "partial differential", "dao ham"),
    ("sym_delta", "∆", "Delta biến thiên", "increment", "delta bien thien"),
    ("sym_pi", "π", "Số Pi", "greek small letter pi", "so pi toan"),
    ("sym_degree", "°", "Độ", "degree sign", "do nhiet do goc"),
    ("sym_permille", "‰", "Phần nghìn", "per mille sign", "phan nghin"),
    ("sym_angle", "∠", "Góc hình học", "angle", "goc hinh hoc"),
    ("sym_perp", "⊥", "Vuông góc", "up tack perpendicular", "vuong goc"),
    ("sym_parallel", "∥", "Song song", "parallel to", "song song"),
    ("sym_in", "∈", "Thuộc tập hợp", "element of", "thuoc tap hop"),
    ("sym_notin", "∉", "Không thuộc tập hợp", "not an element of", "khong thuoc"),
    ("sym_subset", "⊂", "Tập con", "subset of", "tap con"),
    ("sym_superset", "⊃", "Tập cha", "superset of", "tap cha"),
    ("sym_union", "∪", "Hợp hai tập hợp", "union", "hop tap hop"),
    ("sym_intersect", "∩", "Giao hai tập hợp", "intersection", "giao tap hop"),
    ("sym_forall", "∀", "Với mọi", "for all", "voi moi"),
    ("sym_exists", "∃", "Tồn tại", "there exists", "ton tai"),
    ("sym_emptyset", "∅", "Tập rỗng", "empty set", "tap rong"),
    # Tiền tệ
    ("sym_vnd", "₫", "Đồng Việt Nam", "dong sign", "tien te vnd dong viet nam"),
    ("sym_usd", "$", "Đô la", "dollar sign", "tien te usd do la"),
    ("sym_eur", "€", "Euro", "euro sign", "tien te eur chau au"),
    ("sym_gbp", "£", "Bảng Anh", "pound sign", "tien te gbp bang anh"),
    ("sym_jpy", "¥", "Yên Nhật / Nhân dân tệ", "yen sign", "tien te jpy yen cny"),
    ("sym_krw", "₩", "Won Hàn Quốc", "won sign", "tien te krw won"),
    ("sym_btc", "₿", "Bitcoin", "bitcoin sign", "tien te btc crypto"),
    ("sym_cent", "¢", "Xu cent", "cent sign", "tien te xu"),
    ("sym_inr", "₹", "Rupee Ấn Độ", "indian rupee sign", "tien te rupee"),
    ("sym_thb", "฿", "Baht Thái Lan", "thai currency symbol baht", "tien te baht thai"),
    # Dấu câu & ký tự văn bản
    ("sym_emdash", "—", "Gạch ngang dài", "em dash", "dau cau gach ngang"),
    ("sym_endash", "–", "Gạch ngang ngắn", "en dash", "dau cau gach ngang"),
    ("sym_ellipsis", "…", "Dấu ba chấm", "horizontal ellipsis", "dau ba cham"),
    ("sym_bullet", "•", "Chấm đầu dòng", "bullet", "dau cham dau dong"),
    ("sym_middot", "·", "Chấm giữa", "middle dot", "cham giua"),
    ("sym_laquo", "«", "Ngoặc kép góc trái", "left-pointing double angle quotation mark", "ngoac"),
    ("sym_raquo", "»", "Ngoặc kép góc phải", "right-pointing double angle quotation mark", "ngoac"),
    ("sym_ldquo", "“", "Mở ngoặc kép cong", "left double quotation mark", "ngoac kep"),
    ("sym_rdquo", "”", "Đóng ngoặc kép cong", "right double quotation mark", "ngoac kep"),
    ("sym_lsquo", "‘", "Mở ngoặc đơn cong", "left single quotation mark", "ngoac don"),
    ("sym_rsquo", "’", "Đóng ngoặc đơn cong", "right single quotation mark", "ngoac don"),
    ("sym_section", "§", "Ký hiệu mục", "section sign", "muc phap ly"),
    ("sym_pilcrow", "¶", "Ký hiệu đoạn văn", "pilcrow sign", "doan van"),
    ("sym_dagger", "†", "Dấu chữ thập chú thích", "dagger", "chu thich"),
    ("sym_ddagger", "‡", "Dấu chữ thập kép", "double dagger", "chu thich"),
    ("sym_copy", "©", "Bản quyền", "copyright sign", "ban quyen copyright"),
    ("sym_reg", "®", "Thương hiệu đã đăng ký", "registered sign", "thuong hieu"),
    ("sym_tm", "™", "Nhãn hiệu thương mại", "trade mark sign", "nhan hieu trademark"),
    # Ngôi sao & dấu tích
    ("sym_star_solid", "★", "Ngôi sao đặc", "black star", "ngoi sao danh gia"),
    ("sym_star_outline", "☆", "Ngôi sao rỗng", "white star", "ngoi sao rong"),
    ("sym_spark_solid", "✦", "Sao bốn cánh đặc", "black four pointed star", "ngoi sao lap lanh"),
    ("sym_spark_outline", "✧", "Sao bốn cánh rỗng", "white four pointed star", "ngoi sao lap lanh"),
    ("sym_check_light", "✓", "Dấu tích mảnh", "check mark", "dau tich dung ok"),
    ("sym_check_heavy", "✔", "Dấu tích đậm", "heavy check mark", "dau tich dung ok"),
    ("sym_cross_light", "✕", "Dấu nhân chéo mảnh", "multiplication x", "dau x sai huy"),
    ("sym_cross_heavy", "✖", "Dấu nhân chéo đậm", "heavy multiplication x", "dau x sai huy"),
    ("sym_ballot_x", "✗", "Dấu gạch chéo sai", "ballot x", "dau x sai"),
    ("sym_box_empty", "☐", "Ô vuông trống", "ballot box", "o kiem checkbox"),
    ("sym_box_check", "☑", "Ô vuông đã tích", "ballot box with check", "o kiem da tich"),
    ("sym_box_x", "☒", "Ô vuông gạch chéo", "ballot box with x", "o kiem sai"),
    # Chỉ số trên & dưới
    ("sym_sup_0", "⁰", "Chỉ số trên 0", "superscript zero", "chi so tren mu 0"),
    ("sym_sup_1", "¹", "Chỉ số trên 1", "superscript one", "chi so tren mu 1"),
    ("sym_sup_2", "²", "Chỉ số trên 2 (bình phương)", "superscript two", "chi so tren mu 2 binh phuong"),
    ("sym_sup_3", "³", "Chỉ số trên 3 (lập phương)", "superscript three", "chi so tren mu 3 lap phuong"),
    ("sym_sup_4", "⁴", "Chỉ số trên 4", "superscript four", "chi so tren mu 4"),
    ("sym_sup_5", "⁵", "Chỉ số trên 5", "superscript five", "chi so tren mu 5"),
    ("sym_sup_6", "⁶", "Chỉ số trên 6", "superscript six", "chi so tren mu 6"),
    ("sym_sup_7", "⁷", "Chỉ số trên 7", "superscript seven", "chi so tren mu 7"),
    ("sym_sup_8", "⁸", "Chỉ số trên 8", "superscript eight", "chi so tren mu 8"),
    ("sym_sup_9", "⁹", "Chỉ số trên 9", "superscript nine", "chi so tren mu 9"),
    ("sym_sup_plus", "⁺", "Chỉ số trên dấu cộng", "superscript plus sign", "chi so tren cong"),
    ("sym_sup_minus", "⁻", "Chỉ số trên dấu trừ", "superscript minus", "chi so tren tru"),
    ("sym_sup_n", "ⁿ", "Chỉ số trên n", "superscript latin small letter n", "chi so tren n"),
    ("sym_sub_0", "₀", "Chỉ số dưới 0", "subscript zero", "chi so duoi 0"),
    ("sym_sub_1", "₁", "Chỉ số dưới 1", "subscript one", "chi so duoi 1"),
    ("sym_sub_2", "₂", "Chỉ số dưới 2", "subscript two", "chi so duoi 2 h2o co2"),
    ("sym_sub_3", "₃", "Chỉ số dưới 3", "subscript three", "chi so duoi 3"),
    ("sym_sub_4", "₄", "Chỉ số dưới 4", "subscript four", "chi so duoi 4"),
    ("sym_sub_5", "₅", "Chỉ số dưới 5", "subscript five", "chi so duoi 5"),
    ("sym_sub_6", "₆", "Chỉ số dưới 6", "subscript six", "chi so duoi 6"),
    ("sym_sub_7", "₇", "Chỉ số dưới 7", "subscript seven", "chi so duoi 7"),
    ("sym_sub_8", "₈", "Chỉ số dưới 8", "subscript eight", "chi so duoi 8"),
    ("sym_sub_9", "₉", "Chỉ số dưới 9", "subscript nine", "chi so duoi 9"),
    ("sym_sub_plus", "₊", "Chỉ số dưới dấu cộng", "subscript plus sign", "chi so duoi cong"),
    ("sym_sub_minus", "₋", "Chỉ số dưới dấu trừ", "subscript minus", "chi so duoi tru"),
]


def fold_vietnamese_ascii(text: str) -> str:
    text = text.replace("đ", "d").replace("Đ", "D")
    nfkd = unicodedata.normalize("NFKD", text)
    out = []
    for ch in nfkd:
        if unicodedata.combining(ch):
            continue
        if ch.isascii():
            out.append(ch.lower())
        elif ch.isalnum():
            out.append(ch.lower())
        else:
            out.append(" ")
    return " ".join("".join(out).split())


def ensure_sources() -> dict[str, pathlib.Path]:
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    paths: dict[str, pathlib.Path] = {}
    for name, (url, expected_sha) in SOURCES.items():
        dest = CACHE_DIR / name
        if not dest.exists() or hashlib.sha256(dest.read_bytes()).hexdigest() != expected_sha:
            req = urllib.request.Request(url, headers={"User-Agent": "xone-type-generator/1.0"})
            with urllib.request.urlopen(req, timeout=60) as resp:
                data = resp.read()
            actual = hashlib.sha256(data).hexdigest()
            if actual != expected_sha:
                raise RuntimeError(
                    f"SHA-256 mismatch for {name}: expected {expected_sha}, got {actual}"
                )
            dest.write_bytes(data)
        paths[name] = dest
    return paths


def load_cldr_annotations(xml_paths: list[pathlib.Path]) -> dict[str, tuple[str, list[str]]]:
    data: dict[str, tuple[str, list[str]]] = {}
    for path in xml_paths:
        tree = ET.parse(path)
        root = tree.getroot()
        for ann in root.findall(".//annotation"):
            cp = ann.attrib.get("cp")
            if not cp:
                continue
            text = (ann.text or "").strip()
            if not text:
                continue
            prev_tts, prev_kw = data.get(cp, ("", []))
            if ann.attrib.get("type") == "tts":
                data[cp] = (text, prev_kw)
            else:
                kws = [k.strip() for k in text.split("|") if k.strip()]
                merged = prev_kw + [k for k in kws if k not in prev_kw]
                data[cp] = (prev_tts, merged)
    return data


def lookup_cldr(cldr: dict[str, tuple[str, list[str]]], glyph: str) -> tuple[str, list[str]]:
    if glyph in cldr:
        return cldr[glyph]
    no_fe0f = glyph.replace("\uFE0F", "")
    if no_fe0f in cldr:
        return cldr[no_fe0f]
    return ("", [])


def parse_emoji_test(path: pathlib.Path):
    current_group = None
    entries = []
    by_id: dict[str, dict] = {}

    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line:
            continue
        if line.startswith("# group:"):
            current_group = line.split(":", 1)[1].strip()
            continue
        if line.startswith("#"):
            continue
        if current_group not in GROUP_MAP:
            continue
        if "; fully-qualified" not in line:
            continue

        left, right = line.split("#", 1)
        cps_str = left.split(";", 1)[0].strip()
        cps = cps_str.split()
        # Tách emoji chính và biến thể màu da (chỉ giữ biến thể đồng nhất 1 màu da)
        skin_found = [cp for cp in cps if cp in SKIN_TONE_CPS]
        if any(cp in HAIR_CPS for cp in cps):
            continue

        glyph = "".join(chr(int(cp, 16)) for cp in cps)
        en_fallback_name = re.sub(r"^E\d+(?:\.\d+)?\s+", "", right.strip(), count=1)

        if not skin_found:
            gid, gname = GROUP_MAP[current_group]
            eid = "u_" + "_".join(cp.lower() for cp in cps)
            item = {
                "id": eid,
                "group_id": gid,
                "glyph": glyph,
                "en_fallback": en_fallback_name,
                "skin_variants": {},
            }
            entries.append(item)
            by_id[eid] = item
        else:
            # Nếu mọi skin tone trong chuỗi giống nhau (một người hoặc cặp đồng màu)
            if len(set(skin_found)) != 1:
                continue
            tone_cp = skin_found[0]
            tone_idx = SKIN_TONE_CPS.index(tone_cp)
            # Thử ghép về base bằng cách bỏ skin_cp hoặc thay bằng 1F3FB-skipped / 2764 etc.
            base_cps_drop = [cp for cp in cps if cp != tone_cp]
            base_id_drop = "u_" + "_".join(cp.lower() for cp in base_cps_drop)
            # Với emoji người mặc định có FE0F khi bỏ màu da (ví dụ 1F3C3 1F3FB 200D 2640 FE0F -> 1F3C3 200D 2640 FE0F)
            # hoặc trường hợp base có FE0F ở vị trí tone (ví dụ 261D FE0F vs 261D 1F3FB)
            target = by_id.get(base_id_drop)
            if target is None:
                # Thử thay tone_cp bằng FE0F (ví dụ ☝️ 261D FE0F -> ☝🏻 261D 1F3FB)
                base_cps_fe0f = ["FE0F" if cp == tone_cp else cp for cp in cps]
                base_id_fe0f = "u_" + "_".join(cp.lower() for cp in base_cps_fe0f)
                target = by_id.get(base_id_fe0f)
            if target is None and len(base_cps_drop) >= 2 and base_cps_drop[1] == "200D":
                # Một số emoji base có FE0F trước ZWJ: thử chèn FE0F sau cp đầu
                with_fe0f = [base_cps_drop[0], "FE0F"] + base_cps_drop[1:]
                target = by_id.get("u_" + "_".join(cp.lower() for cp in with_fe0f))
            if target is not None:
                target["skin_variants"][tone_idx] = glyph

    return entries


def load_shortcodes(path: pathlib.Path) -> list[tuple[str, str]]:
    pairs: list[tuple[str, str]] = []
    seen_codes: set[str] = set()
    for line_no, raw_line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        if "\t" not in line:
            raise ValueError(f"{path}:{line_no}: thiếu tab phân tách mã và emoji")
        code, glyph = line.split("\t", 1)
        code = code.strip()
        glyph = glyph.strip()
        if not re.fullmatch(r"[a-z0-9]{2,20}", code):
            raise ValueError(f"{path}:{line_no}: mã '{code}' phải là ASCII thường [a-z0-9], 2..20 ký tự")
        if code in seen_codes:
            raise ValueError(f"{path}:{line_no}: trùng mã '{code}'")
        seen_codes.add(code)
        pairs.append((code, glyph))
    if not (150 <= len(pairs) <= 200):
        raise ValueError(f"Số lượng mã tắt phải trong 150..=200, hiện có {len(pairs)}")
    return pairs


def rust_str(s: str) -> str:
    escaped = (
        s.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\r", "\\r")
        .replace("\t", "\\t")
    )
    return f'"{escaped}"'


def main() -> int:
    paths = ensure_sources()
    vi_cldr = load_cldr_annotations([paths["vi.xml"], paths["vi-derived.xml"]])
    en_cldr = load_cldr_annotations([paths["en.xml"], paths["en-derived.xml"]])
    emojis = parse_emoji_test(paths["emoji-test.txt"])
    shortcodes = load_shortcodes(SHORTCODES_TSV)

    glyph_to_entry: dict[str, dict] = {}
    glyph_no_fe0f_to_entry: dict[str, dict] = {}
    for item in emojis:
        glyph_to_entry[item["glyph"]] = item
        glyph_no_fe0f_to_entry.setdefault(item["glyph"].replace("\uFE0F", ""), item)

    # Khớp mã tắt viết tay vào entry tương ứng
    shortcode_records: list[tuple[str, str, str]] = []
    for code, raw_glyph in shortcodes:
        target = glyph_to_entry.get(raw_glyph) or glyph_no_fe0f_to_entry.get(
            raw_glyph.replace("\uFE0F", "")
        )
        if target is None:
            raise ValueError(
                f"Mã tắt '{code}' trỏ tới '{raw_glyph}' không nằm trong danh sách emoji Unicode 16.0"
            )
        # Chỉ giữ mã đầu tiên làm nhãn đại diện hiển thị trên entry nếu có nhiều mã cùng trỏ 1 emoji
        if "shortcode" not in target:
            target["shortcode"] = code
        else:
            target.setdefault("extra_shortcodes", []).append(code)
        shortcode_records.append((code, target["id"], target["glyph"]))

    # Dựng danh sách SymbolEntry hoàn chỉnh
    symbol_rows = []
    for item in emojis:
        vi_tts, vi_kws = lookup_cldr(vi_cldr, item["glyph"])
        en_tts, en_kws = lookup_cldr(en_cldr, item["glyph"])
        name_vi = vi_tts or en_tts or item["en_fallback"]
        name_en = en_tts or item["en_fallback"]
        extra_codes = []
        if "shortcode" in item:
            extra_codes.append(item["shortcode"])
        extra_codes.extend(item.get("extra_shortcodes", []))

        vi_parts = [name_vi] + vi_kws + extra_codes
        ascii_parts = [fold_vietnamese_ascii(p) for p in vi_parts] + [
            fold_vietnamese_ascii(name_en)
        ] + [fold_vietnamese_ascii(k) for k in en_kws]

        search_vi = " ".join(dict.fromkeys(p.lower() for p in vi_parts if p)).strip()
        search_ascii = " ".join(dict.fromkeys(" ".join(ascii_parts).split())).strip()

        variants = []
        if len(item["skin_variants"]) == 5:
            variants = [item["skin_variants"][i] for i in range(5)]

        symbol_rows.append(
            {
                "id": item["id"],
                "group_id": item["group_id"],
                "glyph": item["glyph"],
                "skin_variants": variants,
                "name_vi": name_vi,
                "name_en": name_en,
                "shortcode": item.get("shortcode"),
                "search_vi": search_vi,
                "search_ascii": search_ascii,
            }
        )

    for sid, glyph, name_vi, name_en, extra_kw in CUSTOM_SYMBOLS:
        vi_parts = [name_vi, extra_kw]
        ascii_parts = [fold_vietnamese_ascii(name_vi), fold_vietnamese_ascii(name_en), extra_kw]
        symbol_rows.append(
            {
                "id": sid,
                "group_id": "math_symbols",
                "glyph": glyph,
                "skin_variants": [],
                "name_vi": name_vi,
                "name_en": name_en,
                "shortcode": None,
                "search_vi": " ".join(vi_parts).lower().strip(),
                "search_ascii": " ".join(dict.fromkeys(" ".join(ascii_parts).split())).strip(),
            }
        )

    # Xuất generated.rs theo thứ tự xác định
    lines = [
        "// File được sinh tự động bởi `scripts/generate_symbols.py`. KHÔNG SỬA TAY.",
        "// Nguồn: Unicode Emoji 16.0 (`emoji-test.txt`) + Unicode CLDR release-46 (`vi`, `en`).",
        "",
        "use crate::{ShortcodeEntry, SymbolEntry};",
        "",
        "pub static SYMBOLS: &[SymbolEntry] = &[",
    ]
    for row in symbol_rows:
        variants_literal = (
            "&[" + ", ".join(rust_str(v) for v in row["skin_variants"]) + "]"
            if row["skin_variants"]
            else "&[]"
        )
        shortcode_literal = (
            f"Some({rust_str(row['shortcode'])})" if row["shortcode"] else "None"
        )
        lines.append(
            "    SymbolEntry { "
            f"id: {rust_str(row['id'])}, "
            f"group_id: {rust_str(row['group_id'])}, "
            f"glyph: {rust_str(row['glyph'])}, "
            f"skin_variants: {variants_literal}, "
            f"name_vi: {rust_str(row['name_vi'])}, "
            f"name_en: {rust_str(row['name_en'])}, "
            f"shortcode: {shortcode_literal}, "
            f"search_vi: {rust_str(row['search_vi'])}, "
            f"search_ascii: {rust_str(row['search_ascii'])}"
            " },"
        )
    lines.append("];")
    lines.append("")

    # Sắp xếp SHORTCODES theo code ASCII để có thể binary_search nếu cần
    shortcode_records.sort(key=lambda r: r[0])
    lines.append("pub static SHORTCODES: &[ShortcodeEntry] = &[")
    for code, sym_id, glyph in shortcode_records:
        lines.append(
            f"    ShortcodeEntry {{ code: {rust_str(code)}, symbol_id: {rust_str(sym_id)}, glyph: {rust_str(glyph)} }},"
        )
    lines.append("];")
    lines.append("")

    OUT_RS.parent.mkdir(parents=True, exist_ok=True)
    OUT_RS.write_text("\n".join(lines), encoding="utf-8")
    subprocess.run(["rustfmt", str(OUT_RS)], check=True)
    print(
        f"Generated {OUT_RS.relative_to(ROOT)}: {len(symbol_rows)} symbols, {len(shortcode_records)} shortcodes."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
