//! Theo dõi bundle ID của ứng dụng đang hoạt động trên macOS (không chạy trong callback).

use std::ffi::{c_char, c_void, CStr};

extern "C" {
    #[link_name = "objc_getClass"]
    fn objc_get_class(name: *const c_char) -> *mut c_void;
    #[link_name = "sel_registerName"]
    fn sel_register_name(name: *const c_char) -> *mut c_void;
    #[link_name = "objc_msgSend"]
    fn objc_msg_send(obj: *mut c_void, sel: *mut c_void) -> *mut c_void;
}

/// Lấy bundle ID của ứng dụng frontmost qua `NSWorkspace.sharedWorkspace.frontmostApplication.bundleIdentifier`.
/// Chỉ gọi từ luồng polling/main thread ngoài callback `CGEventTap`.
pub fn frontmost_bundle_id() -> Option<String> {
    unsafe {
        let cls = objc_get_class(c"NSWorkspace".as_ptr());
        if cls.is_null() {
            return None;
        }
        let sel_shared = sel_register_name(c"sharedWorkspace".as_ptr());
        let workspace = objc_msg_send(cls, sel_shared);
        if workspace.is_null() {
            return None;
        }
        let sel_front = sel_register_name(c"frontmostApplication".as_ptr());
        let app = objc_msg_send(workspace, sel_front);
        if app.is_null() {
            return None;
        }
        let sel_bundle = sel_register_name(c"bundleIdentifier".as_ptr());
        let ns_str = objc_msg_send(app, sel_bundle);
        if ns_str.is_null() {
            return None;
        }
        let sel_utf8 = sel_register_name(c"UTF8String".as_ptr());
        let cstr_ptr = objc_msg_send(ns_str, sel_utf8) as *const c_char;
        if cstr_ptr.is_null() {
            return None;
        }
        CStr::from_ptr(cstr_ptr).to_str().ok().map(str::to_string)
    }
}
