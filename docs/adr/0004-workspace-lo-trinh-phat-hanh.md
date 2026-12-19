# ADR-0004: Workspace, lộ trình, CI/CD, ký số, giấy phép

**Trạng thái:** Chấp nhận · **Ngày:** 2026-12-19 · **Người quyết:** chủ dự án

## Cấu trúc đích

```text
crates/
  xone-ime-core        lõi thuần: compose, Edit, macro, chuyển đổi văn bản
  xone-ime-capi        C ABI cho Fcitx5
  xone-ime-wasm        bản chạy thử trên web
  xone-config          cấu hình TOML, nâng phiên bản, nhập bảng gõ tắt
  xone-session         phím tắt, trạng thái theo ứng dụng, chọn cách chèn
  xone-ipc             kênh điều khiển
  xone-os-macos
  xone-os-windows
  xone-os-linux-ibus
apps/
  agent                macOS và Windows
  settings             Tauri v2 + React (chuyển từ src/ hiện tại)
linux/fcitx5-xone      lớp C++ mỏng
packaging/             macos, windows, debian
tests/corpus           danh sách âm tiết, từ tiếng Anh, từ mơ hồ
fuzz/
docs/adr/
```

`xone-ime-core` không phụ thuộc crate nào khác trong workspace. Chỉ tạo crate khi tới mốc của nó, không dựng sẵn vỏ rỗng.

## Lộ trình

Thứ tự phát triển: **macOS xong hẳn (agent, Cài đặt, `.dmg`) → Windows → Ubuntu**. Spike của mỗi OS làm ở đầu phần OS đó.

| Mốc | Nội dung | Xong khi |
|:---|:---|:---|
| 0 | Lõi v2 | đạt 5 điều kiện của ADR-0001 |
| 1 (macOS) | M1: spike `CGEventTap`, agent, menu bar, `.app`; M2: tinh chỉnh ứng dụng thực tế; M3: cửa sổ Cài đặt, IPC, `.dmg` ký số | dùng hằng ngày trên macOS, cài từ `.dmg` không bị chặn |
| 2 (Windows) | Spike `WH_KEYBOARD_LL` + `uiAccess`, agent, tray, Cài đặt, `.msi` ký số | dùng hằng ngày trên Windows |
| 3 (Ubuntu) | Spike IBus GNOME 24.04, engine IBus, Cài đặt, `.deb` | cài mới trên Ubuntu 24.04 là gõ được |
| 4 | Phát hành 1.0 | đủ 3 OS ổn định |
| Sau 1.0 | Fcitx5, TSF | theo nhu cầu thật |

## CI/CD

- **Mỗi PR:** `fmt`, `clippy -D warnings`, test trên ba OS, corpus, `cargo-deny` (giấy phép và lỗ hổng), build WASM.
- **Hằng đêm:** fuzz, benchmark.
- **Khi gắn tag `v*`:** build → ký → kiểm chữ ký → bản phát hành nháp kèm SHA-256 và chứng thực nguồn gốc của GitHub. Người thật bấm phát hành.
- Khoá ký nằm trong GitHub Environment cần người duyệt. PR từ fork không chạm tới được.

| OS | Gói | Ký |
|:---|:---|:---|
| macOS | `.dmg` chứa app Universal (gộp `aarch64` và `x86_64`) | Developer ID, hardened runtime, `notarytool`, `stapler` |
| Windows | `.msi` cài vào `Program Files` | Authenticode, có dấu thời gian |
| Ubuntu | `.deb` cho `amd64`, `arm64` | ký kho APT khi có kho; trước đó dùng SHA-256 |

- **Windows:** Azure Artifact Signing (chứng thư Public Trust) không nhận tổ chức tại Việt Nam theo [danh sách của Microsoft](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart). Phải mua chứng thư OV từ CA có khoá trên đám mây hoặc HSM, hoặc xin chương trình ký cho mã nguồn mở. Khởi động từ mốc 2 vì xác minh tổ chức mất thời gian.
- **macOS:** cần tài khoản Apple Developer trước mốc 2. Đổi danh tính ký khiến người dùng phải cấp lại quyền Accessibility.
- **Bỏ `.AppImage`:** engine IBus phải đăng ký trong thư mục hệ thống, AppImage không làm việc đó.

## Giấy phép

| Dự án | Giấy phép (GitHub, 2026-12-19) | Được làm gì |
|:---|:---|:---|
| OpenKey, ibus-bamboo, fcitx5-lotus, VnKey | GPL-3.0 | không chép mã vào dự án MIT này |
| Gõ Nhanh, goxkey | BSD-3-Clause | dùng lại được nếu giữ thông báo bản quyền |

- Danh sách âm tiết và từ tiếng Anh cũng phải có giấy phép rõ ràng, ghi nguồn trong `tests/corpus/SOURCES.md`.
- `NOTICE` đang yêu cầu ghi nhận XONE Media khi dùng mã. MIT chỉ buộc giữ thông báo bản quyền và giấy phép. Nên đổi thành lời đề nghị.

## Vị trí so với Gõ Nhanh

[Gõ Nhanh](https://github.com/khaphanspace/gonhanh.org) cũng là bộ gõ lõi Rust, giấy phép thoáng, đang phát triển hằng ngày. "Viết bằng Rust", "mã nguồn mở" và "dưới 0,1 ms" vì vậy không phải điểm khác biệt.

Đề xuất điểm khác biệt kiểm chứng được:

1. Bộ corpus công khai, chạy lại được, có bảng so sánh với bộ gõ khác.
2. GNOME Wayland là nền tảng hạng nhất.
3. Cam kết riêng tư có test đi kèm.

## Tài liệu phải sửa khi ADR được chấp nhận

- README: bỏ "zero-copy"; ghi rõ giao diện và các adapter OS chưa có; thay "< 0.1ms" bằng số đo kèm cách đo.
- `ARCHITECTURE.md`: bỏ "Tauri Commands" khỏi đường nối agent và giao diện.
- `DEEP_RESEARCH_AND_SPEC.md`: bỏ virtual keyboard/`uinput`, sửa bảng phím tắt, thay tầng 3 bằng danh sách mơ hồ.
