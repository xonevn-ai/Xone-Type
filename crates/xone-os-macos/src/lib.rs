//! Tầng nhận và chèn phím macOS (`CGEventTap`).
//! Trên hệ điều hành khác ngoài macOS, crate chỉ cung cấp stub rỗng để CI biên dịch sạch.

#[cfg(target_os = "macos")]
mod ffi;
#[cfg(target_os = "macos")]
pub mod focus;
#[cfg(target_os = "macos")]
pub mod hotkey;
#[cfg(target_os = "macos")]
pub mod inject;
#[cfg(target_os = "macos")]
pub mod permission;
#[cfg(target_os = "macos")]
pub mod secure;
#[cfg(target_os = "macos")]
pub mod tap;

#[cfg(not(target_os = "macos"))]
pub mod stub {
    use xone_ime_core::EngineConfig;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct StatusSnapshot {
        pub enabled: bool,
        pub accessibility_trusted: bool,
        pub secure_input: bool,
    }

    pub struct MacOsTap;

    impl MacOsTap {
        pub fn start(
            _cfg: EngineConfig,
            _on_status: Box<dyn Fn(StatusSnapshot) + Send + Sync>,
        ) -> Result<Self, &'static str> {
            Err("xone-os-macos chỉ chạy trên macOS")
        }

        pub fn set_config(&self, _cfg: EngineConfig) {}

        pub fn set_current_app(&self, _app_id: String) {}
    }
}

#[cfg(not(target_os = "macos"))]
pub use stub::{MacOsTap, StatusSnapshot};
