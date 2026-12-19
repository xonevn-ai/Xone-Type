//! Dán sticker lên `NSPasteboard` (một `NSPasteboardItem` duy nhất) và lưu/trả lại clipboard gốc an toàn.

use std::time::{Duration, Instant};

use zeroize::Zeroize;

pub const RESTORE_DELAY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteboardItemData {
    pub entries: Vec<(String, Vec<u8>)>,
}

impl Drop for PasteboardItemData {
    fn drop(&mut self) {
        for (_, bytes) in &mut self.entries {
            bytes.zeroize();
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardSnapshot {
    pub items: Vec<PasteboardItemData>,
}

pub enum StickerPasteData<'a> {
    Animated {
        gif_bytes: &'a [u8],
        gif_file_url: &'a str,
        png_bytes: &'a [u8],
    },
    Static {
        png_bytes: &'a [u8],
    },
}

pub trait ClipboardBackend {
    fn change_count(&self) -> isize;
    fn read_snapshot(&self) -> ClipboardSnapshot;
    fn write_snapshot(&self, snap: &ClipboardSnapshot) -> bool;
    fn write_sticker(&self, payload: &StickerPasteData<'_>) -> Result<isize, String>;
    fn send_cmd_v(&self) -> Result<(), String>;
}

struct PendingRestore {
    snapshot: ClipboardSnapshot,
    expected_change_count: isize,
    deadline: Instant,
}

/// Quản lý lưu và trả lại clipboard sau 1 giây trên vòng lặp chính, không chặn luồng gõ phím.
pub struct ClipboardRestoreController<B: ClipboardBackend> {
    backend: B,
    pending: Option<PendingRestore>,
}

impl<B: ClipboardBackend> ClipboardRestoreController<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            pending: None,
        }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn has_pending_restore(&self) -> bool {
        self.pending.is_some()
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|p| p.deadline)
    }

    /// Lưu clipboard gốc (nếu chưa có lượt chờ trước đó), ghi sticker, gửi `⌘V` và hẹn giờ 1 giây.
    pub fn paste_sticker(
        &mut self,
        payload: &StickerPasteData<'_>,
        now: Instant,
    ) -> Result<Instant, String> {
        // Bấm sticker thứ hai trong lúc chờ: giữ bản lưu GỐC, trừ khi người dùng vừa chép thứ khác.
        let count_before = self.backend.change_count();
        let original = match self.pending.take() {
            Some(prev) if prev.expected_change_count == count_before => prev.snapshot,
            _ => self.backend.read_snapshot(),
        };

        let written_change_count = match self.backend.write_sticker(payload) {
            Ok(cc) => cc,
            Err(err) => {
                // Ghi hỏng có thể đã xoá clipboard, hoặc sticker trước vẫn còn nằm đó.
                let _ = self.backend.write_snapshot(&original);
                return Err(err);
            }
        };

        if let Err(err) = self.backend.send_cmd_v() {
            if self.backend.change_count() == written_change_count {
                let _ = self.backend.write_snapshot(&original);
            }
            return Err(err);
        }

        let deadline = now + RESTORE_DELAY;
        self.pending = Some(PendingRestore {
            snapshot: original,
            expected_change_count: written_change_count,
            deadline,
        });
        Ok(deadline)
    }

    /// Trả lại clipboard nếu đã tới hạn 1 giây. Trả `true` nếu đã ghi lại nội dung gốc.
    pub fn restore_if_due(&mut self, now: Instant) -> bool {
        let is_due = self.pending.as_ref().is_some_and(|p| now >= p.deadline);
        if is_due {
            self.restore_now()
        } else {
            false
        }
    }

    /// Trả lại clipboard ngay lập tức (dùng khi thoát app trong lúc chờ). Chỉ ghi nếu `changeCount` chưa đổi.
    pub fn restore_now(&mut self) -> bool {
        let Some(pending) = self.pending.take() else {
            return false;
        };
        if self.backend.change_count() == pending.expected_change_count {
            self.backend.write_snapshot(&pending.snapshot)
        } else {
            false
        }
        // `pending.snapshot` bị drop tại đây và tự zeroize mọi buffer.
    }
}

#[cfg(target_os = "macos")]
pub mod macos {
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::fs;
    use std::path::Path;
    use std::thread;
    use std::time::Duration;

    use crate::ffi::{
        cf_release, cg_event_create_keyboard_event, cg_event_post, cg_event_set_flags,
        cg_event_set_integer_value_field, cg_event_source_create, K_CG_EVENT_FLAG_MASK_COMMAND,
        K_CG_EVENT_SOURCE_STATE_PRIVATE, K_CG_EVENT_SOURCE_USER_DATA,
        K_CG_KEYBOARD_EVENT_AUTOREPEAT, K_CG_SESSION_EVENT_TAP,
    };
    use crate::inject::XONE_EVENT_TAG;

    use super::{ClipboardBackend, ClipboardSnapshot, PasteboardItemData, StickerPasteData};

    const VK_V: u16 = 0x09;

    extern "C" {
        #[link_name = "objc_getClass"]
        fn objc_get_class(name: *const c_char) -> *mut c_void;
        #[link_name = "sel_registerName"]
        fn sel_register_name(name: *const c_char) -> *mut c_void;
        #[link_name = "objc_msgSend"]
        fn objc_msg_send_raw();
    }

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {}

    unsafe fn msg0(obj: *mut c_void, sel: *const c_char) -> *mut c_void {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel))
    }

    unsafe fn msg0_isize(obj: *mut c_void, sel: *const c_char) -> isize {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> isize =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel))
    }

    unsafe fn msg0_usize(obj: *mut c_void, sel: *const c_char) -> usize {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> usize =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel))
    }

    unsafe fn msg0_ptr(obj: *mut c_void, sel: *const c_char) -> *const c_void {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const c_void =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel))
    }

    unsafe fn msg0_cstr(obj: *mut c_void, sel: *const c_char) -> *const c_char {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const c_char =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel))
    }

    unsafe fn msg1(obj: *mut c_void, sel: *const c_char, a1: *mut c_void) -> *mut c_void {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel), a1)
    }

    unsafe fn msg1_usize(obj: *mut c_void, sel: *const c_char, a1: usize) -> *mut c_void {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel), a1)
    }

    unsafe fn msg1_bool(obj: *mut c_void, sel: *const c_char, a1: *mut c_void) -> bool {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> bool =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel), a1)
    }

    unsafe fn msg2_bytes_len(
        obj: *mut c_void,
        sel: *const c_char,
        bytes: *const c_void,
        len: usize,
    ) -> *mut c_void {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_void, usize) -> *mut c_void =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel), bytes, len)
    }

    unsafe fn msg2_bool(
        obj: *mut c_void,
        sel: *const c_char,
        a1: *mut c_void,
        a2: *mut c_void,
    ) -> bool {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> bool =
            std::mem::transmute(objc_msg_send_raw as *const c_void);
        f(obj, sel_register_name(sel), a1, a2)
    }

    unsafe fn with_pool<T>(f: impl FnOnce() -> T) -> T {
        let pool_cls = objc_get_class(c"NSAutoreleasePool".as_ptr());
        let alloc = msg0(pool_cls, c"alloc".as_ptr());
        let pool = msg0(alloc, c"init".as_ptr());
        let out = f();
        if !pool.is_null() {
            let _ = msg0(pool, c"drain".as_ptr());
        }
        out
    }

    unsafe fn ns_string(s: &str) -> Result<*mut c_void, String> {
        let cstr = CString::new(s).map_err(|_| "Chuỗi chứa ký tự NUL".to_string())?;
        let cls = objc_get_class(c"NSString".as_ptr());
        let obj = msg1(
            cls,
            c"stringWithUTF8String:".as_ptr(),
            cstr.as_ptr().cast_mut().cast(),
        );
        if obj.is_null() {
            return Err("Không tạo được NSString".to_string());
        }
        Ok(obj)
    }

    unsafe fn ns_data(bytes: &[u8]) -> Result<*mut c_void, String> {
        let cls = objc_get_class(c"NSData".as_ptr());
        let ptr = if bytes.is_empty() {
            std::ptr::null()
        } else {
            bytes.as_ptr().cast()
        };
        let obj = msg2_bytes_len(cls, c"dataWithBytes:length:".as_ptr(), ptr, bytes.len());
        if obj.is_null() {
            return Err("Không tạo được NSData".to_string());
        }
        Ok(obj)
    }

    unsafe fn general_pasteboard() -> *mut c_void {
        let cls = objc_get_class(c"NSPasteboard".as_ptr());
        msg0(cls, c"generalPasteboard".as_ptr())
    }

    pub fn file_path_to_url_string(path: &Path) -> Result<String, String> {
        let abs = fs::canonicalize(path).map_err(|e| format!("Không tìm thấy tệp sticker: {e}"))?;
        unsafe {
            with_pool(|| {
                let ns_path = ns_string(&abs.to_string_lossy())?;
                let url_cls = objc_get_class(c"NSURL".as_ptr());
                let file_url = msg1(url_cls, c"fileURLWithPath:".as_ptr(), ns_path);
                if file_url.is_null() {
                    return Err("Không tạo được NSURL cho sticker".to_string());
                }
                let abs_str = msg0(file_url, c"absoluteString".as_ptr());
                if abs_str.is_null() {
                    return Err("Không lấy được URL chuỗi cho sticker".to_string());
                }
                let cstr = msg0_cstr(abs_str, c"UTF8String".as_ptr());
                if cstr.is_null() {
                    return Err("URL sticker không hợp lệ".to_string());
                }
                Ok(CStr::from_ptr(cstr).to_string_lossy().into_owned())
            })
        }
    }

    pub struct MacOsPasteboardBackend;

    impl ClipboardBackend for MacOsPasteboardBackend {
        fn change_count(&self) -> isize {
            unsafe {
                with_pool(|| {
                    let pb = general_pasteboard();
                    if pb.is_null() {
                        0
                    } else {
                        msg0_isize(pb, c"changeCount".as_ptr())
                    }
                })
            }
        }

        fn read_snapshot(&self) -> ClipboardSnapshot {
            unsafe {
                with_pool(|| {
                    let pb = general_pasteboard();
                    if pb.is_null() {
                        return ClipboardSnapshot::default();
                    }
                    let items_arr = msg0(pb, c"pasteboardItems".as_ptr());
                    if items_arr.is_null() {
                        return ClipboardSnapshot::default();
                    }
                    let item_count = msg0_usize(items_arr, c"count".as_ptr());
                    let mut items = Vec::with_capacity(item_count);

                    for i in 0..item_count {
                        let pb_item = msg1_usize(items_arr, c"objectAtIndex:".as_ptr(), i);
                        if pb_item.is_null() {
                            continue;
                        }
                        let types_arr = msg0(pb_item, c"types".as_ptr());
                        if types_arr.is_null() {
                            continue;
                        }
                        let type_count = msg0_usize(types_arr, c"count".as_ptr());
                        let mut entries = Vec::with_capacity(type_count);
                        for j in 0..type_count {
                            let uti_ns = msg1_usize(types_arr, c"objectAtIndex:".as_ptr(), j);
                            if uti_ns.is_null() {
                                continue;
                            }
                            let uti_cstr = msg0_cstr(uti_ns, c"UTF8String".as_ptr());
                            if uti_cstr.is_null() {
                                continue;
                            }
                            let uti = CStr::from_ptr(uti_cstr).to_string_lossy().into_owned();
                            let data_obj = msg1(pb_item, c"dataForType:".as_ptr(), uti_ns);
                            if data_obj.is_null() {
                                continue;
                            }
                            let len = msg0_usize(data_obj, c"length".as_ptr());
                            let bytes = if len == 0 {
                                Vec::new()
                            } else {
                                let ptr = msg0_ptr(data_obj, c"bytes".as_ptr()) as *const u8;
                                if ptr.is_null() {
                                    continue;
                                }
                                std::slice::from_raw_parts(ptr, len).to_vec()
                            };
                            entries.push((uti, bytes));
                        }
                        if !entries.is_empty() {
                            items.push(PasteboardItemData { entries });
                        }
                    }

                    ClipboardSnapshot { items }
                })
            }
        }

        fn write_snapshot(&self, snap: &ClipboardSnapshot) -> bool {
            unsafe {
                with_pool(|| {
                    let pb = general_pasteboard();
                    if pb.is_null() {
                        return false;
                    }
                    let _ = msg0_isize(pb, c"clearContents".as_ptr());
                    if snap.items.is_empty() {
                        return true;
                    }

                    let arr_cls = objc_get_class(c"NSMutableArray".as_ptr());
                    let objs = msg0(arr_cls, c"array".as_ptr());
                    let pb_item_cls = objc_get_class(c"NSPasteboardItem".as_ptr());

                    for item in &snap.items {
                        let alloc = msg0(pb_item_cls, c"alloc".as_ptr());
                        let pb_item = msg0(alloc, c"init".as_ptr());
                        if pb_item.is_null() {
                            return false;
                        }
                        for (uti, bytes) in &item.entries {
                            let Ok(uti_ns) = ns_string(uti) else {
                                let _ = msg0(pb_item, c"release".as_ptr());
                                return false;
                            };
                            let Ok(data_ns) = ns_data(bytes) else {
                                let _ = msg0(pb_item, c"release".as_ptr());
                                return false;
                            };
                            let _ =
                                msg2_bool(pb_item, c"setData:forType:".as_ptr(), data_ns, uti_ns);
                        }
                        let _ = msg1(objs, c"addObject:".as_ptr(), pb_item);
                        let _ = msg0(pb_item, c"release".as_ptr());
                    }

                    msg1_bool(pb, c"writeObjects:".as_ptr(), objs)
                })
            }
        }

        fn write_sticker(&self, payload: &StickerPasteData<'_>) -> Result<isize, String> {
            unsafe {
                with_pool(|| {
                    let pb = general_pasteboard();
                    if pb.is_null() {
                        return Err("Không lấy được NSPasteboard.generalPasteboard".to_string());
                    }
                    let item_cls = objc_get_class(c"NSPasteboardItem".as_ptr());
                    let alloc = msg0(item_cls, c"alloc".as_ptr());
                    let pb_item = msg0(alloc, c"init".as_ptr());
                    if pb_item.is_null() {
                        return Err("Không tạo được NSPasteboardItem".to_string());
                    }

                    let write_res: Result<(), String> = (|| {
                        match payload {
                            StickerPasteData::Animated {
                                gif_bytes,
                                gif_file_url,
                                png_bytes,
                            } => {
                                let gif_ns = ns_data(gif_bytes)?;
                                let gif_uti = ns_string("com.compuserve.gif")?;
                                if !msg2_bool(
                                    pb_item,
                                    c"setData:forType:".as_ptr(),
                                    gif_ns,
                                    gif_uti,
                                ) {
                                    return Err("Không ghi được com.compuserve.gif".to_string());
                                }

                                let url_ns = ns_string(gif_file_url)?;
                                let url_uti = ns_string("public.file-url")?;
                                if !msg2_bool(
                                    pb_item,
                                    c"setString:forType:".as_ptr(),
                                    url_ns,
                                    url_uti,
                                ) {
                                    return Err("Không ghi được public.file-url".to_string());
                                }

                                let png_ns = ns_data(png_bytes)?;
                                let png_uti = ns_string("public.png")?;
                                if !msg2_bool(
                                    pb_item,
                                    c"setData:forType:".as_ptr(),
                                    png_ns,
                                    png_uti,
                                ) {
                                    return Err("Không ghi được public.png".to_string());
                                }
                            }
                            StickerPasteData::Static { png_bytes } => {
                                let png_ns = ns_data(png_bytes)?;
                                let png_uti = ns_string("public.png")?;
                                if !msg2_bool(
                                    pb_item,
                                    c"setData:forType:".as_ptr(),
                                    png_ns,
                                    png_uti,
                                ) {
                                    return Err("Không ghi được public.png".to_string());
                                }
                            }
                        }

                        let transient_ns = ns_data(&[])?;
                        let transient_uti = ns_string("org.nspasteboard.TransientType")?;
                        if !msg2_bool(
                            pb_item,
                            c"setData:forType:".as_ptr(),
                            transient_ns,
                            transient_uti,
                        ) {
                            return Err("Không ghi được org.nspasteboard.TransientType".to_string());
                        }
                        Ok(())
                    })();

                    if let Err(err) = write_res {
                        let _ = msg0(pb_item, c"release".as_ptr());
                        return Err(err);
                    }

                    let arr_cls = objc_get_class(c"NSArray".as_ptr());
                    let objs = msg1(arr_cls, c"arrayWithObject:".as_ptr(), pb_item);
                    let _ = msg0(pb_item, c"release".as_ptr());

                    let _ = msg0_isize(pb, c"clearContents".as_ptr());
                    if !msg1_bool(pb, c"writeObjects:".as_ptr(), objs) {
                        return Err("NSPasteboard writeObjects thất bại".to_string());
                    }

                    Ok(msg0_isize(pb, c"changeCount".as_ptr()))
                })
            }
        }

        fn send_cmd_v(&self) -> Result<(), String> {
            unsafe {
                let source = cg_event_source_create(K_CG_EVENT_SOURCE_STATE_PRIVATE);
                if source.is_null() {
                    return Err("Không tạo được CGEventSource cho ⌘V".to_string());
                }
                let down = cg_event_create_keyboard_event(source, VK_V, true);
                let up = cg_event_create_keyboard_event(source, VK_V, false);
                if down.is_null() || up.is_null() {
                    if !down.is_null() {
                        cf_release(down.cast());
                    }
                    if !up.is_null() {
                        cf_release(up.cast());
                    }
                    cf_release(source.cast());
                    return Err("Không tạo được sự kiện ⌘V".to_string());
                }
                cg_event_set_flags(down, K_CG_EVENT_FLAG_MASK_COMMAND);
                cg_event_set_integer_value_field(down, K_CG_KEYBOARD_EVENT_AUTOREPEAT, 0);
                cg_event_set_integer_value_field(down, K_CG_EVENT_SOURCE_USER_DATA, XONE_EVENT_TAG);

                cg_event_set_flags(up, K_CG_EVENT_FLAG_MASK_COMMAND);
                cg_event_set_integer_value_field(up, K_CG_KEYBOARD_EVENT_AUTOREPEAT, 0);
                cg_event_set_integer_value_field(up, K_CG_EVENT_SOURCE_USER_DATA, XONE_EVENT_TAG);

                cg_event_post(K_CG_SESSION_EVENT_TAP, down);
                thread::sleep(Duration::from_millis(12));
                cg_event_post(K_CG_SESSION_EVENT_TAP, up);

                cf_release(down.cast());
                cf_release(up.cast());
                cf_release(source.cast());
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct MockClipboard {
        change_count: Cell<isize>,
        current: RefCell<ClipboardSnapshot>,
        writes: RefCell<Vec<Vec<String>>>,
        cmd_v_count: Cell<usize>,
        fail_write_after_clear: Cell<bool>,
    }

    impl MockClipboard {
        fn with_initial(snap: ClipboardSnapshot) -> Self {
            Self {
                change_count: Cell::new(10),
                current: RefCell::new(snap),
                writes: RefCell::new(Vec::new()),
                cmd_v_count: Cell::new(0),
                fail_write_after_clear: Cell::new(false),
            }
        }

        fn external_copy(&self, text: &str) {
            self.change_count.set(self.change_count.get() + 1);
            *self.current.borrow_mut() = ClipboardSnapshot {
                items: vec![PasteboardItemData {
                    entries: vec![("public.utf8-plain-text".into(), text.as_bytes().to_vec())],
                }],
            };
        }
    }

    impl ClipboardBackend for MockClipboard {
        fn change_count(&self) -> isize {
            self.change_count.get()
        }

        fn read_snapshot(&self) -> ClipboardSnapshot {
            self.current.borrow().clone()
        }

        fn write_snapshot(&self, snap: &ClipboardSnapshot) -> bool {
            self.change_count.set(self.change_count.get() + 1);
            *self.current.borrow_mut() = snap.clone();
            true
        }

        fn write_sticker(&self, payload: &StickerPasteData<'_>) -> Result<isize, String> {
            if self.fail_write_after_clear.get() {
                self.change_count.set(self.change_count.get() + 1);
                *self.current.borrow_mut() = ClipboardSnapshot::default();
                return Err("writeObjects thất bại".into());
            }
            let mut order = Vec::new();
            let mut entries = Vec::new();
            match payload {
                StickerPasteData::Animated {
                    gif_bytes,
                    gif_file_url,
                    png_bytes,
                } => {
                    order.push("com.compuserve.gif".to_string());
                    order.push("public.file-url".to_string());
                    order.push("public.png".to_string());
                    order.push("org.nspasteboard.TransientType".to_string());
                    entries.push(("com.compuserve.gif".to_string(), (*gif_bytes).to_vec()));
                    entries.push((
                        "public.file-url".to_string(),
                        gif_file_url.as_bytes().to_vec(),
                    ));
                    entries.push(("public.png".to_string(), (*png_bytes).to_vec()));
                    entries.push(("org.nspasteboard.TransientType".to_string(), Vec::new()));
                }
                StickerPasteData::Static { png_bytes } => {
                    order.push("public.png".to_string());
                    order.push("org.nspasteboard.TransientType".to_string());
                    entries.push(("public.png".to_string(), (*png_bytes).to_vec()));
                    entries.push(("org.nspasteboard.TransientType".to_string(), Vec::new()));
                }
            }
            self.writes.borrow_mut().push(order);
            self.change_count.set(self.change_count.get() + 1);
            *self.current.borrow_mut() = ClipboardSnapshot {
                items: vec![PasteboardItemData { entries }],
            };
            Ok(self.change_count.get())
        }

        fn send_cmd_v(&self) -> Result<(), String> {
            self.cmd_v_count.set(self.cmd_v_count.get() + 1);
            Ok(())
        }
    }

    fn original_rich_snapshot() -> ClipboardSnapshot {
        ClipboardSnapshot {
            items: vec![PasteboardItemData {
                entries: vec![
                    ("public.utf8-plain-text".into(), b"Xin chao".to_vec()),
                    ("public.rtf".into(), b"{\\rtf1 Xin chao}".to_vec()),
                ],
            }],
        }
    }

    #[test]
    fn restores_original_clipboard_after_one_second_and_checks_type_order() {
        let orig = original_rich_snapshot();
        let mut ctrl = ClipboardRestoreController::new(MockClipboard::with_initial(orig.clone()));
        let t0 = Instant::now();

        let payload = StickerPasteData::Animated {
            gif_bytes: b"GIF89a",
            gif_file_url: "file:///app/sticker.gif",
            png_bytes: b"PNG",
        };
        let deadline = ctrl.paste_sticker(&payload, t0).unwrap();
        assert_eq!(ctrl.backend().cmd_v_count.get(), 1);
        assert_eq!(
            ctrl.backend().writes.borrow()[0],
            vec![
                "com.compuserve.gif",
                "public.file-url",
                "public.png",
                "org.nspasteboard.TransientType",
            ]
        );
        assert!(ctrl.has_pending_restore());
        assert!(!ctrl.restore_if_due(t0 + Duration::from_millis(900)));

        assert!(ctrl.restore_if_due(deadline));
        assert!(!ctrl.has_pending_restore());
        assert_eq!(ctrl.backend().read_snapshot(), orig);
    }

    #[test]
    fn skips_restore_when_user_copied_something_else_before_deadline() {
        let orig = original_rich_snapshot();
        let mut ctrl = ClipboardRestoreController::new(MockClipboard::with_initial(orig));
        let t0 = Instant::now();

        let payload = StickerPasteData::Static { png_bytes: b"PNG1" };
        let deadline = ctrl.paste_sticker(&payload, t0).unwrap();
        assert_eq!(
            ctrl.backend().writes.borrow()[0],
            vec!["public.png", "org.nspasteboard.TransientType"]
        );

        ctrl.backend().external_copy("user copied text");
        assert!(!ctrl.restore_if_due(deadline));
        assert!(!ctrl.has_pending_restore());
        assert_eq!(
            ctrl.backend().read_snapshot().items[0].entries[0].1,
            b"user copied text"
        );
    }

    #[test]
    fn consecutive_stickers_preserve_original_pre_first_clipboard() {
        let orig = original_rich_snapshot();
        let mut ctrl = ClipboardRestoreController::new(MockClipboard::with_initial(orig.clone()));
        let t0 = Instant::now();

        ctrl.paste_sticker(&StickerPasteData::Static { png_bytes: b"S1" }, t0)
            .unwrap();
        let t1 = t0 + Duration::from_millis(250);
        let d2 = ctrl
            .paste_sticker(&StickerPasteData::Static { png_bytes: b"S2" }, t1)
            .unwrap();

        // Chưa tới hạn thứ hai thì không trả lại sớm theo hạn thứ nhất.
        assert!(!ctrl.restore_if_due(t0 + Duration::from_secs(1)));
        assert!(ctrl.has_pending_restore());

        assert!(ctrl.restore_if_due(d2));
        assert!(!ctrl.has_pending_restore());
        assert_eq!(ctrl.backend().read_snapshot(), orig);
    }

    #[test]
    fn copy_between_two_stickers_is_kept_instead_of_older_clipboard() {
        let mut ctrl =
            ClipboardRestoreController::new(MockClipboard::with_initial(original_rich_snapshot()));
        let t0 = Instant::now();

        ctrl.paste_sticker(&StickerPasteData::Static { png_bytes: b"S1" }, t0)
            .unwrap();
        ctrl.backend().external_copy("vua chep");
        let copied = ctrl.backend().read_snapshot();
        let deadline = ctrl
            .paste_sticker(
                &StickerPasteData::Static { png_bytes: b"S2" },
                t0 + Duration::from_millis(500),
            )
            .unwrap();

        assert!(ctrl.restore_if_due(deadline));
        assert_eq!(ctrl.backend().read_snapshot(), copied);
    }

    #[test]
    fn failed_write_after_clear_gives_original_clipboard_back() {
        let orig = original_rich_snapshot();
        let sticker = StickerPasteData::Static { png_bytes: b"S1" };

        let mut first = ClipboardRestoreController::new(MockClipboard::with_initial(orig.clone()));
        first.backend().fail_write_after_clear.set(true);
        assert!(first.paste_sticker(&sticker, Instant::now()).is_err());
        assert_eq!(first.backend().read_snapshot(), orig);
        assert_eq!(first.backend().cmd_v_count.get(), 0);

        let mut second = ClipboardRestoreController::new(MockClipboard::with_initial(orig.clone()));
        second.paste_sticker(&sticker, Instant::now()).unwrap();
        second.backend().fail_write_after_clear.set(true);
        assert!(second.paste_sticker(&sticker, Instant::now()).is_err());
        assert_eq!(second.backend().read_snapshot(), orig);
    }

    #[test]
    fn restore_now_on_exit_restores_original_immediately() {
        let orig = original_rich_snapshot();
        let mut ctrl = ClipboardRestoreController::new(MockClipboard::with_initial(orig.clone()));
        let t0 = Instant::now();

        ctrl.paste_sticker(&StickerPasteData::Static { png_bytes: b"S1" }, t0)
            .unwrap();
        assert!(ctrl.has_pending_restore());
        assert!(ctrl.restore_now());
        assert!(!ctrl.has_pending_restore());
        assert_eq!(ctrl.backend().read_snapshot(), orig);
    }
}
