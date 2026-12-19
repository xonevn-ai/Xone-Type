//! Lớp nối cho `apps/agent`: cùng giao diện với `MacOsTap` để agent dùng chung một luồng xử lý
//! trên macOS và Windows.

use std::collections::HashMap;

use xone_ime_core::{EngineConfig, Winner};
use xone_session::{SessionAction, SessionEvent, SessionOptions};

use crate::hook::{HookNotice, WindowsHook};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapNotice {
    ToggledEnabled(bool),
    DisabledByTimeout,
    OpenEmojiPicker,
}

pub struct WindowsTap {
    hook: WindowsHook,
}

impl WindowsTap {
    pub fn start(
        cfg: EngineConfig,
        on_notice: Box<dyn Fn(TapNotice) + Send + Sync>,
    ) -> Result<Self, &'static str> {
        let hook = WindowsHook::start(
            cfg,
            Box::new(move |n| match n {
                HookNotice::ToggledEnabled(on) => on_notice(TapNotice::ToggledEnabled(on)),
                HookNotice::OpenEmojiPicker => on_notice(TapNotice::OpenEmojiPicker),
                // Hook tự gắn lại; trạng thái bộ gõ ngoài agent tự đọc mỗi giây
                // (`is_keyboard_layout_active`) để đổi icon.
                HookNotice::Reinstalled { .. }
                | HookNotice::ExternalImeChanged(_)
                | HookNotice::PasswordField(_) => {}
            }),
        )?;
        Ok(Self { hook })
    }

    /// Windows không có quyền Accessibility; giữ để cùng giao diện với macOS.
    pub fn set_trusted(&self, _trusted: bool) {}

    pub fn set_config(&self, cfg: EngineConfig) {
        self.hook.set_config(cfg);
    }

    pub fn add_macro(&self, trigger: &str, expansion: &str) {
        self.hook.with_session(|s| s.add_macro(trigger, expansion));
    }

    pub fn replace_macros(&self, items: Vec<(String, String)>) {
        self.hook.with_session(|s| s.replace_macros(items));
    }

    pub fn set_session_options(&self, options: SessionOptions) {
        self.hook.with_session(|s| s.set_options(options));
    }

    pub fn replace_word_overrides(&self, items: Vec<(String, Winner)>) {
        self.hook.with_session(|s| s.replace_word_overrides(items));
    }

    pub fn replace_app_states(&self, items: HashMap<String, bool>, base_enabled: bool) {
        self.hook
            .with_session(|s| s.replace_app_states(items, base_enabled));
    }

    pub fn set_raw_entry(&self, active: bool) {
        self.hook.with_session(|s| s.set_raw_entry(active));
    }

    /// Hook đã tự theo dõi đổi cửa sổ (`EVENT_SYSTEM_FOREGROUND`). Chỉ báo cho phiên khi khác
    /// ứng dụng hiện tại, để không xoá bộ đệm giữa chừng.
    pub fn set_current_app(&self, app_id: String) -> Option<bool> {
        self.hook.with_session(|s| {
            if s.current_app() == app_id {
                return None;
            }
            match s.handle(SessionEvent::FocusChanged { app_id }) {
                SessionAction::ToggledEnabled(on) => Some(on),
                _ => None,
            }
        })
    }

    pub fn set_secure_input(&self, active: bool) {
        self.hook
            .with_session(|s| s.handle(SessionEvent::SecureInputChanged(active)));
    }

    pub fn set_external_ime(&self, active: bool) {
        self.hook
            .with_session(|s| s.handle(SessionEvent::ExternalImeChanged(active)));
    }

    pub fn set_inject_vk(&self, _vk: u16) {}

    /// Hook Windows tự gắn lại khi bị gỡ, không tự tắt như tap macOS.
    pub fn is_disabled_by_timeout(&self) -> bool {
        false
    }
}

/// `false` khi cửa sổ đang dùng chọn ngôn ngữ nhập có bộ gõ riêng (Vietnamese Telex của
/// Windows, CJK): agent hiện trạng thái tạm dừng.
pub fn is_keyboard_layout_active() -> bool {
    !crate::sys::foreground_layout().is_external_ime()
}

/// Mở trang Bàn phím trong Cài đặt Windows (đổi ngôn ngữ nhập về ENG khi đang dùng bộ gõ khác).
pub fn open_keyboard_settings() {
    let _ = std::process::Command::new("explorer.exe")
        .arg("ms-settings:keyboard")
        .spawn();
}

/// Thanh tác vụ đang dùng giao diện sáng (`SystemUsesLightTheme` = 1). Không đọc được thì coi là
/// tối, giá trị mặc định của Windows 11.
pub fn taskbar_uses_light_theme() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let key: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let value: Vec<u16> = "SystemUsesLightTheme"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut data: u32 = 0;
    let mut len = std::mem::size_of::<u32>() as u32;
    // SAFETY: chuỗi kết thúc bằng 0; bộ đệm là biến cục bộ đúng kích thước.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut core::ffi::c_void,
            &mut len,
        )
    };
    rc == 0 && data == 1
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "XONE Type";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Lệnh khởi động ghi trong khoá Run: đường dẫn tệp chạy hiện tại, có ngoặc kép.
fn autostart_command() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(format!("\"{}\"", exe.display()))
}

/// Đọc giá trị trong `HKCU\...\Run`. `Some(true)` khi có mục XONE Type trỏ đúng tệp đang chạy.
pub fn autostart_state() -> Option<bool> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let key = wide(RUN_KEY);
    let value = wide(RUN_VALUE);
    let mut buf = [0u16; 1024];
    let mut len = std::mem::size_of_val(&buf) as u32;
    // SAFETY: chuỗi kết thúc bằng 0; bộ đệm cục bộ đúng kích thước ghi trong `len`.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            &mut len,
        )
    };
    if rc != 0 {
        return Some(false);
    }
    let n = (len as usize / 2).saturating_sub(1);
    let stored = String::from_utf16_lossy(&buf[..n]);
    Some(autostart_command().is_ok_and(|cmd| cmd.eq_ignore_ascii_case(&stored)))
}

/// Windows không có bước duyệt như mục Đăng nhập của macOS.
pub fn autostart_pending_approval() -> bool {
    false
}

/// Bật/tắt khởi động cùng Windows cho người dùng hiện tại (không cần quyền admin).
pub fn set_autostart(enabled: bool) -> Result<bool, String> {
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
    };
    let key = wide(RUN_KEY);
    let value = wide(RUN_VALUE);
    if enabled {
        let data = wide(&autostart_command()?);
        // SAFETY: chuỗi kết thúc bằng 0; độ dài tính theo byte gồm cả ký tự 0.
        let rc = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                data.as_ptr() as *const core::ffi::c_void,
                (data.len() * 2) as u32,
            )
        };
        if rc != 0 {
            return Err(format!("Không ghi được khoá Run (mã {rc})"));
        }
    } else {
        // SAFETY: chuỗi kết thúc bằng 0.
        let rc = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) };
        // 2 = ERROR_FILE_NOT_FOUND: vốn đã tắt.
        if rc != 0 && rc != 2 {
            return Err(format!("Không xoá được mục khởi động (mã {rc})"));
        }
    }
    Ok(enabled)
}

/// Ứng dụng đang dùng: (tên tệp chạy chữ thường, pid).
pub fn frontmost_app() -> Option<(String, i32)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let w = crate::sys::foreground_window();
    if w.is_null() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: `pid` là biến cục bộ; tay cầm chỉ chuyển cho Win32.
    unsafe { GetWindowThreadProcessId(w.raw(), &mut pid) };
    let name = crate::sys::process_name_of(w);
    if name.is_empty() {
        None
    } else {
        Some((name, pid as i32))
    }
}

/// Chỉ cho chạy MỘT agent mỗi phiên đăng nhập: hai agent sẽ xử lý mỗi phím hai lần.
/// Trả về tay cầm mutex cần giữ suốt đời tiến trình, hoặc `None` nếu đã có agent khác.
pub fn acquire_single_instance() -> Option<SingleInstance> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = "Local\\XoneTypeAgent"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: tên là chuỗi UTF-16 kết thúc bằng 0.
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if h.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            windows_sys::Win32::Foundation::CloseHandle(h);
            return None;
        }
        Some(SingleInstance(h))
    }
}

pub struct SingleInstance(windows_sys::Win32::Foundation::HANDLE);

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: tay cầm do `CreateMutexW` trả về.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}
