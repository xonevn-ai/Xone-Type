//! Công cụ thử nghiệm đưa sticker (tĩnh/động) lên clipboard macOS và dán bằng ⌘V.
//!
//! Ví dụ:
//!   cargo run -p xone-os-macos --example spike_sticker_paste -- --mode png
//!   cargo run -p xone-os-macos --example spike_sticker_paste -- --mode tiff --delay-ms 3000
//!   cargo run -p xone-os-macos --example spike_sticker_paste -- --mode gif-data --no-paste
//!   cargo run -p xone-os-macos --example spike_sticker_paste -- --mode gif-url --no-paste

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("spike_sticker_paste chỉ chạy trên macOS.");
}

#[cfg(target_os = "macos")]
fn main() {
    if let Err(err) = macos_spike::run() {
        eprintln!("Lỗi: {err}");
        std::process::exit(1);
    }
}

#[cfg(target_os = "macos")]
mod macos_spike {
    use std::env;
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::fs;
    use std::path::PathBuf;
    use std::ptr::null_mut;
    use std::thread;
    use std::time::Duration;

    const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 0x0010_0000;
    const K_CG_EVENT_SOURCE_STATE_PRIVATE: i32 = -1;
    const K_CG_SESSION_EVENT_TAP: u32 = 1;

    const DEFAULT_PNG_PATH: &str =
        "/Users/dotiendiep/XoneVN/xone-bao-cao/sticker/xuat/tinh-512/be-phim-cam-on.png";
    const DEFAULT_GIF_PATH: &str =
        "/Users/dotiendiep/XoneVN/xone-bao-cao/sticker/xuat/dong/be-phim-cam-on.gif";
    const VK_V: u16 = 0x09;

    extern "C" {
        #[link_name = "CFRelease"]
        fn cf_release(cf: *const c_void);
        #[link_name = "CGEventSourceCreate"]
        fn cg_event_source_create(state_id: i32) -> *mut c_void;
        #[link_name = "CGEventCreateKeyboardEvent"]
        fn cg_event_create_keyboard_event(
            source: *mut c_void,
            virtual_key: u16,
            key_down: bool,
        ) -> *mut c_void;
        #[link_name = "CGEventSetFlags"]
        fn cg_event_set_flags(event: *mut c_void, flags: u64);
        #[link_name = "CGEventPost"]
        fn cg_event_post(tap: u32, event: *mut c_void);
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum PasteMode {
        Png,
        Tiff,
        PngTiff,
        GifData,
        GifUrl,
        Combined,
    }

    impl PasteMode {
        fn parse(s: &str) -> Result<Self, String> {
            match s {
                "png" => Ok(Self::Png),
                "tiff" => Ok(Self::Tiff),
                "png-tiff" => Ok(Self::PngTiff),
                "gif-data" => Ok(Self::GifData),
                "gif-url" => Ok(Self::GifUrl),
                "combined" => Ok(Self::Combined),
                _ => Err(format!(
                    "Chế độ '{s}' không hợp lệ. Dùng: png | tiff | png-tiff | gif-data | gif-url | combined"
                )),
            }
        }

        fn default_path(self) -> &'static str {
            match self {
                Self::Png | Self::Tiff | Self::PngTiff => DEFAULT_PNG_PATH,
                Self::GifData | Self::GifUrl | Self::Combined => DEFAULT_GIF_PATH,
            }
        }
    }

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

    unsafe fn ns_string(s: &str) -> Result<*mut c_void, String> {
        let cstr = CString::new(s).map_err(|_| "Chuỗi chứa NUL".to_string())?;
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
        let obj = msg2_bytes_len(
            cls,
            c"dataWithBytes:length:".as_ptr(),
            bytes.as_ptr().cast(),
            bytes.len(),
        );
        if obj.is_null() {
            return Err("Không tạo được NSData".to_string());
        }
        Ok(obj)
    }

    unsafe fn png_bytes_to_tiff(png_bytes: &[u8]) -> Result<*mut c_void, String> {
        let data = ns_data(png_bytes)?;
        let img_cls = objc_get_class(c"NSImage".as_ptr());
        let alloc = msg0(img_cls, c"alloc".as_ptr());
        let img = msg1(alloc, c"initWithData:".as_ptr(), data);
        if img.is_null() {
            return Err("NSImage initWithData thất bại".to_string());
        }
        let tiff_data = msg0(img, c"TIFFRepresentation".as_ptr());
        let _ = msg0(img, c"release".as_ptr());
        if tiff_data.is_null() {
            return Err("TIFFRepresentation trả về null".to_string());
        }
        Ok(tiff_data)
    }

    unsafe fn pasteboard_types(pb: *mut c_void) -> Vec<String> {
        let arr = msg0(pb, c"types".as_ptr());
        if arr.is_null() {
            return Vec::new();
        }
        let count = msg0_usize(arr, c"count".as_ptr());
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let item = msg1_usize(arr, c"objectAtIndex:".as_ptr(), i);
            if item.is_null() {
                continue;
            }
            let cstr = msg0_cstr(item, c"UTF8String".as_ptr());
            if !cstr.is_null() {
                out.push(CStr::from_ptr(cstr).to_string_lossy().into_owned());
            }
        }
        out
    }

    fn post_cmd_v() -> Result<(), String> {
        unsafe {
            let source = cg_event_source_create(K_CG_EVENT_SOURCE_STATE_PRIVATE);
            if source.is_null() {
                return Err("Không tạo được CGEventSource".to_string());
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
            cg_event_set_flags(up, K_CG_EVENT_FLAG_MASK_COMMAND);
            cg_event_post(K_CG_SESSION_EVENT_TAP, down);
            thread::sleep(Duration::from_millis(12));
            cg_event_post(K_CG_SESSION_EVENT_TAP, up);
            cf_release(down.cast());
            cf_release(up.cast());
            cf_release(source.cast());
        }
        Ok(())
    }

    pub fn run() -> Result<(), String> {
        let mut args = env::args().skip(1);
        let mut mode = PasteMode::Png;
        let mut file_override: Option<PathBuf> = None;
        let mut no_paste = false;
        let mut delay_ms: u64 = 0;
        let mut restore_clip = false;

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--mode" => {
                    let val = args.next().ok_or("Thiếu giá trị cho --mode")?;
                    mode = PasteMode::parse(&val)?;
                }
                "--file" => {
                    let val = args.next().ok_or("Thiếu giá trị cho --file")?;
                    file_override = Some(PathBuf::from(val));
                }
                "--no-paste" => no_paste = true,
                "--restore" => restore_clip = true,
                "--delay-ms" => {
                    let val = args.next().ok_or("Thiếu giá trị cho --delay-ms")?;
                    delay_ms = val
                        .parse::<u64>()
                        .map_err(|_| format!("--delay-ms không hợp lệ: {val}"))?;
                }
                "--verify-restore" => {
                    return verify_clipboard_restore_40();
                }
                other => return Err(format!("Tham số không hỗ trợ: {other}")),
            }
        }

        if mode == PasteMode::Combined {
            use xone_os_macos::sticker_paste::{
                macos::{file_path_to_url_string, MacOsPasteboardBackend},
                ClipboardBackend, StickerPasteData,
            };
            let backend = MacOsPasteboardBackend;
            let saved_clip = restore_clip.then(|| backend.read_snapshot());
            let gif_path = PathBuf::from(
                "/Users/dotiendiep/XoneVN/Xone-Type/assets/stickers/xone/be-phim-cam-on.gif",
            );
            let png_path = PathBuf::from(
                "/Users/dotiendiep/XoneVN/Xone-Type/assets/stickers/xone/be-phim-cam-on.png",
            );
            let gif_bytes = fs::read(&gif_path).map_err(|e| e.to_string())?;
            let png_bytes = fs::read(&png_path).map_err(|e| e.to_string())?;
            let gif_url = file_path_to_url_string(&gif_path)?;
            let payload = StickerPasteData::Animated {
                gif_bytes: &gif_bytes,
                gif_file_url: &gif_url,
                png_bytes: &png_bytes,
            };
            let cc = backend.write_sticker(&payload)?;
            let types = unsafe {
                let pb_cls = objc_get_class(c"NSPasteboard".as_ptr());
                let pb = msg0(pb_cls, c"generalPasteboard".as_ptr());
                pasteboard_types(pb)
            };
            println!("combined changeCount={cc} types={types:?} url={gif_url}");
            if !no_paste {
                if delay_ms > 0 {
                    thread::sleep(Duration::from_millis(delay_ms));
                }
                post_cmd_v()?;
                println!("sent Cmd+V");
                if let Some(snap) = saved_clip {
                    thread::sleep(Duration::from_millis(1000));
                    if backend.change_count() == cc {
                        let ok = backend.write_snapshot(&snap);
                        println!("restored_clipboard={ok}");
                    }
                }
            } else if let Some(snap) = saved_clip {
                let ok = backend.write_snapshot(&snap);
                println!("restored_clipboard={ok}");
            }
            return Ok(());
        }

        let path = file_override.unwrap_or_else(|| PathBuf::from(mode.default_path()));
        if !path.exists() {
            return Err(format!("Không tìm thấy tệp: {}", path.display()));
        }

        let (change_count, types) = unsafe {
            let pool_cls = objc_get_class(c"NSAutoreleasePool".as_ptr());
            let alloc = msg0(pool_cls, c"alloc".as_ptr());
            let pool = msg0(alloc, c"init".as_ptr());

            let pb_cls = objc_get_class(c"NSPasteboard".as_ptr());
            let pb = msg0(pb_cls, c"generalPasteboard".as_ptr());
            if pb.is_null() {
                let _ = msg0(pool, c"drain".as_ptr());
                return Err("Không lấy được NSPasteboard.generalPasteboard".to_string());
            }
            let _ = msg0_isize(pb, c"clearContents".as_ptr());

            match mode {
                PasteMode::Png => {
                    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
                    let data = ns_data(&bytes)?;
                    let uti = ns_string("public.png")?;
                    if !msg2_bool(pb, c"setData:forType:".as_ptr(), data, uti) {
                        return Err("setData:forType: public.png thất bại".to_string());
                    }
                }
                PasteMode::Tiff => {
                    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
                    let tiff = png_bytes_to_tiff(&bytes)?;
                    let uti = ns_string("public.tiff")?;
                    if !msg2_bool(pb, c"setData:forType:".as_ptr(), tiff, uti) {
                        return Err("setData:forType: public.tiff thất bại".to_string());
                    }
                }
                PasteMode::PngTiff => {
                    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
                    let png_data = ns_data(&bytes)?;
                    let tiff_data = png_bytes_to_tiff(&bytes)?;
                    let png_uti = ns_string("public.png")?;
                    let tiff_uti = ns_string("public.tiff")?;
                    let arr_cls = objc_get_class(c"NSMutableArray".as_ptr());
                    let types_arr = msg0(arr_cls, c"array".as_ptr());
                    let _ = msg1(types_arr, c"addObject:".as_ptr(), png_uti);
                    let _ = msg1(types_arr, c"addObject:".as_ptr(), tiff_uti);
                    let f_decl: unsafe extern "C" fn(
                        *mut c_void,
                        *mut c_void,
                        *mut c_void,
                        *mut c_void,
                    ) -> isize = std::mem::transmute(objc_msg_send_raw as *const c_void);
                    let _ = f_decl(
                        pb,
                        sel_register_name(c"declareTypes:owner:".as_ptr()),
                        types_arr,
                        null_mut(),
                    );
                    if !msg2_bool(pb, c"setData:forType:".as_ptr(), png_data, png_uti)
                        || !msg2_bool(pb, c"setData:forType:".as_ptr(), tiff_data, tiff_uti)
                    {
                        return Err("setData:forType: png-tiff thất bại".to_string());
                    }
                }
                PasteMode::GifData => {
                    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
                    let data = ns_data(&bytes)?;
                    let uti = ns_string("com.compuserve.gif")?;
                    if !msg2_bool(pb, c"setData:forType:".as_ptr(), data, uti) {
                        return Err("setData:forType: com.compuserve.gif thất bại".to_string());
                    }
                }
                PasteMode::GifUrl => {
                    let abs = fs::canonicalize(&path).map_err(|e| e.to_string())?;
                    let url_str = ns_string(&abs.to_string_lossy())?;
                    let url_cls = objc_get_class(c"NSURL".as_ptr());
                    let file_url = msg1(url_cls, c"fileURLWithPath:".as_ptr(), url_str);
                    if file_url.is_null() {
                        return Err("NSURL fileURLWithPath thất bại".to_string());
                    }
                    let arr_cls = objc_get_class(c"NSArray".as_ptr());
                    let objs = msg1(arr_cls, c"arrayWithObject:".as_ptr(), file_url);
                    if !msg1_bool(pb, c"writeObjects:".as_ptr(), objs) {
                        return Err("writeObjects: NSURL thất bại".to_string());
                    }
                }
                PasteMode::Combined => unreachable!(),
            }

            let cc = msg0_isize(pb, c"changeCount".as_ptr());
            let types = pasteboard_types(pb);
            let _ = msg0(pool, c"drain".as_ptr());
            (cc, types)
        };

        println!(
            "clipboard changeCount={change_count} file={}",
            path.display()
        );
        println!("clipboard types={types:?}");

        if !no_paste {
            if delay_ms > 0 {
                thread::sleep(Duration::from_millis(delay_ms));
            }
            post_cmd_v()?;
            println!("sent Cmd+V");
        }
        Ok(())
    }

    fn verify_clipboard_restore_40() -> Result<(), String> {
        use xone_os_macos::sticker_paste::{
            macos::MacOsPasteboardBackend, ClipboardBackend, ClipboardSnapshot, PasteboardItemData,
            StickerPasteData,
        };

        let backend = MacOsPasteboardBackend;
        let saved_user_clip = backend.read_snapshot();

        let gif_bytes =
            fs::read("/Users/dotiendiep/XoneVN/Xone-Type/assets/stickers/xone/be-phim-cam-on.gif")
                .map_err(|e| e.to_string())?;
        let png_bytes =
            fs::read("/Users/dotiendiep/XoneVN/Xone-Type/assets/stickers/xone/be-phim-cam-on.png")
                .map_err(|e| e.to_string())?;
        let url_str = "file:///tmp/sticker.gif";

        let samples: [(&str, ClipboardSnapshot); 4] = [
            (
                "text",
                ClipboardSnapshot {
                    items: vec![PasteboardItemData {
                        entries: vec![(
                            "public.utf8-plain-text".into(),
                            b"Van ban thu nghiem tieng Viet".to_vec(),
                        )],
                    }],
                },
            ),
            (
                "rtf",
                ClipboardSnapshot {
                    items: vec![PasteboardItemData {
                        entries: vec![
                            ("public.rtf".into(), b"{\\rtf1\\ansi Xin chao}".to_vec()),
                            ("public.utf8-plain-text".into(), b"Xin chao".to_vec()),
                        ],
                    }],
                },
            ),
            (
                "image",
                ClipboardSnapshot {
                    items: vec![PasteboardItemData {
                        entries: vec![("public.png".into(), png_bytes.clone())],
                    }],
                },
            ),
            (
                "file",
                ClipboardSnapshot {
                    items: vec![PasteboardItemData {
                        entries: vec![(
                            "public.file-url".into(),
                            b"file:///Users/dotiendiep/XoneVN/Xone-Type/README.md".to_vec(),
                        )],
                    }],
                },
            ),
        ];

        for (label, expected) in &samples {
            for round in 0..10 {
                if !backend.write_snapshot(expected) {
                    let _ = backend.write_snapshot(&saved_user_clip);
                    return Err(format!("Ghi snapshot mẫu thất bại ở {label} lần {round}"));
                }
                let snap = backend.read_snapshot();
                let payload = StickerPasteData::Animated {
                    gif_bytes: &gif_bytes,
                    gif_file_url: url_str,
                    png_bytes: &png_bytes,
                };
                let cc = backend.write_sticker(&payload)?;
                if backend.change_count() != cc {
                    let _ = backend.write_snapshot(&saved_user_clip);
                    return Err("changeCount không khớp sau khi ghi sticker".into());
                }
                if !backend.write_snapshot(&snap) {
                    let _ = backend.write_snapshot(&saved_user_clip);
                    return Err(format!("Trả lại snapshot thất bại ở {label} lần {round}"));
                }
                let after = backend.read_snapshot();
                if after != snap {
                    let after_types: Vec<Vec<&str>> = after
                        .items
                        .iter()
                        .map(|it| it.entries.iter().map(|(u, _)| u.as_str()).collect())
                        .collect();
                    let snap_types: Vec<Vec<&str>> = snap
                        .items
                        .iter()
                        .map(|it| it.entries.iter().map(|(u, _)| u.as_str()).collect())
                        .collect();
                    let _ = backend.write_snapshot(&saved_user_clip);
                    return Err(format!(
                        "Sai lệch clipboard (after != snap) ở {label} lần {round}: snap={snap_types:?} after={after_types:?}"
                    ));
                }
                for (i, exp_item) in expected.items.iter().enumerate() {
                    let Some(act_item) = after.items.get(i) else {
                        let _ = backend.write_snapshot(&saved_user_clip);
                        return Err(format!("Thiếu item {i} ở {label} lần {round}"));
                    };
                    for (uti, exp_bytes) in &exp_item.entries {
                        match act_item.entries.iter().find(|(u, _)| u == uti) {
                            Some((_, act_bytes)) if act_bytes == exp_bytes => {}
                            Some((_, act_bytes)) => {
                                let _ = backend.write_snapshot(&saved_user_clip);
                                return Err(format!(
                                    "Sai bytes UTI {uti} ở {label} lần {round}: {} != {}",
                                    act_bytes.len(),
                                    exp_bytes.len()
                                ));
                            }
                            None => {
                                let _ = backend.write_snapshot(&saved_user_clip);
                                return Err(format!("Thiếu UTI {uti} ở {label} lần {round}"));
                            }
                        }
                    }
                }
            }
            println!("RESTORE_OK[{label}]: 10/10 giữ nguyên 100%");
        }

        let _ = backend.write_snapshot(&saved_user_clip);
        Ok(())
    }
}
