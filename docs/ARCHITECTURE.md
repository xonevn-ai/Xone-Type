# Kiến Trúc Kỹ Thuật — XONE Type

> **Tầm nhìn:** Xây dựng một bộ gõ tiếng Việt mã nguồn mở thế hệ mới có độ trễ dưới 0.1ms/phím, giao diện kính mờ hiện đại, chạy mượt mà đồng nhất trên **Windows**, **macOS** và **Ubuntu (Linux)** — không thu thập dữ liệu người dùng (Zero-Telemetry / Zero-PII).

---

## 1. Sơ Đồ Kiến Trúc 3 Lớp (3-Layer Architecture)

```text
+-----------------------------------------------------------------------+
|                PER-OS NATIVE UI & CONTROL CENTER                      |
|   1 lõi Rust dùng chung — 3 bộ biến giao diện theo từng OS:           |
|   - macOS:   Apple HIG (Vibrancy, Popover, Native Controls)           |
|   - Windows: Fluent Design 2 (Mica/Acrylic, System Tray Flyout)       |
|   - Ubuntu:  GTK4 / Libadwaita (NavigationSplitView, IBus Status)     |
+-----------------------------------+-----------------------------------+
                                    | IPC (Unix Socket / Named Pipe + TOML)
+-----------------------------------v-----------------------------------+
|                   OS HOOK & PLATFORM ADAPTERS                         |
|   - macOS:   CGEventTap (một đường chính)                             |
|   - Windows: WH_KEYBOARD_LL + Atomic SendInput UTF-16                 |
|   - Linux:   Engine IBus (GNOME Wayland/X11) + Addon Fcitx5           |
+-----------------------------------+-----------------------------------+
                                    | In-Process Call (không qua IPC)
+-----------------------------------v-----------------------------------+
|                   CORE IME ENGINE (xone-ime-core)                     |
|   Pure Rust (No-OS Dependency, Memory-Safe, Unicode NFC)              |
|   - Bảng luật âm tiết (Telex / VNI) + dựng lại từ phím thô            |
|   - Bảng đặt dấu chuẩn Mới (oà/uý) & Cũ (òa/úy)                       |
|   - Hoàn nguyên phím lặp & danh sách từ mơ hồ lúc ngắt từ             |
+-----------------------------------------------------------------------+
```

---

## 2. Nguyên Tắc Thiết Kế Cốt Lõi

1. **Tách Rời Lõi Nghiệp Vụ (`crates/xone-ime-core`):**
   - Viết 100% bằng Rust thuần, không phụ thuộc API hệ điều hành.
   - Dễ dàng biên dịch sang **Native Binary**, **C-FFI** hoặc **WebAssembly (WASM)** để chạy trực tiếp trên trình duyệt (Playground) mà vẫn giữ nguyên 100% hành vi như bản Desktop.
2. **Bảo Mật & Quyền Riêng Tư Tuyệt Đối (Zero-Keylogger Guarantee):**
   - Bộ đệm âm tiết (`raw_buffer`, `composed`) chỉ tồn tại trong RAM cho từ đang gõ hiện tại và tự động xóa (`reset()`) ngay khi gặp khoảng trắng, dấu câu hoặc chuyển cửa sổ.
   - Không ghi log phím, không gửi dữ liệu qua mạng, mã nguồn mở hoàn toàn để cộng đồng kiểm toán.
3. **Hiệu Năng Cấp Hệ Thống (Native Footprint):**
   - Dùng **Tauri v2** thay vì Electron giúp giảm dung lượng bộ cài từ ~150MB xuống **~10MB**, tiêu thụ RAM dưới 30MB khi chạy nền.

---

© 2026 **XONE Media** ([https://xone.vn](https://xone.vn))
