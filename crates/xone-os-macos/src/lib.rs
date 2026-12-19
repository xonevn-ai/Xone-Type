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

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TapNotice {
        ToggledEnabled(bool),
        DisabledByTimeout,
    }

    pub struct MacOsTap;

    impl MacOsTap {
        pub fn start(
            _cfg: EngineConfig,
            _on_notice: Box<dyn Fn(TapNotice) + Send + Sync>,
        ) -> Result<Self, &'static str> {
            Err("xone-os-macos chỉ chạy trên macOS")
        }

        pub fn set_trusted(&self, _trusted: bool) {}
        pub fn set_config(&self, _cfg: EngineConfig) {}
        pub fn add_macro(&self, _trigger: &str, _expansion: &str) {}
        pub fn set_current_app(&self, _app_id: String) {}
        pub fn set_secure_input(&self, _active: bool) {}
        pub fn is_disabled_by_timeout(&self) -> bool {
            false
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub use stub::{MacOsTap, TapNotice};
