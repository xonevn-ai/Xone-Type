# ADR-0002: Nhận và chèn phím trên từng hệ điều hành

**Trạng thái:** Chấp nhận · **Ngày:** 2026-12-19 · **Người quyết:** chủ dự án

## Quyết định chung

Mỗi OS **một** đường chính ở v1. Engine chạy cùng tiến trình với nơi nhận phím; IPC không nằm trên đường đi của phím. `xone-session` giữ phần dùng chung: phím tắt, trạng thái theo ứng dụng, lúc nào xoá bộ đệm, chọn cách chèn.

Bộ đệm bị xoá khi: đổi ứng dụng hoặc ô nhập, nhấp chuột, phím mũi tên/Home/End, tổ hợp có phím bổ trợ, ô mật khẩu.

## macOS: chỉ `CGEventTap`

| Phương án | Nhận xét |
|:---|:---|
| **`CGEventTap`** | một đường mã, không có gạch chân; cần quyền Accessibility và phải xử lý khác biệt giữa các ứng dụng |
| `InputMethodKit` | không cần Accessibility; phụ thuộc cách từng ứng dụng xử lý chữ đang gõ |
| Cả hai cùng lúc | hai đường mã, hai bộ lỗi, trạng thái dễ lệch. Loại |

```text
crates/xone-os-macos/src/
  tap.rs          tap trên luồng riêng; bật lại khi hệ thống tắt tap
  inject.rs       các cách chèn
  focus.rs        ứng dụng đang dùng, ô đang nhập
  secure.rs       theo dõi Secure Input
  permission.rs   kiểm tra và hướng dẫn cấp quyền
  hotkey.rs       phím tắt chỉ gồm phím bổ trợ, nhấn đúp Shift
```

- **Micro-delay không phải cách chữa chính.** Trên thanh địa chỉ, phần gợi ý đang được bôi chọn nên phím xoá đầu tiên chỉ xoá phần gợi ý. Đó là lỗi trình tự, không phải tốc độ. Ba cách chèn, chọn theo bundle ID: xoá lùi rồi chèn (mặc định); bỏ phần gợi ý rồi mới xoá; chọn ngược rồi thay. Delay chỉ là tham số cuối cùng cho ứng dụng đã chứng minh là cần, và không được ngủ trong callback.
- **Secure Input:** tap không nhận phím. Xoá bộ đệm, hiện trạng thái trên menu bar, không tìm cách vượt.
- **Quyền:** dự kiến chỉ cần Accessibility cho tap có quyền sửa sự kiện. Spike phải xác nhận có cần thêm Input Monitoring không.
- **Sự kiện tự chèn** mang dấu riêng trong `kCGEventSourceUserData` để bỏ qua.

## Windows: `WH_KEYBOARD_LL` + `SendInput`

| Phương án | Nhận xét |
|:---|:---|
| **Hook + `SendInput`** | một tiến trình; bị UIPI và một số game chặn |
| TSF | đúng chuẩn Windows, nhưng là DLL nạp vào mọi ứng dụng, phải có đủ kiến trúc; lỗi của ta làm sập ứng dụng khác. Để sau v1 |

- Một lần `SendInput` cho cả phím xoá và chuỗi `KEYEVENTF_UNICODE`, có dấu riêng trong `dwExtraInfo`. Lỗi gợi ý trên trình duyệt và Excel xử lý như macOS.
- Callback phải trả về nhanh: Windows có thể lặng lẽ gỡ hook quá thời gian chờ. Cần cơ chế tự phát hiện và gắn lại, cả sau khi mở khoá máy.
- **Cửa sổ quyền admin:** dùng `uiAccess="true"`. Cách này đòi ký số và cài trong `Program Files`. Bản chưa ký không hỗ trợ và phải nói rõ. Không mặc định chạy toàn bộ bộ gõ bằng quyền admin.
- **Game:** tự tắt khi toàn màn hình độc quyền và theo danh sách ứng dụng. Không tìm cách vượt chống gian lận.

## Linux: IBus trước, Fcitx5 sau

Mã nguồn Mutter (nhánh `main` và `gnome-46`, `src/meson.build`) chỉ khai báo `text-input-unstable-v3`. Không có `virtual-keyboard` và `input-method`. Vì vậy `zwp_virtual_keyboard_v1` **không chạy trên GNOME Wayland của Ubuntu 24.04**.

| Phương án | Nhận xét |
|:---|:---|
| **Engine IBus** | có sẵn trên Ubuntu GNOME; chạy cả X11 và Wayland; viết thuần Rust qua D-Bus |
| **Addon Fcitx5** | cần cho KDE và người dùng Fcitx5; lớp C++ mỏng gọi `xone-ime-capi` |
| `zwp_virtual_keyboard_v1` | không chạy trên GNOME. Loại |
| `uinput` | cần quyền cao, chỉ phát mã phím nên không gửi được Unicode tuỳ ý. Loại |

- Mặc định dùng preedit. Sửa trực tiếp bằng surrounding text chỉ bật cho ứng dụng đã kiểm.
- Ô khai báo là mật khẩu thì cho phím đi thẳng.

## Phím tắt mặc định phải sửa

| Trong spec | Va chạm | Đề xuất |
|:---|:---|:---|
| macOS `⌃Space` | chuyển nguồn nhập của hệ thống; gợi ý mã trong VS Code | nhấn rồi thả `⌃⇧` |
| Nhấn đúp `Shift` | Search Everywhere của JetBrains | có, nhưng mặc định tắt |
| Windows `Ctrl+Shift` | chuyển bố cục bàn phím nếu máy có nhiều bố cục | giữ, chỉ nhận khi thả phím và không có phím khác |
| Ubuntu `Super+Space` | chính là phím chuyển nguồn nhập của GNOME | để GNOME xử lý |
| `Ctrl+Backspace` để hoàn nguyên | xoá cả từ trên Windows/Linux | bỏ |
| `Esc` để hoàn nguyên | thoát chế độ trong Vim | chỉ nhận khi từ đã bị biến đổi; tắt trong terminal và editor |
| Ubuntu `Ctrl+Shift+U` | nhập mã Unicode của GTK/IBus | không đặt mặc định |
| Giữ `Right Alt` | AltGr trên nhiều bố cục | mặc định tắt |
| `Ctrl+,` / `⌘,` toàn cục | Cài đặt của ứng dụng đang dùng | chỉ nhận trong cửa sổ của ta |

## Chuyển đổi vùng chọn

Đọc vùng chọn qua API trợ năng trước. Nếu không được mới dùng clipboard, có khôi phục nội dung cũ. Rủi ro còn lại: trình quản lý clipboard có thể lưu đoạn văn bản; phải ghi trong tài liệu.

## Spike bắt buộc trước khi viết bản thật

| Spike | Câu hỏi | Qua khi |
|:---|:---|:---|
| macOS | Cách chèn nào đúng trên Chrome, Safari, Slack, VS Code, Terminal, iTerm2, Spotlight? | 1.000 từ phát tự động ở 120 và 200 WPM, không sai ký tự |
| Windows | `uiAccess` có nhận và chèn được vào cửa sổ admin không? | thử với bản ký bằng chứng thư tự tạo |
| Ubuntu 24.04 | Preedit có đúng trên GTK4, Firefox, Chrome, VS Code, Terminal không? | như macOS |
