# Thông Báo Bản Quyền Bên Thứ Ba (Third-Party Notices)

Dự án **XONE Type** sử dụng hoặc trích xuất dữ liệu kiểm thử từ các nguồn mở sau:

## 1. SCOWL (Spell Checker Oriented Word Lists)
- **Nguồn:** Kevin Atkinson — [http://wordlist.aspell.net/](http://wordlist.aspell.net/) (phiên bản `2020.12.07`, cỡ ≤ 35).
- **Phạm vi sử dụng:** Danh sách `crates/xone-ime-core/data/english_wins.txt` (nhúng trong bản phát hành để giữ nguyên từ tiếng Anh khi ngắt từ) và `crates/xone-ime-core/tests/data/en_words.txt` (kiểm thử).
- **Bản quyền:** Xem nguyên văn thông báo bản quyền của SCOWL và các tác giả thành phần tại [licenses/SCOWL.txt](./licenses/SCOWL.txt).

## 2. Tatoeba Vietnamese Sentences
- **Nguồn:** Dự án Tatoeba (`vie_sentences.tsv.bz2`) — [https://tatoeba.org/en/downloads](https://tatoeba.org/en/downloads).
- **Giấy phép:** Creative Commons Attribution 2.0 Generic (**CC BY 2.0**) — [https://creativecommons.org/licenses/by/2.0/](https://creativecommons.org/licenses/by/2.0/).
- **Phạm vi sử dụng:** Trích xuất danh sách âm tiết tiếng Việt thực tế cho bộ kiểm thử `crates/xone-ime-core/tests/data/vi_syllables.txt` (không nhúng vào binary phát hành).

## 3. Unicode Emoji & CLDR Annotations
- **Nguồn:**
  - Unicode Emoji `16.0` (`emoji-test.txt`) — [https://unicode.org/Public/emoji/16.0/emoji-test.txt](https://unicode.org/Public/emoji/16.0/emoji-test.txt).
  - Unicode CLDR `release-46` (`common/annotations/vi.xml`, `common/annotations/en.xml`, `common/annotationsDerived/vi.xml`, `common/annotationsDerived/en.xml`) — [https://github.com/unicode-org/cldr/tree/release-46](https://github.com/unicode-org/cldr/tree/release-46).
- **Giấy phép:** Unicode License v3 (**UNICODE-3.0**) — xem nguyên văn tại [licenses/UNICODE.txt](./licenses/UNICODE.txt).
- **Phạm vi sử dụng:** Sinh danh mục emoji, nhóm, thứ tự, tên và từ khoá tìm kiếm tiếng Việt/tiếng Anh trong `crates/xone-symbols/src/generated.rs`.

## 4. Bộ Sticker XONE (Bé Phím & Mèo Mướp Xô)
- **Chủ sở hữu:** XONE Media ([https://xone.vn](https://xone.vn)).
- **Phạm vi:** 28 tệp sticker (`.gif`, `.png`, `.webp`) trong `assets/stickers/xone/`, các nhân vật *Bé Phím*, *Mèo Mướp Xô* và logo **XONE**.
- **Bản quyền:** Tài sản thương hiệu thuộc quyền sở hữu của XONE Media, **không** thuộc phạm vi giấy phép mã nguồn mở MIT của dự án. Không được tách dùng riêng hoặc sửa đổi cho mục đích thương mại khác khi chưa có sự đồng ý của XONE Media.
