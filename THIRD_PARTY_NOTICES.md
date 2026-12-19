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
