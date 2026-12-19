# ADR-0003: Agent Rust, cửa sổ Cài đặt Tauri, IPC chỉ để điều khiển

**Trạng thái:** Chấp nhận · **Ngày:** 2026-12-19 · **Người quyết:** chủ dự án

## Phương án

| | A: ba UI bản địa | B: Tauri cho tất cả | **C: agent Rust + Cài đặt Tauri** |
|:---|:---|:---|:---|
| Cảm giác bản địa | tốt nhất | kém ở tray và menu | tray và menu bản địa; cửa sổ Cài đặt gần giống |
| Chạy nền | nhẹ | giữ webview | nhẹ, không webview |
| Ngôn ngữ phải bảo trì | Rust, Swift, C#, GTK | Rust, TypeScript | Rust, TypeScript |
| Mỗi thiết lập mới | làm ba lần | làm một lần | làm một lần |

## Quyết định: phương án C

```text
macOS, Windows:  xone-agent (hook + engine + tray)  ⇄  xone-settings (Tauri, mở khi cần)
Linux:           engine IBus hoặc addon Fcitx5      ⇄  xone-settings
```

- Trên GNOME, trạng thái `V/E` hiện qua thuộc tính của engine IBus; không viết tray riêng.
- Cửa sổ Cài đặt đóng là tiến trình thoát.
- Một bộ giao diện, ba bộ biến theo OS: phông hệ thống, màu nhấn, bo góc, vị trí nút, nền Mica/Vibrancy. Không viết ba shell.
- Xem lại nếu người dùng macOS chê cửa sổ Cài đặt. Vì nó là tiến trình riêng, thay bằng SwiftUI không động tới agent.

Mục tiêu cần đo, chưa phải cam kết: bộ cài khoảng 10 MB; agent dưới 20 MB RAM khi chạy nền. Trên Linux, WebKitGTK là gói phụ thuộc, không tính trong `.deb`.

## IPC

- **File cấu hình TOML là nguồn sự thật**, có số phiên bản, ghi kiểu thay thế nguyên file. Agent chạy được khi không có cửa sổ Cài đặt.
- Kênh điều khiển: Unix socket trong thư mục riêng của người dùng, hoặc named pipe chỉ cho người dùng hiện tại và chặn truy cập từ xa. JSON từng dòng, có trường `v`.

| Lệnh | Việc |
|:---|:---|
| `hello` | trao đổi phiên bản |
| `reload_config` | đọc lại file |
| `get_status` | `V/E`, quyền, Secure Input, lỗi hook |
| `set_enabled` | bật/tắt |
| `status_changed` | agent báo ra |

**Kênh này không bao giờ mang phím, từ đang gõ hay nội dung ô nhập.** Không có lệnh gỡ lỗi nào phá luật đó.

Nhớ trạng thái theo ứng dụng chỉ lưu mã ứng dụng và `V/E`, tắt và xoá được trong Cài đặt.
