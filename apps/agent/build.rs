//! Windows: gắn icon logo XONE và thông tin phiên bản vào `xone-agent.exe`.
//! Dùng chung `icon.ico` với cửa sổ Cài đặt (thu nhỏ từ logo `icon.png`, không vẽ lại).

fn main() {
    println!("cargo:rerun-if-changed=../settings/src-tauri/icons/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../settings/src-tauri/icons/icon.ico")
        .set("ProductName", "XONE Type")
        .set("FileDescription", "XONE Type - Bộ gõ tiếng Việt")
        .set("CompanyName", "XONE Media")
        .set(
            "LegalCopyright",
            "Copyright (c) 2026 XONE Media (https://xone.vn)",
        )
        .set("OriginalFilename", "xone-agent.exe");
    if let Err(e) = res.compile() {
        // Thiếu công cụ tài nguyên (rc.exe) thì vẫn build được, chỉ không có icon.
        println!("cargo:warning=Không gắn được icon/thông tin phiên bản: {e}");
    }
}
