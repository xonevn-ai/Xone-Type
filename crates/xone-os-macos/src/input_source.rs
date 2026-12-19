//! Kiểm tra nguồn nhập hiện tại (Carbon TIS) và lắng nghe sự kiện đổi nguồn nhập trên macOS.

use std::ffi::c_void;
use std::process::Command;
use std::ptr::null;
use std::sync::{Mutex, OnceLock};

use crate::ffi::{cf_release, CfStringRef, CfTypeRef};

type TisInputSourceRef = *const c_void;
type CfNotificationCenterRef = *const c_void;

type InputSourceCallback = Box<dyn Fn() + Send + Sync>;
static INPUT_SOURCE_CALLBACK: OnceLock<Mutex<Option<InputSourceCallback>>> = OnceLock::new();

const CF_NOTIFICATION_SUSPENSION_BEHAVIOR_DELIVER_IMMEDIATELY: isize = 4;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    #[link_name = "kTISPropertyInputSourceType"]
    static K_TIS_PROPERTY_INPUT_SOURCE_TYPE: CfStringRef;
    #[link_name = "kTISTypeKeyboardLayout"]
    static K_TIS_TYPE_KEYBOARD_LAYOUT: CfStringRef;
    #[link_name = "kTISNotifySelectedKeyboardInputSourceChanged"]
    static K_TIS_NOTIFY_SELECTED_KEYBOARD_INPUT_SOURCE_CHANGED: CfStringRef;

    #[link_name = "TISCopyCurrentKeyboardInputSource"]
    fn tis_copy_current_keyboard_input_source() -> TisInputSourceRef;
    #[link_name = "TISGetInputSourceProperty"]
    fn tis_get_input_source_property(
        source: TisInputSourceRef,
        property_key: CfStringRef,
    ) -> CfTypeRef;
}

extern "C" {
    #[link_name = "CFEqual"]
    fn cf_equal(cf1: CfTypeRef, cf2: CfTypeRef) -> bool;
    #[link_name = "CFNotificationCenterGetDistributedCenter"]
    fn cf_notification_center_get_distributed_center() -> CfNotificationCenterRef;
    #[link_name = "CFNotificationCenterAddObserver"]
    fn cf_notification_center_add_observer(
        center: CfNotificationCenterRef,
        observer: *const c_void,
        callback: extern "C" fn(
            CfNotificationCenterRef,
            *mut c_void,
            CfStringRef,
            *const c_void,
            *const c_void,
        ),
        name: CfStringRef,
        object: *const c_void,
        suspension_behavior: isize,
    );
}

extern "C" fn on_input_source_changed(
    _center: CfNotificationCenterRef,
    _observer: *mut c_void,
    _name: CfStringRef,
    _object: *const c_void,
    _user_info: *const c_void,
) {
    if let Some(lock) = INPUT_SOURCE_CALLBACK.get() {
        if let Ok(guard) = lock.lock() {
            if let Some(cb) = guard.as_ref() {
                cb();
            }
        }
    }
}

/// Kiểm tra nguồn nhập hiện tại có phải là bố cục bàn phím (`kTISTypeKeyboardLayout`) không.
/// Chỉ gọi trên luồng chính.
pub fn is_keyboard_layout_active() -> bool {
    unsafe {
        let src = tis_copy_current_keyboard_input_source();
        if src.is_null() {
            return true;
        }
        let kind = tis_get_input_source_property(src, K_TIS_PROPERTY_INPUT_SOURCE_TYPE);
        let is_layout = !kind.is_null()
            && !K_TIS_TYPE_KEYBOARD_LAYOUT.is_null()
            && cf_equal(kind, K_TIS_TYPE_KEYBOARD_LAYOUT);
        cf_release(src);
        is_layout
    }
}

/// Đăng ký lắng nghe `kTISNotifySelectedKeyboardInputSourceChanged` trên Distributed Center.
pub fn register_input_source_observer(cb: Box<dyn Fn() + Send + Sync>) {
    let lock = INPUT_SOURCE_CALLBACK.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(cb);
    }

    unsafe {
        let center = cf_notification_center_get_distributed_center();
        if !center.is_null() && !K_TIS_NOTIFY_SELECTED_KEYBOARD_INPUT_SOURCE_CHANGED.is_null() {
            cf_notification_center_add_observer(
                center,
                null(),
                on_input_source_changed,
                K_TIS_NOTIFY_SELECTED_KEYBOARD_INPUT_SOURCE_CHANGED,
                null(),
                CF_NOTIFICATION_SUSPENSION_BEHAVIOR_DELIVER_IMMEDIATELY,
            );
        }
    }
}

/// Mở trang cài đặt Keyboard / Input Sources trong System Settings.
pub fn open_keyboard_settings() {
    let _ = Command::new("open")
        .arg("x-apple.systempreferences:com.apple.Keyboard-Settings.extension")
        .spawn();
}
