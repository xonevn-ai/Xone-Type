# XONE Type — Bộ Gõ Tiếng Việt Đa Nền Tảng Thế Hệ Mới

[![License: MIT](https://img.shields.io/badge/License-MIT-10b981.svg)](./LICENSE)
[![Rust Core](https://img.shields.io/badge/Core-Rust%200.96%C2%B5s-f97316.svg)](./crates/xone-ime-core)
[![Platforms](https://img.shields.io/badge/OS-Windows%20%7C%20macOS%20%7C%20Ubuntu-0ea5e9.svg)](#l%E1%BB%99-tr%C3%ACnh--ki%E1%BA%BFn-tr%C3%BAc)
[![XONE Official](https://img.shields.io/badge/Ph%C3%A1t%20tri%E1%BB%83n%20b%E1%BB%9Fi-XONE%20Media-10b981.svg)](https://xone.vn)

> **Bộ gõ tiếng Việt mã nguồn mở (MIT)** cho **Desktop Windows, macOS và Ubuntu (Linux)** — phát triển và mở nguồn bởi [**XONE Media (`xone.vn`)**](https://xone.vn).
>
> *Trạng thái hiện tại (Mốc 0): Đã hoàn thành lõi xử lý âm tiết `xone-ime-core` (Rust thuần, kiểm thử đầy đủ). Cửa sổ Cài đặt Tauri và các adapter hệ điều hành (`macOS`, `Windows`, `Ubuntu IBus`) chưa có trong bản dựng hiện tại và đang được triển khai theo [lộ trình ADR-0004](./docs/adr/0004-workspace-lo-trinh-phat-hanh.md).*

---

## Điểm nhấn kỹ thuật của lõi `xone-ime-core`

- **Bảng luật âm tiết tiếng Việt + dựng lại từ phím thô:** Không vá chuỗi đã có dấu; mỗi phím dựng lại âm tiết từ `strokes` và trả về lệnh sửa tối thiểu `Edit { delete, insert, consume }` (Unicode NFC).
- **Hỗ trợ kiểu gõ & đặt dấu:** **Telex**, **VNI**; quy tắc dấu **Kiểu mới** (`hoà`, `thuý`) và **Kiểu cũ** (`hòa`, `thúy`); tốc ký phụ âm đầu/cuối (tùy chọn).
- **Chống gõ nhầm tiếng Anh minh bạch:** Kiểm âm tiết bằng bảng hằng (~29 âm đầu, 160 vần + 4 vần sau `qu`) kết hợp danh sách từ mơ hồ tại [`data/english_wins.txt`](./crates/xone-ime-core/data/english_wins.txt) lúc ngắt từ.
- **Quyền riêng tư (Zero-Keylogger):** Khi tắt (`enabled = false`), không lưu phím nào; bộ đệm xoá sạch bằng `zeroize` khi reset/ngắt từ; kiểu chứa phím không có `Debug`.
- **Hiệu năng đo thực tế:** Trung vị chậm nhất `958 ns (0.96 µs)` / phím (`nghieengj: 792 ns`, `thuowngf: 916 ns`, `software: 792 ns`, `a*32: 958 ns`) trên Apple Silicon (`aarch64-apple-darwin`, bản release, đo bằng `cargo run --release --example latency`).

---

## Lộ trình & Kiến trúc

Xem các quyết định kiến trúc chính thức tại [docs/adr/](./docs/adr/README.md):

- [ADR-0001: Lõi âm tiết v2](./docs/adr/0001-loi-am-tiet-v2.md)
- [ADR-0002: Đường nhập phím từng OS](./docs/adr/0002-duong-nhap-phim-tung-os.md)
- [ADR-0003: Agent Rust, cửa sổ Cài đặt Tauri, IPC điều khiển](./docs/adr/0003-agent-giao-dien-ipc.md)
- [ADR-0004: Workspace, lộ trình, CI/CD, ký số, giấy phép](./docs/adr/0004-workspace-lo-trinh-phat-hanh.md)

---

## Chạy & Kiểm thử cục bộ

Yêu cầu: **Rust (stable)**.

```bash
# Chạy toàn bộ unit, integration, corpus và property tests
cargo test --workspace

# Đo độ trễ lõi ở bản release
cargo run --release --example latency

# Kiểm tra định dạng, clippy và giấy phép phụ thuộc
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
```

---

## Ghi công, Giấy phép & Hệ sinh thái XONE Media

- **Giấy phép:** [MIT License](./LICENSE) — xem thêm thông báo bản quyền bên thứ ba (SCOWL, Tatoeba) tại [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md) và [NOTICE](./NOTICE).
- **Trang chủ chính thức:** [xone.vn](https://xone.vn)
- **Các dự án & nền tảng khác của XONE:**
  - [XONE World 3D (Open Source)](https://github.com/xonevn-ai/Xone-Explore) · [Giải pháp Âm nhạc B2B](https://xone.vn/giai-phap)
  - [Audio Studio & Công cụ AI](https://xone.vn/audio-studio) · [Sàn Nhạc XONE](https://xone.vn/san-nhac)
- **Cộng tác & Đóng góp:** Xem [CONTRIBUTING.md](./CONTRIBUTING.md) hoặc liên hệ [xone.vn/lien-he](https://xone.vn/lien-he).
