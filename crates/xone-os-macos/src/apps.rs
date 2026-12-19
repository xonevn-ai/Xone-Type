//! Tra tên và biểu tượng ứng dụng macOS từ `bundle_id` (chỉ gọi ngoài callback `CGEventTap`).

use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::transmute;
use std::ptr::{null, null_mut};

type Id = *mut c_void;
type Sel = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct NsPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NsSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NsRect {
    origin: NsPoint,
    size: NsSize,
}

const NS_BITMAP_IMAGE_FILE_TYPE_PNG: usize = 4;
const NS_COMPOSITING_OPERATION_SOURCE_OVER: usize = 2;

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

unsafe fn send_0_usize(obj: Id, s: Sel) -> usize {
    let f: unsafe extern "C" fn(Id, Sel) -> usize = transmute(objc_msgSend as *const ());
    f(obj, s)
}

unsafe fn send_0_bytes(obj: Id, s: Sel) -> *const u8 {
    let f: unsafe extern "C" fn(Id, Sel) -> *const u8 = transmute(objc_msgSend as *const ());
    f(obj, s)
}

unsafe fn send_0_cstr(obj: Id, s: Sel) -> *const c_char {
    let f: unsafe extern "C" fn(Id, Sel) -> *const c_char = transmute(objc_msgSend as *const ());
    f(obj, s)
}

unsafe fn send_1_id(obj: Id, s: Sel, a1: Id) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, Id) -> Id = transmute(objc_msgSend as *const ());
    f(obj, s, a1)
}

unsafe fn send_2_id(obj: Id, s: Sel, a1: usize, a2: Id) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, usize, Id) -> Id = transmute(objc_msgSend as *const ());
    f(obj, s, a1, a2)
}

unsafe fn send_1_cstr(obj: Id, s: Sel, a1: *const c_char) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id =
        transmute(objc_msgSend as *const ());
    f(obj, s, a1)
}

unsafe fn nsstring(text: &str) -> Id {
    let Ok(cstr) = CString::new(text) else {
        return null_mut();
    };
    send_1_cstr(
        cls(c"NSString"),
        sel(c"stringWithUTF8String:"),
        cstr.as_ptr(),
    )
}

unsafe fn nsstring_to_rust(obj: Id) -> Option<String> {
    if obj.is_null() {
        return None;
    }
    let ptr = send_0_cstr(obj, sel(c"UTF8String"));
    if ptr.is_null() {
        return None;
    }
    let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
    (!s.trim().is_empty()).then_some(s)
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

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(triple >> 18) & 0x3F] as char);
        out.push(TABLE[(triple >> 12) & 0x3F] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(triple >> 6) & 0x3F] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[triple & 0x3F] as char
        } else {
            '='
        });
    }
    out
}

unsafe fn render_nsimage_png_data_url(image: Id) -> Option<String> {
    if image.is_null() {
        return None;
    }
    let rep_cls = cls(c"NSBitmapImageRep");
    let gc_cls = cls(c"NSGraphicsContext");
    let dict_cls = cls(c"NSDictionary");
    if rep_cls.is_null() || gc_cls.is_null() || dict_cls.is_null() {
        return None;
    }

    let rep_alloc = send_0(rep_cls, sel(c"alloc"));
    let cs_name = nsstring("NSCalibratedRGBColorSpace");
    if rep_alloc.is_null() || cs_name.is_null() {
        return None;
    }

    type InitBitmapFn = unsafe extern "C" fn(
        Id,
        Sel,
        *mut *mut u8,
        isize,
        isize,
        isize,
        isize,
        bool,
        bool,
        Id,
        isize,
        isize,
    ) -> Id;
    let init_bitmap: InitBitmapFn = transmute(objc_msgSend as *const ());
    let rep = init_bitmap(
        rep_alloc,
        sel(c"initWithBitmapDataPlanes:pixelsWide:pixelsHigh:bitsPerSample:samplesPerPixel:hasAlpha:isPlanar:colorSpaceName:bytesPerRow:bitsPerPixel:"),
        null_mut(),
        32,
        32,
        8,
        4,
        true,
        false,
        cs_name,
        0,
        0,
    );
    if rep.is_null() {
        return None;
    }

    let ctx = send_1_id(gc_cls, sel(c"graphicsContextWithBitmapImageRep:"), rep);
    if ctx.is_null() {
        let _ = send_0(rep, sel(c"release"));
        return None;
    }

    let _ = send_0(gc_cls, sel(c"saveGraphicsState"));
    let _ = send_1_id(gc_cls, sel(c"setCurrentContext:"), ctx);

    type DrawInRectFn = unsafe extern "C" fn(Id, Sel, NsRect, NsRect, usize, f64);
    let draw_in_rect: DrawInRectFn = transmute(objc_msgSend as *const ());
    let dst = NsRect {
        origin: NsPoint { x: 0.0, y: 0.0 },
        size: NsSize {
            width: 32.0,
            height: 32.0,
        },
    };
    let zero_rect = NsRect {
        origin: NsPoint { x: 0.0, y: 0.0 },
        size: NsSize {
            width: 0.0,
            height: 0.0,
        },
    };
    draw_in_rect(
        image,
        sel(c"drawInRect:fromRect:operation:fraction:"),
        dst,
        zero_rect,
        NS_COMPOSITING_OPERATION_SOURCE_OVER,
        1.0,
    );

    let _ = send_0(gc_cls, sel(c"restoreGraphicsState"));

    let empty_dict = send_0(dict_cls, sel(c"dictionary"));
    let png_data = send_2_id(
        rep,
        sel(c"representationUsingType:properties:"),
        NS_BITMAP_IMAGE_FILE_TYPE_PNG,
        empty_dict,
    );
    let _ = send_0(rep, sel(c"release"));

    if png_data.is_null() {
        return None;
    }
    let len = send_0_usize(png_data, sel(c"length"));
    let ptr = send_0_bytes(png_data, sel(c"bytes"));
    if len == 0 || ptr.is_null() {
        return None;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    Some(format!("data:image/png;base64,{}", encode_base64(slice)))
}

/// Tên dự phòng từ phần cuối của bundle ID khi ứng dụng không còn trên máy.
pub fn fallback_app_name(bundle_id: &str) -> String {
    let trimmed = bundle_id.trim();
    if trimmed.is_empty() {
        return "Ứng dụng không rõ".to_string();
    }
    trimmed
        .rsplit('.')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

/// Tra tên hiển thị và biểu tượng PNG 32×32 (data URL) từ `bundle_id`.
pub fn resolve_app_info(bundle_id: &str) -> (String, Option<String>) {
    let fallback = fallback_app_name(bundle_id);
    if bundle_id.trim().is_empty() {
        return (fallback, None);
    }

    unsafe {
        with_autorelease_pool(|| {
            let ws_cls = cls(c"NSWorkspace");
            if ws_cls.is_null() {
                return (fallback, None);
            }
            let ws = send_0(ws_cls, sel(c"sharedWorkspace"));
            if ws.is_null() {
                return (fallback, None);
            }
            let bid_ns = nsstring(bundle_id);
            if bid_ns.is_null() {
                return (fallback, None);
            }
            let url = send_1_id(ws, sel(c"URLForApplicationWithBundleIdentifier:"), bid_ns);
            if url.is_null() {
                return (fallback, None);
            }

            let mut name: Option<String> = None;
            let bundle_cls = cls(c"NSBundle");
            if !bundle_cls.is_null() {
                let bundle = send_1_id(bundle_cls, sel(c"bundleWithURL:"), url);
                if !bundle.is_null() {
                    let info = send_0(bundle, sel(c"infoDictionary"));
                    if !info.is_null() {
                        let disp =
                            send_1_id(info, sel(c"objectForKey:"), nsstring("CFBundleDisplayName"));
                        name = nsstring_to_rust(disp);
                        if name.is_none() {
                            let bname =
                                send_1_id(info, sel(c"objectForKey:"), nsstring("CFBundleName"));
                            name = nsstring_to_rust(bname);
                        }
                    }
                }
            }

            if name.is_none() {
                let last = send_0(url, sel(c"lastPathComponent"));
                let stripped = if last.is_null() {
                    null()
                } else {
                    send_0(last, sel(c"stringByDeletingPathExtension"))
                };
                name = nsstring_to_rust(stripped as Id);
            }

            let path_ns = send_0(url, sel(c"path"));
            let icon_data_url = if path_ns.is_null() {
                None
            } else {
                let img = send_1_id(ws, sel(c"iconForFile:"), path_ns);
                render_nsimage_png_data_url(img)
            };

            (name.unwrap_or(fallback), icon_data_url)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_unknown_bundle_to_fallback_name() {
        let (name, icon) = resolve_app_info("vn.xone.nonexistent.App");
        assert_eq!(name, "App");
        assert!(icon.is_none());
    }

    #[test]
    fn resolves_finder_bundle_with_name_and_png_icon() {
        let (name, icon) = resolve_app_info("com.apple.finder");
        assert_eq!(name, "Finder");
        let url = icon.expect("Finder phải có icon PNG");
        assert!(url.starts_with("data:image/png;base64,"));
        assert!(url.len() > 100);
    }
}
