//! Tầng nhận và chèn phím Windows cho XONE Type (cổng W1, bản thử).
//!
//! - `keys`, `plan`: logic thuần, biên dịch và có test trên mọi hệ điều hành.
//! - `hook`, `sys`: chỉ có trên Windows: `WH_KEYBOARD_LL` trên luồng riêng có vòng lặp
//!   thông điệp, chèn bằng MỘT lần `SendInput`, tự phát hiện hook bị gỡ và gắn lại.
//!
//! Không ghi log phím gõ ở bất kỳ đâu trong crate này.

pub mod gate;
pub mod keys;
pub mod plan;
pub mod stats;

#[cfg(windows)]
pub mod compat;
#[cfg(windows)]
pub mod hook;
#[cfg(windows)]
pub mod password;
#[cfg(windows)]
pub mod sys;

/// Dấu trong `dwExtraInfo` của mọi sự kiện do XONE Type chèn ("XONETYPE").
pub const XONE_INJECT_TAG: usize = 0x584F_4E45_5459_5045_u64 as usize;
/// Dấu riêng cho phím dò sức sống của hook; hook nuốt phím này, ứng dụng không thấy.
pub const XONE_PROBE_TAG: usize = 0x584F_4E45_5052_4F42_u64 as usize;
