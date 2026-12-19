# XONE Type — Bộ Gõ Tiếng Việt Đa Nền Tảng Thế Hệ Mới

[![License: MIT](https://img.shields.io/badge/License-MIT-10b981.svg)](./LICENSE)
[![Rust Core](https://img.shields.io/badge/Core-Rust%20%3C0.1ms-f97316.svg)](./crates/xone-ime-core)
[![Platforms](https://img.shields.io/badge/OS-Windows%20%7C%20macOS%20%7C%20Ubuntu-0ea5e9.svg)](#ki%E1%BA%BFn-tr%C3%BAc-đa-n%E1%BB%81n-t%E1%BA%A3ng)
[![XONE Official](https://img.shields.io/badge/Ph%C3%A1t%20tri%E1%BB%83n%20b%E1%BB%9Fi-XONE%20Media-10b981.svg)](https://xone.vn)

> **Bộ gõ tiếng Việt mã nguồn mở (MIT)** chuẩn xác, siêu nhẹ, giao diện kính mờ hiện đại cho **Desktop Windows, macOS và Ubuntu (Linux)** — phát triển và mở nguồn bởi [**XONE Media (`xone.vn`)**](https://xone.vn).
>
> *English summary: Next-generation cross-platform Vietnamese Input Method Editor (IME) powered by a pure-Rust zero-copy syllable engine (`< 0.1ms` latency) and a sleek Tauri v2 + React 19 UI. 100% open-source, zero-telemetry, zero-keylogger.*

---

## Tại sao chọn XONE Type?

| Tiêu chí | Bộ gõ truyền thống | **XONE Type (by XONE Media)** |
| :--- | :--- | :--- |
| **Độ trễ xử lý phím** | Phụ thuộc vòng lặp UI cũ | **< 0.1ms** với lõi **Rust** (`xone-ime-core`) an toàn bộ nhớ |
| **Đa nền tảng thật sự** | Mỗi hệ điều hành một app rời rạc | **1 lõi Rust thống nhất** cho Windows, macOS & Ubuntu Linux |
| **Giao diện & Trải nghiệm** | Hộp thoại cổ điển từ thập niên 2000 | **Tauri v2 + React 19**: Kính mờ (Acrylic/Vibrancy), Dark/Light, gọn nhẹ ~10MB |
| **Chống gõ nhầm tiếng Anh** | Dễ biến `software` thành `sòtware` | Tự động nhận diện cấu trúc âm tiết Việt & hoàn nguyên thông minh |
| **Quyền riêng tư (Zero-PII)** | Mã nguồn đóng, khó kiểm chứng | **100% Open Source (MIT)** — bộ đệm chỉ nằm trong RAM từng từ, 0% gửi mạng |

---

## Tính năng cốt lõi

- **Đầy đủ kiểu gõ chuẩn:** Hỗ trợ **Telex**, **VNI** (và định hướng mở rộng **VIQR**).
- **Quy tắc đặt dấu linh hoạt:** Chuyển đổi tức thì giữa **Kiểu mới** (`hoà`, `thuý`, `khoẻ`) và **Kiểu cũ** (`hòa`, `thúy`, `khỏe`).
- **Xử lý cụm nguyên âm thông minh:** Tự động tối ưu cụm `ươ` (`duowngf` → `dường`, `nuowcs` → `nước`), âm đầu `qu` / `gi` (`quý`, `giữ`), và **hoàn nguyên khi gõ lặp** (`aa` → `â`, `aaa` → `aa`).
- **Kiến trúc sẵn sàng cho WebAssembly (WASM):** Cùng một lõi `xone-ime-core` có thể biên dịch chạy trực tiếp trên trình duyệt (Live Playground) lẫn Native Desktop.

---

## Kiến trúc đa nền tảng

Xem chi tiết sơ đồ 3 lớp và thiết kế tầng Adapter hệ điều hành tại [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md):

- **Core Engine (`crates/xone-ime-core`):** Pure Rust — State machine xử lý âm tiết tiếng Việt, không phụ thuộc hệ điều hành.
- **OS Hook & Adapters:**
  - **Windows:** Win32 `WH_KEYBOARD_LL` / Text Services Framework (TSF)
  - **macOS:** `CGEventTap` + Accessibility / InputMethodKit
  - **Ubuntu / Linux:** `IBus` / `Fcitx5` Engine Bridge (hỗ trợ cả X11 và Wayland)
- **Desktop Shell (`src/`):** Tauri v2 + React 19 + TypeScript + Tailwind CSS v4.

---

## Chạy & Kiểm thử cục bộ

Yêu cầu: **Rust (stable)** và **Node.js >= 20**.

### 1. Kiểm thử lõi bộ gõ Rust (`xone-ime-core`)

```bash
cargo test --workspace
```

### 2. Khởi chạy giao diện phát triển (Frontend)

```bash
npm install
npm run dev
```

---

## Ghi công & Hệ sinh thái XONE Media

Dự án được phát triển, kiểm thử và mở nguồn bởi **XONE Media** như một minh chứng năng lực kỹ thuật hệ thống (Rust + Cross-Platform Desktop + UI/UX).

- **Giấy phép:** [MIT License](./LICENSE) — tự do sử dụng, tùy biến và phân phối kèm thông báo bản quyền tại [NOTICE](./NOTICE).
- **Trang chủ chính thức:** [xone.vn](https://xone.vn)
- **Các dự án & nền tảng khác của XONE:**
  - [XONE World 3D (Open Source)](https://github.com/xonevn-ai/Xone-Explore) · [Giải pháp Âm nhạc B2B](https://xone.vn/giai-phap)
  - [Audio Studio & Công cụ AI](https://xone.vn/audio-studio) · [Sàn Nhạc XONE](https://xone.vn/san-nhac)
- **Cộng tác & Đóng góp:** Xem hướng dẫn tại [CONTRIBUTING.md](./CONTRIBUTING.md) hoặc liên hệ [xone.vn/lien-he](https://xone.vn/lien-he).
