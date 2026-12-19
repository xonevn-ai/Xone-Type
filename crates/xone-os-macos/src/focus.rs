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
    unsafe {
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
        let ns_str = msg_send_0(app, sel_register_name(c"bundleIdentifier".as_ptr()));
        if ns_str.is_null() {
            return None;
        }
        let cstr_ptr =
            msg_send_0(ns_str, sel_register_name(c"UTF8String".as_ptr())) as *const c_char;
        if cstr_ptr.is_null() {
            return None;
        }
        CStr::from_ptr(cstr_ptr).to_str().ok().map(str::to_string)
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
