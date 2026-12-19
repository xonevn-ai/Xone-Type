//! Kiểm tra quyền Accessibility và mở trang System Settings tương ứng.

use std::process::Command;

use crate::ffi::ax_is_process_trusted;

/// Kiểm tra xem tiến trình hiện tại đã được cấp quyền Accessibility chưa.
/// Không sửa cơ sở dữ liệu TCC và không chạy `tccutil`.
pub fn is_accessibility_trusted() -> bool {
    unsafe { ax_is_process_trusted() }
}

/// Mở trang Privacy & Security -> Accessibility trong System Settings của macOS.
pub fn open_accessibility_settings() {
    let _ = Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .spawn();
}
