#!/usr/bin/env python3
"""
Tải corpus Tatoeba (câu tiếng Việt, CC BY 2.0) và SCOWL (cỡ 10, 20, 35)
vào thư mục tạm `/tmp/xone-corpus-cache`, trích xuất:
  - crates/xone-ime-core/tests/data/vi_syllables.txt
  - crates/xone-ime-core/tests/data/en_words.txt
  - crates/xone-ime-core/tests/data/vietnamese_wins.txt (nếu chưa có)
  - crates/xone-ime-core/tests/data/SOURCES.md
  - /tmp/xone-corpus-cache/tatoeba_counts.json (phục vụ phân loại G3)
  - /tmp/xone-corpus-cache/scowl_sizes.json (phục vụ phân loại G3)
"""

import collections
import json
import os
import pathlib
import re
import tarfile
import tempfile
import unicodedata
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA_DIR = ROOT / "crates" / "xone-ime-core" / "tests" / "data"
CACHE_DIR = pathlib.Path(tempfile.gettempdir()) / "xone-corpus-cache"

TATOEBA_URL = "https://downloads.tatoeba.org/exports/per_language/vie/vie_sentences.tsv.bz2"
# SCOWL wordlist trên GitHub (en-wl / scowl)
SCOWL_ARCHIVE_URL = "https://sourceforge.net/projects/wordlist/files/SCOWL/2020.12.07/scowl-2020.12.07.tar.gz/download"

# Danh sách tên riêng / từ ngoại lai phổ biến trong Tatoeba không phải âm tiết Việt thuần
FOREIGN_WORDS_EXCLUDE = {
    "tom", "mary", "john", "york", "paris", "london", "tokyo", "berlin", "alice", "bob",
    "alex", "david", "peter", "paul", "anna", "maria", "jane", "kate", "mark", "mike",
    "jack", "sam", "max", "ben", "dan", "leo", "lucas", "oliver", "charlie", "henry",
    "george", "james", "william", "robert", "michael", "richard", "charles", "thomas",
    "joseph", "chris", "sarah", "emily", "emma", "laura", "julia", "lisa", "susan",
    "helen", "karen", "nancy", "betty", "linda", "barbara", "elizabeth", "jennifer",
    "patricia", "sandra", "donna", "carol", "ruth", "sharon", "michelle", "kimberly",
    "deborah", "jessica", "stephanie", "rebecca", "amanda", "melissa", "nicole",
    "rachel", "hannah", "samantha", "victoria", "megan", "olivia", "sophia", "chloe",
    "grace", "zoe", "lily", "mia", "ella", "ava", "isabella", "tatoeba", "covid",
    "google", "facebook", "youtube", "apple", "microsoft", "windows", "linux", "ubuntu",
    "iphone", "ipad", "android", "internet", "email", "ok", "bye", "hello", "hi",
    "yes", "no", "pizza", "taxi", "radio", "video", "piano", "guitar", "sofa", "cafe",
    "coffee", "tea", "cola", "pepsi", "beer", "wine", "bar", "hotel", "bus", "metro",
    "km", "kg", "cm", "mm", "usd", "vnd", "eur", "boston", "chicago", "france",
    "japan", "china", "korea", "russia", "germany", "spain", "italy", "canada",
    "brazil", "india", "australia", "america", "english", "french", "spanish",
    "japanese", "korean", "german", "russian", "chinese", "vietnam", "hanoi", "saigon",
    "sami", "layla", "ken", "jim", "tim", "joe", "ann", "sue", "amy", "eve", "adam",
    "noah", "liam", "ethan", "mason", "logan", "jacob", "daniel", "matthew", "anthony",
    "kevin", "brian", "jason", "jeff", "ryan", "eric", "scott", "steve", "andrew",
    "edward", "frank", "gary", "greg", "larry", "martin", "nick", "patrick", "phil",
    "ray", "roger", "ron", "roy", "sean", "simon", "tony", "victor", "walter", "wayne",
    "laurie", "diane", "diana", "julie", "kelly", "lauren", "molly", "paula", "peggy",
    "sally", "tina", "wendy", "yoko", "taro", "hanako", "kenji", "akira", "yuki",
    "haruka", "sakura", "rome", "osaka", "kyoto", "seoul", "beijing", "shanghai",
    "moscow", "madrid", "vienna", "prague", "sydney", "toronto", "montreal", "miami",
    "texas", "california", "florida", "hawaii", "alaska", "africa", "europe", "asia",
    # Tên riêng, từ mượn nguyên dạng & chữ cái đơn lọc từ Tatoeba
    "agriadda", "album", "algeria", "allah", "angeles", "argentina", "atm", "axit",
    "b", "baya", "berber", "bill", "bison", "bogard", "bowling", "brown", "brush",
    "buffalo", "c", "camera", "care", "cd", "ch", "chatgpt", "chile", "chrome",
    "chuck", "cookie", "cuba", "cup", "d", "debbie", "detroit", "dick", "dmitri",
    "dvd", "esperanto", "euro", "f", "fadil", "fan", "fibonacci", "fifa", "file",
    "firefox", "francisco", "fuchu", "fukuoka", "g", "game", "geneva", "geogre",
    "ghita", "golf", "gomez", "good", "gps", "guinea", "gutenberg", "gym", "h",
    "hack", "halloween", "hilton", "hindu", "hokkaido", "hot", "https", "hungary",
    "indonesia", "iran", "j", "jackson", "java", "javascript", "jazz", "jean",
    "jeans", "jimmy", "johnson", "k", "kabuki", "kabyle", "kabylie", "kakaku",
    "karaoke", "karl", "kato", "kindle", "kiwi", "kobe", "koto", "l", "laptop",
    "leon", "les", "lesbian", "like", "lincoln", "link", "los", "luck", "lucy",
    "m", "mail", "mari", "marie", "marika", "mariko", "marry", "masaru", "meg",
    "mennad", "mexico", "minecraft", "mira", "mp", "muiriel", "music", "n",
    "naoko", "nara", "net", "new", "nobel", "noel", "norris", "nuja", "of",
    "okinawa", "olympic", "p", "palau", "philip", "php", "picasso", "pop", "pound",
    "protein", "r", "ramadan", "ramen", "rima", "robot", "roma", "rumani", "s",
    "samsung", "sandwich", "sapporo", "selena", "serbia", "shakespeare", "sinco",
    "singapore", "skura", "smith", "sound", "sushi", "t", "tanaka", "tennis",
    "teppanyaki", "titanic", "tivi", "tsurugidake", "tv", "ufo", "unesco", "v",
    "vali", "verne", "viking", "virus", "visa", "vitamin", "w", "wang",
    "washington", "web", "website", "what", "white", "whithworth", "wikipedia",
    "will", "world", "x", "xviii", "yanni", "yen", "you", "yuko", "yumi", "z",
    "zealand", "ziri", "ôtô",
}

VIET_CHAR_RE = re.compile(r"^[a-zàáảãạăằắẳẵặâầấẩẫậđèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵ]+$")


def download_if_missing(url: str, dest: pathlib.Path) -> None:
    if dest.exists() and dest.stat().st_size > 0:
        print(f"Using cached {dest}")
        return
    print(f"Downloading {url} -> {dest}")
    req = urllib.request.Request(url, headers={"User-Agent": "XoneTypeCorpusBuilder/1.0"})
    with urllib.request.urlopen(req, timeout=60) as resp, open(dest, "wb") as f:
        while True:
            chunk = resp.read(65536)
            if not chunk:
                break
            f.write(chunk)


def build_tatoeba() -> dict[str, int]:
    import bz2
    bz2_path = CACHE_DIR / "vie_sentences.tsv.bz2"
    download_if_missing(TATOEBA_URL, bz2_path)

    counts: collections.Counter[str] = collections.Counter()
    with bz2.open(bz2_path, "rt", encoding="utf-8", errors="replace") as f:
        for line in f:
            parts = line.rstrip("\n").split("\t")
            if len(parts) < 3:
                continue
            sentence = unicodedata.normalize("NFC", parts[2]).lower()
            for token in re.findall(r"[^\s\d\W_]+", sentence, flags=re.UNICODE):
                if token in FOREIGN_WORDS_EXCLUDE:
                    continue
                if VIET_CHAR_RE.match(token):
                    counts[token] += 1

    # Lưu toàn bộ counts để phục vụ bảng G3
    with open(CACHE_DIR / "tatoeba_counts.json", "w", encoding="utf-8") as f:
        json.dump(counts, f, ensure_ascii=False)

    syllables = sorted(w for w, c in counts.items() if c >= 3)
    with open(DATA_DIR / "vi_syllables.txt", "w", encoding="utf-8") as f:
        f.write("\n".join(syllables) + "\n")
    print(f"Wrote {len(syllables)} Vietnamese syllables (>=3 occurrences) to vi_syllables.txt")
    return dict(counts)


def build_scowl() -> dict[str, int]:
    tgz_path = CACHE_DIR / "scowl-2020.12.07.tar.gz"
    download_if_missing(SCOWL_ARCHIVE_URL, tgz_path)

    scowl_sizes: dict[str, int] = {}
    target_sizes = {10, 20, 35}
    size_re = re.compile(r"(?:^|/)final/english-[^/]+\.(\d+)$")

    with tarfile.open(tgz_path, "r:gz") as tar:
        for member in tar.getmembers():
            if not member.isfile():
                continue
            m = size_re.search(member.name)
            if not m:
                continue
            sz = int(m.group(1))
            if sz not in target_sizes:
                continue
            f = tar.extractfile(member)
            if f is None:
                continue
            text = f.read().decode("latin-1", errors="ignore")
            for line in text.splitlines():
                w = line.strip()
                if not w or not w.isascii() or not w.isalpha() or not w.islower():
                    continue
                if w not in scowl_sizes or sz < scowl_sizes[w]:
                    scowl_sizes[w] = sz

    with open(CACHE_DIR / "scowl_sizes.json", "w", encoding="utf-8") as f:
        json.dump(scowl_sizes, f)

    words = sorted(scowl_sizes.keys())
    with open(DATA_DIR / "en_words.txt", "w", encoding="utf-8") as f:
        f.write("\n".join(words) + "\n")
    print(f"Wrote {len(words)} English words (SCOWL <= 35) to en_words.txt")
    return scowl_sizes


def write_sources_md() -> None:
    content = """# Nguồn dữ liệu kiểm thử Corpus (XONE Type)

1. **`vi_syllables.txt`**
   - **Nguồn:** Tatoeba Vietnamese sentences (`vie_sentences.tsv.bz2`, https://tatoeba.org/en/downloads)
   - **Giấy phép:** CC BY 2.0 (https://creativecommons.org/licenses/by/2.0/)
   - **Cách lọc:** Chuẩn hoá NFC, chữ thường, chỉ giữ từ xuất hiện >= 3 lần, loại bỏ tên riêng/từ ngoại lai phổ thông theo `scripts/build_corpus.py`.

2. **`en_words.txt`**
   - **Nguồn:** SCOWL (Spell Checker Oriented Word Lists, v2020.12.07, cỡ <= 35) — Kevin Atkinson (http://wordlist.aspell.net/)
   - **Giấy phép:** MIT-compatible / SCOWL Open License (cho phép phân phối lại kèm thông báo bản quyền).
   - **Cách lọc:** Chỉ giữ từ ASCII chữ thường (`a-z`).

3. **`vietnamese_wins.txt`**
   - Danh sách từ mơ hồ giữa tiếng Anh và tiếng Việt mà mặc định tiếng Việt thắng (do chủ dự án duyệt tại cổng G3).
"""
    with open(DATA_DIR / "SOURCES.md", "w", encoding="utf-8") as f:
        f.write(content)


def main() -> None:
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    build_tatoeba()
    build_scowl()
    vw_path = DATA_DIR / "vietnamese_wins.txt"
    if not vw_path.exists():
        vw_path.write_text("", encoding="utf-8")
    write_sources_md()


if __name__ == "__main__":
    main()
