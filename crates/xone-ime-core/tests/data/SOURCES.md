# Nguồn dữ liệu kiểm thử Corpus (XONE Type)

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

4. **`tech_words.txt`**
   - **Nguồn:** Tự viết bởi dự án XONE Type (những từ công nghệ phổ biến không có trong SCOWL).
   - **Giấy phép:** MIT License (cùng giấy phép của dự án).
