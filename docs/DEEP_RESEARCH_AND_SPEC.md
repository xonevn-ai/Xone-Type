# Nghiên Cứu Sâu & Đặc Tả Kỹ Thuật Toàn Diện — XONE Type

> Tài liệu này đóng vai trò **Bản Thiết Kế Kỹ Thuật Gốc (Engineering RFC)** cho **XONE Type** — Bộ gõ tiếng Việt đa nền tảng mã nguồn mở (MIT) thuộc hệ sinh thái [**XONE Media (`xone.vn`)**](https://xone.vn).
>
> Mục tiêu: Phân tích triệt để mọi góc cạnh của bài toán Bộ gõ tiếng Việt (IME) ở cấp độ hệ thống — từ âm vị học, chống gõ nhầm tiếng Anh, bộ từ điển, phím tắt theo từng OS, đến cơ chế hook/inject phím không lỗi trên **Windows, macOS và Ubuntu (Linux)**.

---

## 1. Phân Tích Bài Toán Cốt Lõi (Why Existing IMEs Fall Short)

Một bộ gõ tiếng Việt xuất sắc không chỉ là "biến `aa` thành `â`". Trải nghiệm thực tế của người dùng hiện đại (lập trình viên, nhân viên văn phòng, nhà sáng tạo) thường gõ **song ngữ Anh–Việt liên tục** trên nhiều loại ứng dụng (Terminal, VS Code, Chrome Address Bar, Notion, Slack, Word). Các lỗi phổ biến cần giải quyết triệt để:

1. **Biến dạng từ tiếng Anh / thuật ngữ kỹ thuật:** Gõ `what`, `software`, `browser`, `push`, `merge`, `fix`, `update`, `windows` bị biến thành `ưhat`, `sòtware`, `brơser`, `púh`...
2. **Nhảy con trỏ / mất chữ đầu trên macOS & Chromium:** Thanh địa chỉ Chrome/Safari (nơi có autocomplete), Electron apps (Slack, Discord, Notion) và Terminal thường bị lỗi khi bộ gõ gửi `Backspace` quá nhanh hoặc `InputMethodKit` bị lệch preedit.
3. **Phím tắt xung đột IDE:** Mặc định `Ctrl + Space` trùng Autocomplete trong VS Code/IntelliJ; `⌘ + Space` trùng Spotlight trên macOS.
4. **Phân mảnh Linux (X11 vs Wayland):** Bộ gõ cũ chỉ chạy X11 (`XIM`) bị vô hiệu hóa hoàn toàn trên Ubuntu mặc định dùng Wayland (GNOME).
5. **Giao diện lạc hậu hoặc nặng nề:** Thiếu đồng bộ với thẩm mỹ bản địa của macOS, Windows 11 và Ubuntu GNOME.

---

## 2. Âm Vị Học Tiếng Việt & Thuật Toán Chống Gõ Nhầm Tiếng Anh

### 2.1. Cấu trúc âm tiết tiếng Việt chuẩn
Một âm tiết tiếng Việt hợp lệ có cấu trúc tối đa:
$$\text{Syllable} = [\text{Initial Consonant (Âm đầu)}] + [\text{Glide (Âm đệm)}] + \text{Nucleus (Âm chính)} + [\text{Coda (Âm cuối)}] + \text{Tone}$$

- **Âm đầu hợp lệ:** `b, c, ch, d, đ, g, gh, gi, h, k, kh, l, m, n, ng, ngh, nh, p, ph, q (qu), r, s, t, th, tr, v, x`.
- **Các chữ cái KHÔNG bao giờ xuất hiện trong từ tiếng Việt thuần chuẩn:** `f, j, w, z` (ngoại trừ khi đang dùng làm phím điều khiển Telex hoặc bật Quick Consonant).
- **Cụm phụ âm đầu tiếng Anh (chắc chắn là từ ngoại lai → giữ nguyên raw):**
  `bl, br, cl, cr, dr, fl, fr, gl, gr, pl, pr, sc, sh, sk, sl, sm, sn, sp, st, sw, tw, wh, wr, str, scr, spr, spl, thr, sch`.
- **Âm cuối hợp lệ tiếng Việt:** `c, ch, m, n, ng, nh, p, t` (và các bán nguyên âm `i, y, o, u`). Bất kỳ âm cuối nào như `b, d, f, g (đứng lẻ), h (không sau c/n), j, k, l, r, s, v, w, x, z` ở cuối từ (khi không phải là phím bỏ dấu vừa nhấn) → không phải âm tiết Việt.

### 2.2. Chiến lược Auto-Restore thông minh (3 tầng)
1. **Tầng 1 — Phonotactic Guard (Âm vị học tức thì):** Kiểm tra cụm phụ âm đầu tiếng Anh (`wh...`, `str...`, `fl...`, `br...`). Ví dụ ngay khi gõ `wh` (`what`, `when`, `where`, `which`), engine lập tức nhận diện `wh` không phải âm đầu Việt và **tắt biến đổi `w -> ư`** cho từ đó.
2. **Tầng 2 — Vowel/Coda Validity Check:** Kiểm tra tổ hợp nguyên âm + phụ âm cuối hợp lệ trước khi giữ dấu. Nếu người dùng gõ tiếp ký tự phá vỡ cấu trúc vần Việt (ví dụ `sòtware` khi thêm `w/a/r/e` sau `t`), tự động **hoàn nguyên về `raw_buffer` (`software`)**.
3. **Tầng 3 — Danh sách từ mơ hồ (`data/english_wins.txt`):** Với các từ vừa là từ tiếng Anh thông dụng vừa hợp lệ theo âm tiết tiếng Việt, tra cứu nhanh (`binary_search`) lúc ngắt từ theo danh sách từ mơ hồ đã kiểm chứng từ corpus SCOWL & Tatoeba.

---

## 3. Hệ Thống Thao Tác, Shortcut & Tốc Ký

### 3.1. Bảng Phím Tắt Chuẩn Theo Từng OS (Zero-Conflict Defaults)

| Chức năng | macOS | Windows 11 | Ubuntu (GNOME/KDE) | Ghi chú |
| :--- | :--- | :--- | :--- | :--- |
| **Chuyển Anh ↔ Việt (`E` / `V`)** | Nhấn rồi thả `⌃⇧` (Double-Shift mặc định tắt) | `Ctrl + Shift` (khi thả, không có phím khác) | Để `Super+Space` cho GNOME xử lý | Tránh xung đột Spotlight / VS Code / JetBrains |
| **Hoàn nguyên từ vừa gõ (`Raw Restore`)** | `Esc` (chỉ khi từ đã biến đổi; tắt trong terminal/editor) | `Esc` (chỉ khi từ đã biến đổi; tắt trong terminal/editor) | `Esc` (chỉ khi từ đã biến đổi; tắt trong terminal/editor) | Không dùng `Ctrl+Backspace` |
| **Tạm tắt bộ gõ khi giữ phím** | Mặc định tắt (tuỳ chọn) | Mặc định tắt (tuỳ chọn) | Mặc định tắt (tuỳ chọn) | Tránh xung đột AltGr |
| **Mở nhanh Cài đặt** | `⌘ + ,` (chỉ trong cửa sổ app) | `Ctrl + ,` (chỉ trong cửa sổ app) | `Ctrl + ,` (chỉ trong cửa sổ app) | Chuẩn OS |

### 3.2. Các Thao Tác Nâng Cao (Power-User Ergonomics)
- **Kiểu bỏ dấu:** Hỗ trợ **Kiểu mới** (`hoà`, `thuý`, `khoẻ`) và **Kiểu cũ** (`hòa`, `thúy`, `khỏe`).
- **Tốc ký phụ âm (Quick Consonants — tùy chọn):**
  - Đầu từ: `f → ph`, `j → gi`, `w → qu`.
  - Cuối từ: `g → ng`, `h → nh`, `k → ch`.
- **Hoàn nguyên khi gõ lặp phím (Double-Key Revert):** `aa → â`, `aaa → aa`; `dd → đ`, `ddd → dd`; `as → á`, `ass → as`.
- **Chuẩn hóa đầu ra Unicode NFC:** Mọi chuỗi xuất ra 100% là **Unicode Dựng Sẵn (NFC)**, tuyệt đối không sinh NFD (tổ hợp) gây lỗi hiển thị giữa macOS và Windows.
- **Tự động viết hoa thông minh (tùy chọn):** Sau dấu `.`, `?`, `!`, `Enter`.
- **Per-App Input Memory:** Tự động ghi nhớ trạng thái `V` / `E` theo từng ứng dụng (ví dụ `Terminal`, `iTerm2`, `VS Code` tự về `E`; `Slack`, `Notion`, `Word`, `Chrome` tự về `V`).

---

## 4. Bộ Từ Điển & Macro / Gõ Tắt (`Snippet Engine`)

1. **Tầng 1 — Vietnamese Phonotactic Rules + Syllable Set:** Kiểm tra tính hợp lệ âm tiết Việt trong `< 10µs`.
2. **Tầng 2 — English Bypass Dictionary:** Danh sách từ tiếng Anh phổ thông & công nghệ nhúng sẵn (compact static set), hỗ trợ người dùng thêm từ ngoại lệ riêng (`User Whitelist`).
3. **Tầng 3 — Smart Macro / Gõ Tắt:**
   - Mở rộng chuỗi khi gõ phím kích hoạt (`Space`, `Enter`, hoặc dấu câu).
   - Hỗ trợ giữ nguyên chữ hoa/thường thông minh (*Smart Case*: `vn` → `Việt Nam`, `xone` → `XONE Media (https://xone.vn)`).
   - Hỗ trợ biến động (`@date`, `@time`) và **Import / Export** định dạng JSON/CSV tương thích với file gõ tắt của UniKey / EVKey / GoTiengViet.

---

## 5. Chiến Lược OS Input Pipeline (Đa Nền Tảng Thực Chiến)

```text
+-----------------------------------------------------------------------+
|  1. RUST CORE (crates/xone-ime-core) — Pure Rust, C-FFI & WASM        |
|     - Bảng luật âm tiết (Telex/VNI) + Phonotactics + English Guard    |
|     - Macro/Snippet Engine + Chuyển đổi văn bản + Unicode NFC         |
+-----------------------------------------------------------------------+
         |                       |                       |
         v                       v                       v
+-----------------+     +-----------------+     +-----------------+
|     macOS       |     |    Windows      |     |  Ubuntu/Linux   |
| CGEventTap +    |     | WH_KEYBOARD_LL  |     | Engine IBus     |
| App-Specific    |     | + Atomic        |     | (GNOME Wayland/ |
| Inject          |     | SendInput UTF16 |     | X11) + Fcitx5   |
+-----------------+     +-----------------+     +-----------------+
         |                       |                       |
         v                       v                       v
+-----------------+     +-----------------+     +-----------------+
|  macOS HIG UI   |     | Windows Fluent  |     | Ubuntu GTK4 /   |
|  Vibrancy +     |     | Mica / Acrylic  |     | Libadwaita +    |
|  Menu Bar Pop   |     | System Tray     |     | Top Bar Indic.  |
+-----------------+     +-----------------+     +-----------------+
```

### Lưu ý kỹ thuật quan trọng cho từng OS:
- **macOS:**
  - Dùng `CGEventTap` (cần quyền *Accessibility / Input Monitoring*) thay vì thuần `InputMethodKit` để tránh lỗi mất dấu gạch chân preedit trong Electron/Chrome/Terminal.
  - Áp dụng **App-Specific Injection Strategy**: phát hiện bundle ID (`com.google.Chrome`, `com.apple.Spotlight`, `com.googlecode.iterm2`, `com.microsoft.VSCode`) để chèn micro-delay hợp lý (1–3ms) giữa chuỗi `Backspace` và chuỗi ký tự mới, triệt tiêu lỗi mất ký tự đầu trên thanh địa chỉ trình duyệt.
- **Windows 11 / 10:**
  - Dùng `SetWindowsHookEx(WH_KEYBOARD_LL)` kết hợp `SendInput` gửi gói `INPUT` hàng loạt (atomic array gồm `N` phím `VK_BACK` + các ký tự `KEYEVENTF_UNICODE` UTF-16) kèm `dwExtraInfo` signature để hook nhận biết phím giả và bỏ qua, không bị vòng lặp vô tận.
- **Ubuntu / Linux (X11 & Wayland):**
  - Dùng **Engine IBus** (có sẵn trên Ubuntu GNOME, chạy cả X11 và Wayland qua D-Bus) trước và **Addon Fcitx5** (lớp C++ mỏng gọi `xone-ime-capi`) sau; không dùng `zwp_virtual_keyboard_v1` hay `uinput`.

---

© 2026 **XONE Media** ([https://xone.vn](https://xone.vn)) — Open Source (MIT License)
