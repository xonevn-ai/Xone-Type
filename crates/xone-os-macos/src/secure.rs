//! Theo dõi trạng thái Secure Input của macOS.

use crate::ffi::is_secure_event_input_enabled as ffi_is_secure_event_input_enabled;

/// Trả về `true` nếu macOS đang bật Secure Event Input (ví dụ ô mật khẩu hoặc Terminal bật Secure Keyboard Entry).
pub fn is_secure_input_enabled() -> bool {
    unsafe { ffi_is_secure_event_input_enabled() }
}
