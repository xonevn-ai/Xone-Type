//! Khai báo FFI tối giản tới CoreFoundation, CoreGraphics, ApplicationServices và Carbon.

use std::ffi::c_void;

pub type CfTypeRef = *const c_void;
pub type CfMachPortRef = *mut c_void;
pub type CfRunLoopSourceRef = *mut c_void;
pub type CfRunLoopRef = *mut c_void;
pub type CfStringRef = *const c_void;

pub type CgEventTapProxy = *mut c_void;
pub type CgEventRef = *mut c_void;
pub type CgEventSourceRef = *mut c_void;
pub type CgEventMask = u64;
pub type CgEventFlags = u64;
pub type CgKeyCode = u16;
pub type UniChar = u16;

pub type CgEventTapCallBack = extern "C" fn(
    proxy: CgEventTapProxy,
    event_type: u32,
    event: CgEventRef,
    user_info: *mut c_void,
) -> CgEventRef;

pub const K_CG_SESSION_EVENT_TAP: u32 = 1;
pub const K_CG_HEAD_INSERT_EVENT_TAP: u32 = 0;
pub const K_CG_EVENT_TAP_OPTION_DEFAULT: u32 = 0;

pub const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
pub const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
pub const K_CG_EVENT_OTHER_MOUSE_DOWN: u32 = 25;
pub const K_CG_EVENT_KEY_DOWN: u32 = 10;
pub const K_CG_EVENT_FLAGS_CHANGED: u32 = 12;
pub const K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFFFFFE;
pub const K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFFFFFF;

pub const K_CG_EVENT_SOURCE_USER_DATA: u32 = 42;
pub const K_CG_KEYBOARD_EVENT_AUTOREPEAT: u32 = 8;
pub const K_CG_KEYBOARD_EVENT_KEYCODE: u32 = 9;
pub const K_CG_EVENT_SOURCE_STATE_PRIVATE: i32 = -1;

pub const K_CG_EVENT_FLAG_MASK_SHIFT: u64 = 0x0002_0000;
pub const K_CG_EVENT_FLAG_MASK_CONTROL: u64 = 0x0004_0000;
pub const K_CG_EVENT_FLAG_MASK_ALTERNATE: u64 = 0x0008_0000;
pub const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 0x0010_0000;

extern "C" {
    #[link_name = "kCFRunLoopCommonModes"]
    pub static K_CF_RUN_LOOP_COMMON_MODES: CfStringRef;

    #[link_name = "CFRetain"]
    pub fn cf_retain(cf: CfTypeRef) -> CfTypeRef;
    #[link_name = "CFRelease"]
    pub fn cf_release(cf: CfTypeRef);
    #[link_name = "CFMachPortCreateRunLoopSource"]
    pub fn cf_mach_port_create_run_loop_source(
        allocator: CfTypeRef,
        port: CfMachPortRef,
        order: isize,
    ) -> CfRunLoopSourceRef;
    #[link_name = "CFMachPortInvalidate"]
    pub fn cf_mach_port_invalidate(port: CfMachPortRef);

    #[link_name = "CFRunLoopGetCurrent"]
    pub fn cf_run_loop_get_current() -> CfRunLoopRef;
    #[link_name = "CFRunLoopAddSource"]
    pub fn cf_run_loop_add_source(rl: CfRunLoopRef, source: CfRunLoopSourceRef, mode: CfStringRef);
    #[link_name = "CFRunLoopRun"]
    pub fn cf_run_loop_run();
    #[link_name = "CFRunLoopStop"]
    pub fn cf_run_loop_stop(rl: CfRunLoopRef);

    #[link_name = "CGEventTapCreate"]
    pub fn cg_event_tap_create(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: CgEventMask,
        callback: CgEventTapCallBack,
        user_info: *mut c_void,
    ) -> CfMachPortRef;
    #[link_name = "CGEventTapEnable"]
    pub fn cg_event_tap_enable(tap: CfMachPortRef, enable: bool);
    #[link_name = "CGEventTapPostEvent"]
    pub fn cg_event_tap_post_event(proxy: CgEventTapProxy, event: CgEventRef);
    #[link_name = "CGEventPost"]
    pub fn cg_event_post(tap: u32, event: CgEventRef);

    #[link_name = "CGEventCreateKeyboardEvent"]
    pub fn cg_event_create_keyboard_event(
        source: CgEventSourceRef,
        virtual_key: CgKeyCode,
        key_down: bool,
    ) -> CgEventRef;
    #[link_name = "CGEventSourceCreate"]
    pub fn cg_event_source_create(state_id: i32) -> CgEventSourceRef;
    #[link_name = "CGEventKeyboardSetUnicodeString"]
    pub fn cg_event_keyboard_set_unicode_string(
        event: CgEventRef,
        string_length: usize,
        unicode_string: *const UniChar,
    );
    #[link_name = "CGEventKeyboardGetUnicodeString"]
    pub fn cg_event_keyboard_get_unicode_string(
        event: CgEventRef,
        max_string_length: usize,
        actual_string_length: *mut usize,
        unicode_string: *mut UniChar,
    );
    #[link_name = "CGEventGetFlags"]
    pub fn cg_event_get_flags(event: CgEventRef) -> CgEventFlags;
    #[link_name = "CGEventSetFlags"]
    pub fn cg_event_set_flags(event: CgEventRef, flags: CgEventFlags);
    #[link_name = "CGEventGetIntegerValueField"]
    pub fn cg_event_get_integer_value_field(event: CgEventRef, field: u32) -> i64;
    #[link_name = "CGEventSetIntegerValueField"]
    pub fn cg_event_set_integer_value_field(event: CgEventRef, field: u32, value: i64);

    #[link_name = "AXIsProcessTrusted"]
    pub fn ax_is_process_trusted() -> bool;
    #[link_name = "IsSecureEventInputEnabled"]
    pub fn is_secure_event_input_enabled() -> bool;
}
