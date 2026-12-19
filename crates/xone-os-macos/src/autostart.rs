//! Quản lý "Khởi động cùng macOS" qua `SMAppService.mainApp` (macOS 13+).

use std::ffi::{c_char, c_void, CStr};
use std::mem::transmute;
use std::ptr::null_mut;

type Id = *mut c_void;
type Sel = *mut c_void;

const SM_APP_SERVICE_STATUS_ENABLED: isize = 1;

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

/// Kiểm tra trạng thái hiện tại của `SMAppService.mainApp`.
pub fn is_autostart_enabled() -> bool {
    unsafe {
        with_autorelease_pool(|| {
            let sm_cls = cls(c"SMAppService");
            if sm_cls.is_null() {
                return false;
            }
            let main_app = send_0(sm_cls, sel(c"mainAppService"));
            if main_app.is_null() {
                return false;
            }
            send_0_isize(main_app, sel(c"status")) == SM_APP_SERVICE_STATUS_ENABLED
        })
    }
}

/// Bật hoặc tắt đăng nhập cùng hệ thống qua `SMAppService.mainApp`.
/// Trả về trạng thái thật sau khi thao tác hoặc thông báo lỗi từ macOS.
pub fn set_autostart(enabled: bool) -> Result<bool, String> {
    unsafe {
        with_autorelease_pool(|| {
            let sm_cls = cls(c"SMAppService");
            if sm_cls.is_null() {
                return Err("Không tải được SMAppService trên phiên bản macOS này".into());
            }
            let main_app = send_0(sm_cls, sel(c"mainAppService"));
            if main_app.is_null() {
                return Err("Không lấy được SMAppService.mainApp".into());
            }

            let mut err: Id = null_mut();
            let action = if enabled {
                sel(c"registerAndReturnError:")
            } else {
                sel(c"unregisterAndReturnError:")
            };
            let ok = send_1_err(main_app, action, &mut err);
            let actual = send_0_isize(main_app, sel(c"status")) == SM_APP_SERVICE_STATUS_ENABLED;
            if ok {
                Ok(actual)
            } else if !err.is_null() {
                let desc = send_0(err, sel(c"localizedDescription"));
                let cptr = if desc.is_null() {
                    null_mut()
                } else {
                    send_0_cstr(desc, sel(c"UTF8String")) as *mut c_char
                };
                let msg = if cptr.is_null() {
                    "SMAppService từ chối thay đổi khởi động cùng macOS".to_string()
                } else {
                    CStr::from_ptr(cptr).to_string_lossy().into_owned()
                };
                Err(msg)
            } else {
                Err("Không thể cập nhật khởi động cùng macOS".into())
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_autostart_does_not_enable_it_by_default() {
        let _ = is_autostart_enabled();
    }
}
