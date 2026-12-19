//! Theo dõi bundle ID ứng dụng đang hoạt động trên macOS qua `NSWorkspaceDidActivateApplicationNotification`.

use std::ffi::{c_char, c_void, CStr};
use std::sync::{Mutex, OnceLock};

extern "C" {
    #[link_name = "objc_getClass"]
    fn objc_get_class(name: *const c_char) -> *mut c_void;
    #[link_name = "objc_allocateClassPair"]
    fn objc_allocate_class_pair(
        superclass: *mut c_void,
        name: *const c_char,
        extra_bytes: usize,
    ) -> *mut c_void;
    #[link_name = "objc_registerClassPair"]
    fn objc_register_class_pair(cls: *mut c_void);
    #[link_name = "class_addMethod"]
    fn class_add_method(
        cls: *mut c_void,
        name: *mut c_void,
        imp: *const c_void,
        types: *const c_char,
    ) -> bool;
    #[link_name = "sel_registerName"]
    fn sel_register_name(name: *const c_char) -> *mut c_void;
    #[link_name = "objc_msgSend"]
    fn objc_msg_send_raw();
}

type FocusCallback = Box<dyn Fn() + Send + Sync>;
static FOCUS_CALLBACK: OnceLock<Mutex<Option<FocusCallback>>> = OnceLock::new();

unsafe fn msg_send_0(obj: *mut c_void, sel: *mut c_void) -> *mut c_void {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
        std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(obj, sel)
}

unsafe fn with_autorelease_pool<T>(f: impl FnOnce() -> T) -> T {
    let pool_cls = objc_get_class(c"NSAutoreleasePool".as_ptr());
    let pool = if pool_cls.is_null() {
        std::ptr::null_mut()
    } else {
        let alloc = msg_send_0(pool_cls, sel_register_name(c"alloc".as_ptr()));
        msg_send_0(alloc, sel_register_name(c"init".as_ptr()))
    };
    let out = f();
    if !pool.is_null() {
        let _ = msg_send_0(pool, sel_register_name(c"drain".as_ptr()));
    }
    out
}

unsafe fn msg_send_i32_to_ptr(cls: *mut c_void, sel: *mut c_void, val: i32) -> *mut c_void {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void, i32) -> *mut c_void =
        std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(cls, sel, val)
}

unsafe fn msg_send_usize_to_bool(obj: *mut c_void, sel: *mut c_void, val: usize) -> bool {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> bool =
        std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(obj, sel, val)
}

unsafe fn msg_send_0_i32(obj: *mut c_void, sel: *mut c_void) -> i32 {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 =
        std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(obj, sel)
}

unsafe fn msg_send_0_usize(obj: *mut c_void, sel: *mut c_void) -> usize {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> usize =
        std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(obj, sel)
}

unsafe fn msg_send_0_bool(obj: *mut c_void, sel: *mut c_void) -> bool {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> bool =
        std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(obj, sel)
}

unsafe fn msg_send_utf8(cls: *mut c_void, sel: *mut c_void, utf8: *const c_char) -> *mut c_void {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> *mut c_void =
        std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(cls, sel, utf8)
}

unsafe fn msg_send_add_observer(
    obj: *mut c_void,
    sel: *mut c_void,
    observer: *mut c_void,
    a_selector: *mut c_void,
    a_name: *mut c_void,
    an_object: *mut c_void,
) {
    let f: unsafe extern "C" fn(
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *mut c_void,
    ) = std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(obj, sel, observer, a_selector, a_name, an_object);
}

extern "C" fn on_app_activated(_self: *mut c_void, _cmd: *mut c_void, _notif: *mut c_void) {
    if let Some(lock) = FOCUS_CALLBACK.get() {
        if let Ok(guard) = lock.lock() {
            if let Some(cb) = guard.as_ref() {
                cb();
            }
        }
    }
}

/// Lấy bundle ID của ứng dụng frontmost qua `NSWorkspace.sharedWorkspace.frontmostApplication.bundleIdentifier`.
/// Chỉ gọi từ luồng chính, không gọi trong callback `CGEventTap`.
pub fn frontmost_bundle_id() -> Option<String> {
    frontmost_app().map(|(id, _)| id)
}

/// Lấy `(bundle_id, pid)` của ứng dụng đang hoạt động phía trước.
/// Chỉ gọi ngoài callback `CGEventTap`.
pub fn frontmost_app() -> Option<(String, i32)> {
    unsafe {
        with_autorelease_pool(|| {
            let cls = objc_get_class(c"NSWorkspace".as_ptr());
            if cls.is_null() {
                return None;
            }
            let workspace = msg_send_0(cls, sel_register_name(c"sharedWorkspace".as_ptr()));
            if workspace.is_null() {
                return None;
            }
            let app = msg_send_0(
                workspace,
                sel_register_name(c"frontmostApplication".as_ptr()),
            );
            if app.is_null() {
                return None;
            }
            let pid = msg_send_0_i32(app, sel_register_name(c"processIdentifier".as_ptr()));
            let ns_str = msg_send_0(app, sel_register_name(c"bundleIdentifier".as_ptr()));
            if ns_str.is_null() || pid <= 0 {
                return None;
            }
            let cstr_ptr =
                msg_send_0(ns_str, sel_register_name(c"UTF8String".as_ptr())) as *const c_char;
            if cstr_ptr.is_null() {
                return None;
            }
            let id = CStr::from_ptr(cstr_ptr).to_str().ok()?.to_string();
            Some((id, pid))
        })
    }
}

/// Tìm PID đang chạy của một bundle ID (ưu tiên instance đầu tiên chưa thoát).
pub fn bundle_app_pid(bundle_id: &str) -> Option<i32> {
    let c_bundle = std::ffi::CString::new(bundle_id).ok()?;
    unsafe {
        with_autorelease_pool(|| {
            let ra_cls = objc_get_class(c"NSRunningApplication".as_ptr());
            let ns_str_cls = objc_get_class(c"NSString".as_ptr());
            if ra_cls.is_null() || ns_str_cls.is_null() {
                return None;
            }
            let ns_bundle = msg_send_utf8(
                ns_str_cls,
                sel_register_name(c"stringWithUTF8String:".as_ptr()),
                c_bundle.as_ptr(),
            );
            if ns_bundle.is_null() {
                return None;
            }
            let list = msg_send_add_1(
                ra_cls,
                sel_register_name(c"runningApplicationsWithBundleIdentifier:".as_ptr()),
                ns_bundle,
            );
            if list.is_null() {
                return None;
            }
            let count = msg_send_0_usize(list, sel_register_name(c"count".as_ptr()));
            if count == 0 {
                return None;
            }
            let first =
                msg_send_usize_to_ptr(list, sel_register_name(c"objectAtIndex:".as_ptr()), 0);
            if first.is_null()
                || msg_send_0_bool(first, sel_register_name(c"isTerminated".as_ptr()))
            {
                return None;
            }
            let pid = msg_send_0_i32(first, sel_register_name(c"processIdentifier".as_ptr()));
            (pid > 0).then_some(pid)
        })
    }
}

unsafe fn msg_send_add_1(obj: *mut c_void, sel: *mut c_void, a1: *mut c_void) -> *mut c_void {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void =
        std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(obj, sel, a1)
}

unsafe fn msg_send_usize_to_ptr(obj: *mut c_void, sel: *mut c_void, idx: usize) -> *mut c_void {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void =
        std::mem::transmute(objc_msg_send_raw as *const c_void);
    f(obj, sel, idx)
}

/// Kiểm tra tiến trình theo PID còn sống (chưa kết thúc).
pub fn is_process_alive(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    unsafe {
        let ra_cls = objc_get_class(c"NSRunningApplication".as_ptr());
        if ra_cls.is_null() {
            return false;
        }
        let app = msg_send_i32_to_ptr(
            ra_cls,
            sel_register_name(c"runningApplicationWithProcessIdentifier:".as_ptr()),
            pid,
        );
        if app.is_null() {
            return false;
        }
        !msg_send_0_bool(app, sel_register_name(c"isTerminated".as_ptr()))
    }
}

/// Kích hoạt (trả tiêu điểm) cho ứng dụng theo PID.
pub fn activate_app_pid(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    unsafe {
        let ra_cls = objc_get_class(c"NSRunningApplication".as_ptr());
        if ra_cls.is_null() {
            return false;
        }
        let app = msg_send_i32_to_ptr(
            ra_cls,
            sel_register_name(c"runningApplicationWithProcessIdentifier:".as_ptr()),
            pid,
        );
        if app.is_null() || msg_send_0_bool(app, sel_register_name(c"isTerminated".as_ptr())) {
            return false;
        }
        // NSApplicationActivateIgnoringOtherApps = 1 << 1
        msg_send_usize_to_bool(
            app,
            sel_register_name(c"activateWithOptions:".as_ptr()),
            1 << 1,
        )
    }
}

/// Đăng ký observer cho `NSWorkspaceDidActivateApplicationNotification` trên main thread.
pub fn register_app_activation_observer(callback: Box<dyn Fn() + Send + Sync>) {
    let lock = FOCUS_CALLBACK.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        let already_registered = guard.is_some();
        *guard = Some(callback);
        if already_registered {
            return;
        }
    }

    unsafe {
        let ns_object = objc_get_class(c"NSObject".as_ptr());
        if ns_object.is_null() {
            return;
        }
        let observer_cls =
            objc_allocate_class_pair(ns_object, c"XoneAppActivationObserver".as_ptr(), 0);
        if observer_cls.is_null() {
            return;
        }
        let sel_handler = sel_register_name(c"onAppActivated:".as_ptr());
        class_add_method(
            observer_cls,
            sel_handler,
            on_app_activated as *const c_void,
            c"v@:@".as_ptr(),
        );
        objc_register_class_pair(observer_cls);

        let observer = msg_send_0(observer_cls, sel_register_name(c"new".as_ptr()));
        let ws_cls = objc_get_class(c"NSWorkspace".as_ptr());
        if ws_cls.is_null() || observer.is_null() {
            return;
        }
        let workspace = msg_send_0(ws_cls, sel_register_name(c"sharedWorkspace".as_ptr()));
        let center = msg_send_0(workspace, sel_register_name(c"notificationCenter".as_ptr()));
        let ns_string_cls = objc_get_class(c"NSString".as_ptr());
        let notif_name = msg_send_utf8(
            ns_string_cls,
            sel_register_name(c"stringWithUTF8String:".as_ptr()),
            c"NSWorkspaceDidActivateApplicationNotification".as_ptr(),
        );
        if !center.is_null() && !notif_name.is_null() {
            msg_send_add_observer(
                center,
                sel_register_name(c"addObserver:selector:name:object:".as_ptr()),
                observer,
                sel_handler,
                notif_name,
                std::ptr::null_mut(),
            );
        }
    }
}
