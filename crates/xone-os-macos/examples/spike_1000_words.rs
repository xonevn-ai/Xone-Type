//! Công cụ kiểm thử 1.000 từ thật trên macOS qua `CGEventPost` + `NSTextView`.
//!
//! Chạy tay (cần quyền Accessibility cho terminal/IDE, và tắt `xone-agent`):
//!   cargo run --release -p xone-os-macos --example spike_1000_words
//! Tuỳ chọn:
//!   --wpm 120|200|both     (mặc định: both)
//!   --mode seq|overlap|both (mặc định: both)
//!   --words <số>           (mặc định: 1000)
//!   --inject-vk <số>       (mặc định: 10 / 0x0A; truyền 255 để tái hiện lỗi mất chữ)
//!   --seed <số>            (mặc định: 6363390633500152345)

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("spike_1000_words chỉ chạy trên macOS.");
}

#[cfg(target_os = "macos")]
fn main() {
    macos_bench::run();
}

#[cfg(target_os = "macos")]
mod macos_bench {
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::mem::transmute;
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use xone_ime_core::{EngineConfig, InputMethod, ToneStyle};
    use xone_os_macos::benchmark::BENCHMARK_CORPUS as CORPUS;
    use xone_os_macos::inject::DEFAULT_UNICODE_KEYCODE;
    use xone_os_macos::input_source::is_keyboard_layout_active;
    use xone_os_macos::permission::is_accessibility_trusted;
    use xone_os_macos::tap::MacOsTap;

    type Id = *mut c_void;
    type Sel = *mut c_void;
    type CgEventRef = *mut c_void;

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

    const K_CG_HID_EVENT_TAP: u32 = 0;
    const NS_APPLICATION_ACTIVATION_POLICY_REGULAR: isize = 0;
    const NS_WINDOW_STYLE_MASK_TITLED: usize = 1 << 0;
    const NS_WINDOW_STYLE_MASK_CLOSABLE: usize = 1 << 1;
    const NS_WINDOW_STYLE_MASK_RESIZABLE: usize = 1 << 3;
    const NS_BACKING_STORE_BUFFERED: usize = 2;
    const NS_EVENT_TYPE_KEY_DOWN: usize = 10;
    const NS_EVENT_TYPE_KEY_UP: usize = 11;

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreateKeyboardEvent(source: Id, virtual_key: u16, key_down: bool) -> CgEventRef;
        fn CGEventKeyboardSetUnicodeString(
            event: CgEventRef,
            string_length: usize,
            unicode_string: *const u16,
        );
        fn CGEventSetFlags(event: CgEventRef, flags: u64);
        fn CGEventPost(tap: u32, event: CgEventRef);
        fn CFRelease(cf: *const c_void);
    }

    unsafe fn cls(name: &CStr) -> Id {
        unsafe { objc_getClass(name.as_ptr()) }
    }

    unsafe fn sel(name: &CStr) -> Sel {
        unsafe { sel_registerName(name.as_ptr()) }
    }

    unsafe fn send_0(obj: Id, s: Sel) -> Id {
        let f: unsafe extern "C" fn(Id, Sel) -> Id =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s) }
    }

    unsafe fn send_0_bool(obj: Id, s: Sel) -> bool {
        let f: unsafe extern "C" fn(Id, Sel) -> bool =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s) }
    }

    unsafe fn send_0_usize(obj: Id, s: Sel) -> usize {
        let f: unsafe extern "C" fn(Id, Sel) -> usize =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s) }
    }

    unsafe fn send_0_u16(obj: Id, s: Sel) -> u16 {
        let f: unsafe extern "C" fn(Id, Sel) -> u16 =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s) }
    }

    unsafe fn send_0_f64(obj: Id, s: Sel) -> f64 {
        let f: unsafe extern "C" fn(Id, Sel) -> f64 =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s) }
    }

    unsafe fn send_1_id(obj: Id, s: Sel, a1: Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id) -> Id =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s, a1) }
    }

    unsafe fn send_1_bool(obj: Id, s: Sel, a1: bool) {
        let f: unsafe extern "C" fn(Id, Sel, bool) =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s, a1) };
    }

    unsafe fn send_1_isize(obj: Id, s: Sel, a1: isize) -> bool {
        let f: unsafe extern "C" fn(Id, Sel, isize) -> bool =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s, a1) }
    }

    unsafe fn send_1_f64(obj: Id, s: Sel, a1: f64) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, f64) -> Id =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s, a1) }
    }

    unsafe fn send_rect(obj: Id, s: Sel, rect: NsRect) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, NsRect) -> Id =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s, rect) }
    }

    unsafe fn send_init_window(
        obj: Id,
        s: Sel,
        rect: NsRect,
        style: usize,
        backing: usize,
        defer: bool,
    ) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, NsRect, usize, usize, bool) -> Id =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s, rect, style, backing, defer) }
    }

    unsafe fn send_cstr(obj: Id, s: Sel) -> *const c_char {
        let f: unsafe extern "C" fn(Id, Sel) -> *const c_char =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(obj, s) }
    }

    unsafe fn send_next_event(app: Id, until: Id, mode: Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, u64, Id, Id, bool) -> Id =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe {
            f(
                app,
                sel(c"nextEventMatchingMask:untilDate:inMode:dequeue:"),
                u64::MAX,
                until,
                mode,
                true,
            )
        }
    }

    unsafe fn nsstring(text: &str) -> Id {
        let cstr = CString::new(text).unwrap_or_else(|_| CString::new("").unwrap_or_default());
        let ns_string_cls = unsafe { cls(c"NSString") };
        let f: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id =
            unsafe { transmute(objc_msgSend as *const ()) };
        unsafe { f(ns_string_cls, sel(c"stringWithUTF8String:"), cstr.as_ptr()) }
    }

    fn mac_keycode_for_ascii(ch: char) -> u16 {
        match ch.to_ascii_lowercase() {
            'a' => 0,
            's' => 1,
            'd' => 2,
            'f' => 3,
            'h' => 4,
            'g' => 5,
            'z' => 6,
            'x' => 7,
            'c' => 8,
            'v' => 9,
            'b' => 11,
            'q' => 12,
            'w' => 13,
            'e' => 14,
            'r' => 15,
            'y' => 16,
            't' => 17,
            '1' => 18,
            '2' => 19,
            '3' => 20,
            '4' => 21,
            '6' => 22,
            '5' => 23,
            '9' => 25,
            '7' => 26,
            '8' => 28,
            '0' => 29,
            'o' => 31,
            'u' => 32,
            'i' => 34,
            'p' => 35,
            'l' => 37,
            'j' => 38,
            'k' => 40,
            'n' => 45,
            'm' => 46,
            ' ' => 49,
            '\n' => 36,
            '\x08' => 51,
            _ => 0,
        }
    }

    fn post_key_edge(ch: char, down: bool) {
        let vk = mac_keycode_for_ascii(ch);
        let utf16 = [ch as u16];
        let ev = unsafe { CGEventCreateKeyboardEvent(null_mut(), vk, down) };
        if ev.is_null() {
            return;
        }
        unsafe {
            CGEventSetFlags(ev, 0);
            if ch != '\x08' && ch != '\n' {
                CGEventKeyboardSetUnicodeString(ev, 1, utf16.as_ptr());
            }
            CGEventPost(K_CG_HID_EVENT_TAP, ev);
            CFRelease(ev.cast());
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum TypingMode {
        Sequential,
        Overlap,
    }

    impl TypingMode {
        fn label(self) -> &'static str {
            match self {
                Self::Sequential => "tuần tự",
                Self::Overlap => "gõ gối (20-60ms)",
            }
        }
    }

    struct XorShift64(u64);

    impl XorShift64 {
        fn next_u64(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }

        fn overlap_ms(&mut self) -> u64 {
            20 + (self.next_u64() % 41)
        }
    }

    #[derive(Clone)]
    struct WindowKeyEventLog {
        kind: &'static str,
        keycode: u16,
        is_repeat: bool,
        timestamp_s: f64,
        chars: String,
    }

    struct BenchArgs {
        total_words: usize,
        wpms: Vec<u64>,
        modes: Vec<TypingMode>,
        inject_vk: u16,
        seed: u64,
    }

    fn parse_args() -> BenchArgs {
        let mut total_words = 1000usize;
        let mut wpms = vec![120u64, 200u64];
        let mut modes = vec![TypingMode::Sequential, TypingMode::Overlap];
        let mut inject_vk = DEFAULT_UNICODE_KEYCODE;
        let mut seed = 0x584F_4E45_2026_1219u64;

        let mut it = std::env::args().skip(1);
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--words" => {
                    if let Some(v) = it.next() {
                        if let Ok(n) = v.parse::<usize>() {
                            if n > 0 {
                                total_words = n;
                            }
                        }
                    }
                }
                "--wpm" => {
                    if let Some(v) = it.next() {
                        match v.as_str() {
                            "120" => wpms = vec![120],
                            "200" => wpms = vec![200],
                            "both" => wpms = vec![120, 200],
                            _ => {}
                        }
                    }
                }
                "--mode" => {
                    if let Some(v) = it.next() {
                        match v.as_str() {
                            "seq" => modes = vec![TypingMode::Sequential],
                            "overlap" => modes = vec![TypingMode::Overlap],
                            "both" => modes = vec![TypingMode::Sequential, TypingMode::Overlap],
                            _ => {}
                        }
                    }
                }
                "--inject-vk" => {
                    if let Some(v) = it.next() {
                        if let Ok(vk) = v.parse::<u16>() {
                            inject_vk = vk;
                        }
                    }
                }
                "--seed" => {
                    if let Some(v) = it.next() {
                        if let Ok(s) = v.parse::<u64>() {
                            if s != 0 {
                                seed = s;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        BenchArgs {
            total_words,
            wpms,
            modes,
            inject_vk,
            seed,
        }
    }

    pub fn run() {
        if let Ok(out) = std::process::Command::new("pgrep")
            .args(["-x", "xone-agent"])
            .output()
        {
            if out.status.success() {
                eprintln!(
                    "LỖI: Tiến trình xone-agent đang chạy. Hãy thoát XONE Type trước khi chạy spike_1000_words để tránh hai CGEventTap xung đột."
                );
                std::process::exit(1);
            }
        }

        if !is_keyboard_layout_active() {
            eprintln!(
                "LỖI: macOS đang dùng bộ gõ khác (không phải bố cục bàn phím).\n\
                 Hãy chuyển sang bàn phím ABC trước khi chạy spike_1000_words."
            );
            std::process::exit(1);
        }

        if !is_accessibility_trusted() {
            eprintln!(
                "LỖI: Tiến trình hiện tại chưa được cấp quyền Accessibility.\n\
                 Hãy bật quyền cho Terminal/IDE trong System Settings > Privacy & Security > Accessibility rồi chạy lại."
            );
            std::process::exit(1);
        }

        let args = parse_args();

        let cfg = EngineConfig {
            enabled: true,
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            quick_consonant_start: false,
            quick_consonant_end: false,
            auto_restore_english: true,
            enable_macros: true,
            enable_emoji_shortcodes: true,
        };

        let app = unsafe { send_0(cls(c"NSApplication"), sel(c"sharedApplication")) };
        unsafe {
            send_1_isize(
                app,
                sel(c"setActivationPolicy:"),
                NS_APPLICATION_ACTIVATION_POLICY_REGULAR,
            );
            send_0(app, sel(c"finishLaunching"));
        }

        let frame = NsRect {
            origin: NsPoint { x: 0.0, y: 0.0 },
            size: NsSize {
                width: 760.0,
                height: 520.0,
            },
        };
        let style = NS_WINDOW_STYLE_MASK_TITLED
            | NS_WINDOW_STYLE_MASK_CLOSABLE
            | NS_WINDOW_STYLE_MASK_RESIZABLE;
        let window = unsafe {
            let alloc = send_0(cls(c"NSWindow"), sel(c"alloc"));
            send_init_window(
                alloc,
                sel(c"initWithContentRect:styleMask:backing:defer:"),
                frame,
                style,
                NS_BACKING_STORE_BUFFERED,
                false,
            )
        };
        unsafe {
            let title = nsstring("XONE Type — Kiểm thử 1.000 từ thật");
            send_1_id(window, sel(c"setTitle:"), title);
        }

        let text_view = unsafe {
            let alloc = send_0(cls(c"NSTextView"), sel(c"alloc"));
            send_rect(alloc, sel(c"initWithFrame:"), frame)
        };
        unsafe {
            send_1_bool(text_view, sel(c"setRichText:"), false);
            send_1_bool(
                text_view,
                sel(c"setAutomaticQuoteSubstitutionEnabled:"),
                false,
            );
            send_1_bool(
                text_view,
                sel(c"setAutomaticDashSubstitutionEnabled:"),
                false,
            );
            send_1_bool(
                text_view,
                sel(c"setAutomaticTextReplacementEnabled:"),
                false,
            );
            send_1_bool(
                text_view,
                sel(c"setAutomaticSpellingCorrectionEnabled:"),
                false,
            );
            send_1_bool(text_view, sel(c"setContinuousSpellCheckingEnabled:"), false);
            send_1_id(window, sel(c"setContentView:"), text_view);
            send_0(window, sel(c"center"));
            send_1_id(window, sel(c"makeKeyAndOrderFront:"), null_mut());
            send_1_id(window, sel(c"makeFirstResponder:"), text_view);
            send_1_bool(app, sel(c"activateIgnoringOtherApps:"), true);
        }

        let default_mode = unsafe { nsstring("kCFRunLoopDefaultMode") };
        let event_logs: Arc<Mutex<Vec<WindowKeyEventLog>>> = Arc::new(Mutex::new(Vec::new()));

        let pump = |secs: f64, capture: bool| unsafe {
            let until = send_1_f64(cls(c"NSDate"), sel(c"dateWithTimeIntervalSinceNow:"), secs);
            loop {
                let ev = send_next_event(app, until, default_mode);
                if ev.is_null() {
                    break;
                }
                if capture {
                    let ev_type = send_0_usize(ev, sel(c"type"));
                    if ev_type == NS_EVENT_TYPE_KEY_DOWN || ev_type == NS_EVENT_TYPE_KEY_UP {
                        let keycode = send_0_u16(ev, sel(c"keyCode"));
                        let is_repeat = send_0_bool(ev, sel(c"isARepeat"));
                        let timestamp_s = send_0_f64(ev, sel(c"timestamp"));
                        let chars_ns = send_0(ev, sel(c"characters"));
                        let chars_ptr = if chars_ns.is_null() {
                            null_mut()
                        } else {
                            send_cstr(chars_ns, sel(c"UTF8String")) as *mut c_char
                        };
                        let chars = if chars_ptr.is_null() {
                            String::new()
                        } else {
                            CStr::from_ptr(chars_ptr).to_string_lossy().into_owned()
                        };
                        if let Ok(mut logs) = event_logs.lock() {
                            if logs.len() >= 16_384 {
                                logs.remove(0);
                            }
                            logs.push(WindowKeyEventLog {
                                kind: if ev_type == NS_EVENT_TYPE_KEY_DOWN {
                                    "keyDown"
                                } else {
                                    "keyUp"
                                },
                                keycode,
                                is_repeat,
                                timestamp_s,
                                chars,
                            });
                        }
                    }
                }
                send_1_id(app, sel(c"sendEvent:"), ev);
            }
            send_0(app, sel(c"updateWindows"));
        };
        pump(0.3, false);

        for &mode in &args.modes {
            for &wpm in &args.wpms {
                if let Ok(mut logs) = event_logs.lock() {
                    logs.clear();
                }

                let tap = match MacOsTap::start(cfg, Box::new(|_| {})) {
                    Ok(t) => Arc::new(t),
                    Err(e) => {
                        eprintln!("Không khởi động được CGEventTap: {e}");
                        std::process::exit(1);
                    }
                };
                tap.set_inject_vk(args.inject_vk);
                tap.add_macro("xonevn", "xone.vn");

                unsafe {
                    let empty = nsstring("");
                    send_1_id(text_view, sel(c"setString:"), empty);
                    send_1_id(window, sel(c"makeKeyAndOrderFront:"), null_mut());
                    send_1_id(window, sel(c"makeFirstResponder:"), text_view);
                    send_1_bool(app, sel(c"activateIgnoringOtherApps:"), true);
                }

                let wait_start = Instant::now();
                while !unsafe { send_0_bool(window, sel(c"isKeyWindow")) } {
                    if wait_start.elapsed() > Duration::from_secs(3) {
                        eprintln!(
                            "KHÔNG THỂ FOCUS ({wpm} WPM): Cửa sổ kiểm thử không nhận được focus sau 3 giây."
                        );
                        std::process::exit(2);
                    }
                    pump(0.05, false);
                }

                let is_key = Arc::new(AtomicBool::new(true));
                let done = Arc::new(AtomicBool::new(false));
                let aborted = Arc::new(AtomicBool::new(false));

                let mut expected = String::new();
                let mut expected_words: Vec<String> = Vec::with_capacity(args.total_words);
                let mut keys: Vec<char> = Vec::with_capacity(args.total_words * 6);
                for i in 0..args.total_words {
                    let item = &CORPUS[i % CORPUS.len()];
                    expected.push_str(item.expected);
                    expected_words.push(item.expected.to_string());
                    keys.extend(item.raw.chars());
                    if i + 1 < args.total_words {
                        let boundary = if item.ends_with_newline { '\n' } else { ' ' };
                        expected.push(boundary);
                        keys.push(boundary);
                    }
                }

                let delay_ms = (60_000u64 / (wpm * 6)).max(10);
                let is_key_w = Arc::clone(&is_key);
                let done_w = Arc::clone(&done);
                let aborted_w = Arc::clone(&aborted);
                let seed = args.seed;

                let started = Instant::now();
                let worker = std::thread::spawn(move || {
                    let mut rng = XorShift64(seed);
                    match mode {
                        TypingMode::Sequential => {
                            for ch in keys {
                                if !is_key_w.load(Ordering::Acquire) {
                                    aborted_w.store(true, Ordering::Release);
                                    done_w.store(true, Ordering::Release);
                                    return;
                                }
                                post_key_edge(ch, true);
                                post_key_edge(ch, false);
                                std::thread::sleep(Duration::from_millis(delay_ms));
                            }
                        }
                        TypingMode::Overlap => {
                            let mut held: Vec<(char, Instant)> = Vec::new();
                            let mut idx = 0usize;
                            let mut next_down = Instant::now();

                            while idx < keys.len() || !held.is_empty() {
                                if !is_key_w.load(Ordering::Acquire) {
                                    for (ch, _) in held.drain(..) {
                                        post_key_edge(ch, false);
                                    }
                                    aborted_w.store(true, Ordering::Release);
                                    done_w.store(true, Ordering::Release);
                                    return;
                                }

                                let now = Instant::now();
                                let mut i = 0usize;
                                while i < held.len() {
                                    if now >= held[i].1 {
                                        let (ch, _) = held.remove(i);
                                        post_key_edge(ch, false);
                                    } else {
                                        i += 1;
                                    }
                                }

                                if idx < keys.len() && now >= next_down {
                                    let ch = keys[idx];
                                    idx += 1;
                                    post_key_edge(ch, true);
                                    let overlap = rng.overlap_ms();
                                    held.push((
                                        ch,
                                        now + Duration::from_millis(delay_ms + overlap),
                                    ));
                                    next_down = now + Duration::from_millis(delay_ms);
                                }

                                std::thread::sleep(Duration::from_millis(2));
                            }
                        }
                    }
                    std::thread::sleep(Duration::from_millis(250));
                    done_w.store(true, Ordering::Release);
                });

                while !done.load(Ordering::Acquire) {
                    let key_now = unsafe { send_0_bool(window, sel(c"isKeyWindow")) };
                    is_key.store(key_now, Ordering::Release);
                    pump(0.02, true);
                }
                let _ = worker.join();
                let elapsed = started.elapsed();

                if aborted.load(Ordering::Acquire) {
                    eprintln!(
                        "DỪNG KHẨN CẤP ({} @ {wpm} WPM): Cửa sổ kiểm thử mất focus, đã dừng ngay để không gõ sang ứng dụng khác.",
                        mode.label()
                    );
                    std::process::exit(2);
                }

                let actual = unsafe {
                    let ns_str = send_0(text_view, sel(c"string"));
                    let ptr = send_cstr(ns_str, sel(c"UTF8String"));
                    if ptr.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(ptr).to_string_lossy().into_owned()
                    }
                };

                let char_mismatch = expected
                    .chars()
                    .zip(actual.chars())
                    .position(|(a, b)| a != b);
                let same_len = expected.chars().count() == actual.chars().count();

                let actual_words: Vec<&str> = actual
                    .split([' ', '\n'])
                    .filter(|s| !s.is_empty())
                    .collect();
                let mut wrong_words = Vec::new();
                for (idx, exp_w) in expected_words.iter().enumerate() {
                    let got_w = actual_words.get(idx).copied().unwrap_or("<THIẾU>");
                    if got_w != exp_w {
                        wrong_words.push((idx + 1, exp_w.as_str(), got_w));
                    }
                }

                let stats = tap.callback_stats();
                println!(
                    "=== KẾT QUẢ {} TỪ | {} | {wpm} WPM | inject_vk={} (0x{:02X}) | seed={} | delay={delay_ms}ms | {:.2}s ===",
                    args.total_words,
                    mode.label(),
                    args.inject_vk,
                    args.inject_vk,
                    args.seed,
                    elapsed.as_secs_f64()
                );
                println!(
                    "Khớp từng ký tự: {}",
                    if char_mismatch.is_none() && same_len {
                        "ĐẠT 100%"
                    } else {
                        "KHÔNG KHỚP"
                    }
                );
                if let Some(pos) = char_mismatch {
                    println!(
                        "Lệch đầu tiên tại ký tự #{pos}: mong đợi={} ký tự, thực tế={} ký tự",
                        expected.chars().count(),
                        actual.chars().count()
                    );
                }
                println!("Từ sai: {}/{}", wrong_words.len(), expected_words.len());
                for (idx, exp_w, got_w) in wrong_words.iter().take(10) {
                    println!("  Từ #{idx}: mong đợi `{exp_w}` != thực tế `{got_w}`");
                }
                if !wrong_words.is_empty() {
                    if let Ok(logs) = event_logs.lock() {
                        println!("Nhật ký sự kiện cửa sổ thử (25 sự kiện đầu tiên):");
                        for ev in logs.iter().take(25) {
                            println!(
                                "  {} vk=0x{:02X} repeat={} t={:.4}s chars={:?}",
                                ev.kind, ev.keycode, ev.is_repeat, ev.timestamp_s, ev.chars
                            );
                        }
                    }
                }
                println!(
                    "callback_stats: count={} median={}ns ({:.2}µs) p99={}ns ({:.2}µs) max={}ns ({:.2}µs)",
                    stats.count,
                    stats.median_ns,
                    stats.median_ns as f64 / 1000.0,
                    stats.p99_ns,
                    stats.p99_ns as f64 / 1000.0,
                    stats.max_ns,
                    stats.max_ns as f64 / 1000.0
                );
            }
        }
    }
}
