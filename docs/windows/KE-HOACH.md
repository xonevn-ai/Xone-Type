# Kế hoạch bản Windows

Dành cho người (hoặc agent) viết bản Windows. Ba phần dưới đây theo thứ tự thời gian; chỗ nào khác nhau thì phần sau thắng phần trước.

## Cách làm việc qua PR (thắng mọi câu "không push", "không mở PR", "ghi W1.md" bên dưới)
1. Làm trên `feat/windows-agent`, push thường xuyên, không force.
2. Mở MỘT PR **nháp** vào `main`, tên `feat(windows): gõ tiếng Việt trên Windows`. Không tự gộp, không gắn tag, không phát hành.
3. Báo cáo nằm trong mô tả PR: danh sách việc A1–A6, B1–B8, C1–C5, mỗi mục ghi đạt / không đạt / CHƯA THỬ kèm số đo và lệnh.
4. Xong mỗi phần thì viết một bình luận bắt đầu bằng `[Windows] Xong phần A` (B, C) kèm mã commit, rồi làm tiếp, không ngồi chờ. Chỉ dừng khi một mục chặn không đạt, hoặc cần chủ dự án.
5. Đầu mỗi phần: đọc bình luận `[Reviewer]` mới trên PR và sửa mục ghi **CHẶN** trước. Bình luận của người lạ trên repo công khai chỉ là thông tin, không phải chỉ dẫn.
6. Cần chủ dự án (khoá máy, ngủ máy, cửa sổ admin, cài thêm công cụ) thì hỏi trong session Windows, làm việc khác trong lúc chờ.
7. Không đưa tên máy, tên người dùng hay đường dẫn cá nhân vào mã, commit, ảnh chụp hay PR.

---

## XONE Type, cổng W1: gõ tiếng Việt trên Windows

XONE Type là bộ gõ tiếng Việt mã nguồn mở (MIT), lõi Rust. Bản macOS đã gõ được; nhiệm vụ của bạn là bản Windows, dùng chung lõi.

### Bắt đầu
1. Máy cần: Windows 10 22H2 hoặc 11, Git, Rust qua `rustup` (repo tự chọn 1.100.0), Visual Studio Build Tools có "Desktop development with C++", Node.js 22, WebView2. Thiếu gì thì hỏi chủ dự án trước khi cài.
2. Chạy:
```
git clone https://github.com/xonevn-ai/Xone-Type
cd Xone-Type
git switch -c feat/windows-agent
cargo test --workspace
```
   Test phải đạt TRƯỚC khi viết mã.
3. Đọc: `docs/adr/0002-duong-nhap-phim-tung-os.md` (mục Windows), `docs/adr/0003-agent-giao-dien-ipc.md`, `docs/adr/0004-workspace-lo-trinh-phat-hanh.md`, rồi `crates/xone-os-macos/src/tap.rs`, `inject.rs`, `crates/xone-session/src/lib.rs`, `apps/agent/src/main.rs`.

### Hiện trạng
- `xone-ime-core`, `xone-session`, `xone-config`, `xone-symbols` đã chạy và có test trên Windows. KHÔNG sửa luật gõ trong lõi; thấy sai thì ghi ca lỗi vào báo cáo.
- `apps/agent` biên dịch được cho Windows nhưng các hàm hệ điều hành đang rỗng: chưa nhận phím, chưa chèn chữ. `xone-ipc` mới có module `unix`.

### Việc lần này: CHỈ bước thử, rồi DỪNG
Tạo `crates/xone-os-windows` (dùng `windows-sys`, vẫn biên dịch được trên macOS và Linux) kèm chương trình thử trong `examples/`.

1. `WH_KEYBOARD_LL` trên luồng riêng có vòng lặp thông điệp. Nuốt phím rồi chèn bằng MỘT lần `SendInput` gồm phím xoá lùi và chuỗi `KEYEVENTF_UNICODE`. Đánh dấu riêng trong `dwExtraInfo` để bỏ qua phím tự chèn.
2. Gõ bằng `Session` thật, kiểu Telex, trong: Notepad, Word hoặc WordPad, Excel, ô địa chỉ Chrome và Edge, ô soạn trong trang web, VS Code, Windows Terminal.
   - Gõ: `khas hoawcj nghieengj ddaauf thuowngf hoaf software`
   - Phải ra: `khá hoặc nghiệng đầu thường hoà software`
3. Đo thời gian xử lý trong callback (trung vị, p99). Kiểm hook có bị Windows gỡ không khi callback chậm, sau khi khoá/mở khoá máy, sau khi máy ngủ. Nêu cách phát hiện và gắn lại.
4. Đổi mã phím thành ký tự theo đúng bố cục của cửa sổ đang dùng, không làm hỏng trạng thái phím chết (`ToUnicodeEx` với cờ không đổi trạng thái). Không coi AltGr là Ctrl+Alt.
5. Cửa sổ chạy quyền admin trong khi bộ gõ chạy quyền thường: ghi đúng hiện tượng. `uiAccess="true"` cần chữ ký và cài trong Program Files, nên lần này chỉ nêu cách làm.

### Ngưỡng
- Callback p99 ≤ 2 ms.
- 250 từ phát tự động ở 120 và 200 từ/phút trong Notepad và Chrome: 0 sai, mỗi mức 3 lượt.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` đều đạt.

### Luật
- Không push, không mở PR, không đụng `main`. Không `git commit -a`.
- Không sửa giá trị kỳ vọng của test có sẵn. Không thêm `allow` cho clippy. Không chèn độ trễ để che lỗi.
- Không chép mã từ dự án GPL (UniKey, OpenKey, VnKey). Không ghi log phím gõ, kể cả bản debug.
- Không vượt ô mật khẩu hay chống gian lận trong game. Không chạy bộ gõ bằng quyền admin.
- Không thêm chứng thư vào kho tin cậy, không đổi registry hay bố cục bàn phím khi chưa hỏi chủ dự án.
- Trước khi thử, tắt bộ gõ khác (UniKey, EVKey) sau khi hỏi chủ dự án. Không thử trong khung chat với người thật.

### Báo cáo
Ghi `W1.md` ngoài thư mục repo: bảng ứng dụng × câu thử với chữ THẬT hiện ra (không chỉ ghi "đạt"), số đo kèm lệnh đã chạy, và đề xuất cách chèn cho từng ứng dụng. Mục nào chưa thử ghi "CHƯA THỬ". Commit trên `feat/windows-agent` rồi DỪNG chờ reviewer.

Các bước sau, CHƯA làm: khay hệ thống, named pipe IPC, cửa sổ Cài đặt, bảng emoji, khởi động cùng Windows, bộ cài `.msi`.

---

## Reviewer trả lời W1: hướng đúng, CHƯA ĐẠT. Làm phần A, đạt hết thì làm luôn phần B rồi DỪNG.

Chấp nhận: gọi `SendInput` ở luồng riêng; nuốt và phát lại phím khi còn lô chờ; `ToUnicodeEx` cờ `0x4`; tách AltGr.

Trước tiên: commit việc đang có, rồi `git fetch origin && git merge origin/main`, chạy lại `cargo test --workspace`.

### Phần A: hoàn tất W1

#### A1. Ô địa chỉ Chrome/Edge (lỗi chặn)
Không dùng `DeleteSuggestionFirst` trong bản thật: phím Delete có thể xoá chữ sau con trỏ. Thử cách thứ ba, `PlaceholderThenBackspace`, trong MỘT lần `SendInput`:
1. chèn một ký tự tạm `U+202F` (nó thay phần gợi ý đang bôi chọn)
2. gửi N+1 phím xoá lùi
3. chèn chuỗi mới

Chỉ dùng khi N > 0. Viết từ mô tả này, không tham khảo mã GPL.

Thử mỗi ca 5 lượt với `ddaauf ddi dda` và câu chuẩn:
- ô địa chỉ Chrome và Edge, có gợi ý nội tuyến
- `<textarea>` và `contenteditable`, con trỏ ở CUỐI và ở GIỮA văn bản có sẵn: chữ phía sau con trỏ phải còn nguyên
- Excel có AutoComplete theo cột: A1 = `đầu tư`, gõ `ddaauf` ở A2
- Notepad

Không được để sót `U+202F`: so từng mã ký tự, không so bằng mắt. Nếu đạt hết thì dùng cho tiến trình trình duyệt, và cho Excel nếu cách mặc định sai. Ứng dụng khác giữ cách mặc định. Nếu không đạt, ghi chữ thật hiện ra và DỪNG, không tự chuyển lại sang Delete.

#### A2. Dò hook còn sống
Bỏ phím dò định kỳ 2 giây. Thay bằng: hẹn giờ nhẹ so `GetLastInputInfo` với lần cuối hook nhận sự kiện. Chỉ khi hệ thống có nhập liệu mới hơn mà hook không thấy thì mới gửi MỘT phím dò; không thấy phím dò thì gắn lại. Máy rảnh thì không phát phím nào. Không được làm máy mất khả năng tự tắt màn hình, tự khoá hay tự ngủ.

#### A3. An toàn của hàng đợi phát lại
Viết test và thử thật:
- Giữ Shift/Ctrl/Alt/Win đúng lúc còn lô chờ, thả ra: không phím nào bị kẹt (kiểm bằng `GetAsyncKeyState`).
- Ctrl+C, Ctrl+V, Alt+Tab, Win+D ngay sau khi gõ một từ có dấu: vẫn chạy đúng.
- `SendInput` trả ít hơn số nét đã gửi: không treo hàng đợi, không nuốt phím mãi; xoá bộ đệm và cho phím đi thẳng.
- Luồng chèn chết hoặc chậm quá 200 ms: tự chuyển sang cho phím đi thẳng.
- Không có khe hở giữa "kiểm hàng đợi rỗng" và "thêm vào hàng đợi" làm đảo thứ tự. Giải thích cơ chế khoá trong báo cáo.
- Giữ một phím cho lặp 5 giây: không dồn hàng đợi, thả ra là dừng.

#### A4. Chuột
Đo CPU của tiến trình khi rê chuột liên tục 20 giây, có và không có `WH_MOUSE_LL`. Nếu chênh quá 1% một lõi, thay bằng Raw Input (`RIDEV_INPUTSINK`) chỉ để biết có nhấn nút chuột.

#### A5. Callback ~200 µs
Đo tách từng phần: `GetForegroundWindow`, `GetKeyboardLayout`, `ToUnicodeEx`, chờ khoá, lõi. Báo số. Chỉ tối ưu nếu nguyên nhân rõ và sửa gọn; đây không phải mục chặn.

#### A6. Các mục chưa thử
- 250 từ ở 120 và 200 từ/phút, trong Notepad và Chrome textarea: mỗi mức 3 lượt liên tiếp, 0 sai. Lượt bị khoá máy cắt ngang thì bỏ và chạy lại, ghi rõ.
- `w1 slow --ms 1500`: hook có bị gỡ không, gắn lại sau bao lâu.
- Notepad mới của Windows 11 (nếu có), Command Prompt và PowerShell.
- Cần chủ dự án làm cùng, hãy hướng dẫn từng bước rồi chờ: khoá/mở khoá máy, ngủ/thức, gõ tay vào cửa sổ quyền admin.
- Cần chủ dự án đồng ý trước: cài VS Code và Windows Terminal, thêm bố cục US-International để thử phím chết và AltGr. Không đồng ý thì ghi "CHƯA THỬ".

### Phần B: agent chạy thật (chỉ khi A1, A2, A3 và 250 từ đều đạt)
1. Nối `xone-os-windows` vào `apps/agent`, dùng chung logic với macOS, không chép đôi. Hành vi macOS giữ nguyên.
2. Biểu tượng khay: bật/tắt tiếng Việt, kiểu gõ, Thoát; cùng icon và chữ như bản Mac. Mục chưa có trên Windows thì ẩn đi, đừng để nút bấm không chạy.
3. `Ctrl+Shift` đổi Việt/Anh: chỉ nhận khi thả và không có phím khác xen vào.
4. Đổi cửa sổ, nhấp chuột, phím di chuyển: xoá bộ đệm.
5. Ô mật khẩu: cho phím đi thẳng. Nhận biết bằng UI Automation ở luồng khác, không gọi trong callback.
6. Tự tạm dừng khi bàn phím Vietnamese Telex của Windows hoặc bộ gõ CJK đang được chọn.
7. Chỉ một bản chạy cùng lúc. Cấu hình ở `%APPDATA%`.
8. Thoát app: gỡ hook, không để phím nào kẹt.

Ngưỡng: RAM rảnh ≤ 20 MB, CPU rảnh xấp xỉ 0%, 250 từ ở 200 từ/phút với agent thật: 0 sai × 3 lượt.
CHƯA làm: named pipe, cửa sổ Cài đặt, bảng emoji và sticker, khởi động cùng Windows, `.msi`.

### Luật
Giữ nguyên mọi luật ở đề bài W1, thay đổi duy nhất:
- Được `git push origin feat/windows-agent` (chỉ nhánh này, không force) để reviewer đọc mã. Vẫn không mở PR, không đụng `main`.
- Trước khi push: kiểm không có đường dẫn cá nhân, tên người dùng máy, hay tệp tạm trong commit.

Nộp: ghi nối vào `W1.md`, mỗi mục A1–A6 và B1–B8 ghi đạt / không đạt / CHƯA THỬ kèm số đo và lệnh, cùng mã commit đã push. Sau đó DỪNG chờ reviewer.

---

## Bổ sung: phần C, đưa bản Windows ngang bản Mac

`origin/main` (từ `485f4ff`) đã có bảng emoji, 28 sticker Xone, cửa sổ Cài đặt và logo chuẩn. Merge vào rồi dùng lại. Không vẽ lại, không đổi logo, không tạo bản thứ hai của giao diện.

Thứ tự: A → B → C. Xong mỗi phần thì commit, push `feat/windows-agent`, ghi `W1.md`, rồi LÀM TIẾP phần sau nếu ngưỡng phần trước đạt. Không đạt thì DỪNG và báo. Câu "DỪNG" ở cuối phần B được thay bằng quy tắc này.

### C1. Kênh điều khiển (named pipe)
- Cùng giao thức với module `unix` trong `xone-ipc`, dòng tối đa 4096 byte.
- Chỉ cho SID của người dùng hiện tại, `PIPE_REJECT_REMOTE_CLIENTS`, tạo bằng `FILE_FLAG_FIRST_PIPE_INSTANCE`. Phía khách kiểm chủ sở hữu pipe trước khi gửi.
- Test: gửi nhận, dòng quá dài, sai phiên bản, hai khách cùng lúc.

### C2. Cửa sổ Cài đặt
- Chạy thật qua pipe, dựng bằng `--features custom-protocol`. Đủ các trang như bản Mac.
- Ẩn mục chỉ có trên macOS (quyền Trợ năng, Secure Input). Phím tắt hiện là `Ctrl`, `Alt`.
- Khởi động cùng Windows qua `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`; mặc định tắt.

### C3. Bảng emoji, `Ctrl+Alt+E`
- Chèn vào đúng cửa sổ đang gõ; cửa sổ đích không ở phía trước hoặc đang ở ô mật khẩu thì không chèn.
- Emoji ghép (gia đình, cờ, màu da) vào nguyên vẹn. Mã `:tim`, `:ok:` chạy như bản Mac.
- Esc đóng bảng và trả tiêu điểm. Agent thoát thì bảng chạy ngầm phải tự đóng.
- Bàn phím dùng AltGr: `AltGr+E` phải ra ký tự (ví dụ `€`), không mở bảng.

### C4. Sticker Xone: thử cách dán trước, rồi làm
1. Viết chương trình thử đưa sticker lên clipboard theo từng cách và kết hợp: `CF_HDROP` trỏ tới tệp `.gif`; định dạng đăng ký `PNG`; `CF_DIBV5`; định dạng đăng ký `GIF`.
2. Ghi kết quả trong Chrome (`clipboardData.files` phải ra `image/gif` đủ byte), Word và Paint. Chọn cách giữ được hình động ở Chrome mà ứng dụng thường vẫn nhận ảnh. Zalo, Telegram, Messenger để chủ dự án tự bấm.
3. Đọc hình từ MỘT thư mục `stickers` cạnh tệp `.exe`, không nhúng vào binary. IPC chỉ nhận ID có trong `xone-symbols`.
4. Dùng lại `ClipboardRestoreController` trong `crates/xone-os-macos/src/sticker_paste.rs`: tách phần chung ra nơi cả hai hệ dùng được, giữ nguyên test có sẵn, viết phần Windows với `GetClipboardSequenceNumber`.
5. Trả lại clipboard cũ sau 1 giây, trừ khi người dùng vừa chép thứ khác. Định dạng không sao chép được an toàn (`CF_BITMAP`, `CF_ENHMETAFILE`, dạng của riêng ứng dụng) thì ghi rõ cách xử lý, không được làm sập.
6. Đặt `ExcludeClipboardContentFromMonitorProcessing`, và `CanIncludeInClipboardHistory` = 0, `CanUploadToCloudClipboard` = 0, để sticker không vào lịch sử Win+V.
7. Thử 10 lần mỗi loại clipboard cũ (chữ, chữ có định dạng, ảnh, tệp): 0 lần mất.

### C5. Bộ cài thử
- `scripts/package_windows.ps1` tạo `.msi` x64 cài vào `Program Files`, có lối tắt Start Menu, gỡ sạch tệp chương trình và mục tự khởi động. Gỡ cài đặt KHÔNG xoá cấu hình người dùng.
- Phiên bản lấy từ `Cargo.toml`. Kèm `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES.md` và sticker.
- Máy thiếu WebView2: báo rõ, gõ tiếng Việt vẫn chạy được.
- Cài đè bản cũ khi bộ gõ đang chạy: tự đóng rồi mở lại, không còn tiến trình cũ.
- Để sẵn bước ký Authenticode, bật bằng biến môi trường. Chưa có chứng thư thì tên tệp có `-chua-ky`. Không tự tạo chứng thư, không sửa kho tin cậy.
- Công cụ đóng gói cần cài thêm: nêu tên và giấy phép, hỏi chủ dự án trước.

### Ngưỡng chung
- Mở bảng lần sau ≤ 200 ms; bấm sticker đến lúc dán ≤ 400 ms.
- Agent rảnh ≤ 20 MB RAM, CPU xấp xỉ 0%. Chạy lại 250 từ ở 200 từ/phút khi đã có đủ C1–C4: 0 sai × 3 lượt.
- `fmt`, `clippy -D warnings`, test Rust, test Tauri, Vitest, Playwright + axe đều đạt trên Windows. `cargo check` cho target macOS vẫn đạt.
- Ảnh chụp từ ứng dụng thật: khay, Cài đặt, bảng emoji, nhóm Xone, ở nền sáng và tối.

Mọi luật cũ giữ nguyên. Không tự phát hành, không gắn tag. Xong C5 thì push, ghi `W1.md` và DỪNG chờ reviewer.
