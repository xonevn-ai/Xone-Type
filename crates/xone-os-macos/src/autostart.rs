//! Quản lý "Khởi động cùng macOS" qua `SMAppService.mainApp` (macOS 13+).

use std::ffi::{c_char, c_void, CStr};
use std::mem::transmute;
use std::ptr::null_mut;

type Id = *mut c_void;
type Sel = *mut c_void;

const SM_APP_SERVICE_STATUS_ENABLED: isize = 1;
const SM_APP_SERVICE_STATUS_REQUIRES_APPROVAL: isize = 2;

#[link(name = "ServiceManagement", kind = "framework")]
extern "C" {}

#[link(name = "AppKit", kind = "framework")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_msgSend();
}

unsafe fn cls(name: &CStr) -> Id {
    objc_getClass(name.as_ptr())
}

unsafe fn sel(name: &CStr) -> Sel {
    sel_registerName(name.as_ptr())
}

unsafe fn send_0(obj: Id, s: Sel) -> Id {
    let f: unsafe extern "C" fn(Id, Sel) -> Id = transmute(objc_msgSend as *const ());
    f(obj, s)
}

unsafe fn send_0_isize(obj: Id, s: Sel) -> isize {
    let f: unsafe extern "C" fn(Id, Sel) -> isize = transmute(objc_msgSend as *const ());
    f(obj, s)
}

unsafe fn send_0_cstr(obj: Id, s: Sel) -> *const c_char {
    let f: unsafe extern "C" fn(Id, Sel) -> *const c_char = transmute(objc_msgSend as *const ());
    f(obj, s)
}

unsafe fn send_1_err(obj: Id, s: Sel, err_out: *mut Id) -> bool {
    let f: unsafe extern "C" fn(Id, Sel, *mut Id) -> bool = transmute(objc_msgSend as *const ());
    f(obj, s, err_out)
}

unsafe fn with_autorelease_pool<T>(f: impl FnOnce() -> T) -> T {
    let pool_cls = cls(c"NSAutoreleasePool");
    let pool = if pool_cls.is_null() {
        null_mut()
    } else {
        let alloc = send_0(pool_cls, sel(c"alloc"));
        send_0(alloc, sel(c"init"))
    };
    let out = f();
    if !pool.is_null() {
        let _ = send_0(pool, sel(c"drain"));
    }
    out
}

/// Kết luận sau khi đăng ký hoặc huỷ, dựa trên trạng thái thật của `SMAppService`.
fn autostart_outcome(
    requested: bool,
    status: isize,
    os_error: Option<String>,
) -> Result<bool, String> {
    let actual = status == SM_APP_SERVICE_STATUS_ENABLED;
    if actual == requested {
        return Ok(actual);
    }
    if status == SM_APP_SERVICE_STATUS_REQUIRES_APPROVAL {
        return Err(
            "macOS đang chặn XONE Type tự khởi động. Hãy bật XONE Type trong mục Đăng nhập của Cài đặt hệ thống; công tắc sẽ tự cập nhật."
                .into(),
        );
    }
    Err(match os_error {
        Some(msg) => format!("macOS không cho đổi khởi động cùng máy: {msg}"),
        None => "macOS không cho đổi khởi động cùng máy.".into(),
    })
}

unsafe fn main_app_service() -> Option<(Id, Id)> {
    let sm_cls = cls(c"SMAppService");
    if sm_cls.is_null() {
        return None;
    }
    let main_app = send_0(sm_cls, sel(c"mainAppService"));
    (!main_app.is_null()).then_some((sm_cls, main_app))
}

/// `true` nếu mã trạng thái `SMAppService` đang chờ người dùng duyệt trong Cài đặt hệ thống.
fn is_pending_approval_status(status: isize) -> bool {
    status == SM_APP_SERVICE_STATUS_REQUIRES_APPROVAL
}

/// Trạng thái thật của `SMAppService.mainApp`. Trả `None` khi không chạy trong gói `.app`.
pub fn autostart_state() -> Option<bool> {
    let exe = std::env::current_exe().ok()?;
    if !exe.to_string_lossy().contains(".app/Contents/MacOS/") {
        return None;
    }
    unsafe {
        with_autorelease_pool(|| {
            let (_, main_app) = main_app_service()?;
            Some(send_0_isize(main_app, sel(c"status")) == SM_APP_SERVICE_STATUS_ENABLED)
        })
    }
}

/// `true` nếu macOS đang yêu cầu người dùng duyệt mục Đăng nhập trong Cài đặt hệ thống.
pub fn autostart_pending_approval() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    if !exe.to_string_lossy().contains(".app/Contents/MacOS/") {
        return false;
    }
    unsafe {
        with_autorelease_pool(|| {
            main_app_service()
                .map(|(_, main_app)| {
                    is_pending_approval_status(send_0_isize(main_app, sel(c"status")))
                })
                .unwrap_or(false)
        })
    }
}

/// Bật hoặc tắt khởi động cùng macOS. Khi macOS đòi người dùng duyệt thì mở trang Đăng nhập.
pub fn set_autostart(enabled: bool) -> Result<bool, String> {
    unsafe {
        with_autorelease_pool(|| {
            let Some((sm_cls, main_app)) = main_app_service() else {
                return Err("Phiên bản macOS này không hỗ trợ khởi động cùng máy".into());
            };
            let mut err: Id = null_mut();
            let action = if enabled {
                sel(c"registerAndReturnError:")
            } else {
                sel(c"unregisterAndReturnError:")
            };
            let _ = send_1_err(main_app, action, &mut err);
            let status = send_0_isize(main_app, sel(c"status"));
            if enabled && status == SM_APP_SERVICE_STATUS_REQUIRES_APPROVAL {
                let _ = send_0(sm_cls, sel(c"openSystemSettingsLoginItems"));
            }
            autostart_outcome(enabled, status, error_description(err))
        })
    }
}

unsafe fn error_description(err: Id) -> Option<String> {
    if err.is_null() {
        return None;
    }
    let desc = send_0(err, sel(c"localizedDescription"));
    if desc.is_null() {
        return None;
    }
    let cptr = send_0_cstr(desc, sel(c"UTF8String"));
    (!cptr.is_null()).then(|| CStr::from_ptr(cptr).to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcome_follows_real_status() {
        assert_eq!(autostart_outcome(true, 1, None), Ok(true));
        // Huỷ khi chưa từng đăng ký vẫn là trạng thái mong muốn.
        assert_eq!(autostart_outcome(false, 3, Some("lỗi".into())), Ok(false));
        assert_eq!(autostart_outcome(false, 2, None), Ok(false));
        let pending = autostart_outcome(true, 2, Some("Operation not permitted".into()));
        assert!(pending.unwrap_err().contains("mục Đăng nhập"));
        let denied = autostart_outcome(true, 0, Some("bị từ chối".into()));
        assert!(denied.unwrap_err().contains("bị từ chối"));
        assert!(is_pending_approval_status(
            SM_APP_SERVICE_STATUS_REQUIRES_APPROVAL
        ));
        assert!(!is_pending_approval_status(SM_APP_SERVICE_STATUS_ENABLED));
    }

    #[test]
    fn state_is_unknown_outside_app_bundle() {
        assert_eq!(autostart_state(), None);
    }
}
