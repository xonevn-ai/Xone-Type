//! Chương trình thử cổng W1 (chỉ Windows).
//!
//! ```text
//! cargo run --release -p xone-os-windows --example w1 -- hook  [--secs N]
//! cargo run --release -p xone-os-windows --example w1 -- type  --focus <tiêu đề> --wpm W
//!         (--text "<chuỗi Telex>" | --corpus <số từ>) [--runs R] [--readback select|excel]
//!         [--prefocus ctrl-l]   (ô địa chỉ trình duyệt)
//!         [--strategy delete-first|backspace]  (mặc định: tự chọn theo ô đang có tiêu điểm)
//! cargo run --release -p xone-os-windows --example w1 -- slow  --focus <tiêu đề> --ms N
//! cargo run --release -p xone-os-windows --example w1 -- lock  --focus <tiêu đề> [--manual]
//!         (gõ câu thử → khoá máy (hoặc chờ người dùng khoá/cho ngủ) → mở khoá → gõ lại)
//! ```
//!
//! Không in phím người dùng gõ. Chế độ `type` tự phát phím vào cửa sổ được chọn rồi đọc lại
//! văn bản trong ô qua clipboard (khôi phục clipboard cũ sau đó) để so với kết quả kỳ vọng.

#[cfg(not(windows))]
fn main() {
    eprintln!("Chương trình thử W1 chỉ chạy trên Windows.");
}

#[cfg(windows)]
fn main() {
    win::main();
}

#[cfg(windows)]
mod win {
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{GlobalFree, HWND, LPARAM};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
    };
    use windows_sys::Win32::System::Shutdown::LockWorkStation;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VkKeyScanExW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    use xone_ime_core::EngineConfig;
    use xone_os_windows::hook::{HookNotice, WindowsHook};
    use xone_os_windows::plan::{apply_to_text, Strategy};
    use xone_os_windows::stats::CallbackStats;
    use xone_os_windows::sys::{
        foreground_layout, foreground_window, process_name_of, send_vk, Window,
    };
    use xone_session::{is_boundary_char, Session, SessionAction, SessionEvent};

    const VK_SHIFT: u16 = 0x10;
    const VK_CONTROL: u16 = 0x11;
    const VK_RETURN: u16 = 0x0D;
    const VK_UP: u16 = 0x26;
    const VK_DELETE: u16 = 0x2E;

    pub const SENTENCE: &str = "khas hoawcj nghieengj ddaauf thuowngf hoaf software";

    /// Từ thử (Telex). Có nguyên âm nhiều dấu, `dd`, `uow`, gõ dấu cuối, vài từ tiếng Anh.
    const WORDS: &[&str] = &[
        "khas",
        "hoawcj",
        "nghieengj",
        "ddaauf",
        "thuowngf",
        "hoaf",
        "software",
        "vieetj",
        "nam",
        "xin",
        "chaof",
        "cacs",
        "banj",
        "ddeens",
        "tuwf",
        "nhaf",
        "truwowngf",
        "hocj",
        "nguwowif",
        "ddoongf",
        "thowif",
        "gian",
        "laf",
        "khoong",
        "cos",
        "muoons",
        "ddi",
        "chowi",
        "nhuwng",
        "vaanx",
        "ddeemf",
        "quas",
        "tooi",
        "yeeu",
        "nuwowcs",
        "cuar",
        "muaf",
        "xuaan",
        "naangs",
        "giof",
        "trowif",
        "mats",
        "ddeepj",
        "thuyeenf",
        "khuyar",
        "nghiax",
        "quyeenf",
        "luaatj",
        "baof",
        "nhieeuf",
        "google",
        "email",
        "file",
        "test",
        "ddoocj",
        "laapj",
        "tuwj",
        "dop",
        "phuowng",
        "phaps",
        "hieeur",
        "bieets",
        "kyx",
        "thuaatj",
        "tieengs",
        "cuwowif",
    ];

    fn arg(args: &[String], name: &str) -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1).cloned())
    }

    fn fmt_stats(s: CallbackStats) -> String {
        format!(
            "callback: n={} trung_vi={:.1}µs p99={:.1}µs max={:.1}µs",
            s.count,
            s.median_ns as f64 / 1000.0,
            s.p99_ns as f64 / 1000.0,
            s.max_ns as f64 / 1000.0
        )
    }

    fn start_hook(reinstalls: Arc<AtomicU64>) -> WindowsHook {
        WindowsHook::start(
            EngineConfig::default(),
            Box::new(move |n| match n {
                HookNotice::Reinstalled { ok } => {
                    reinstalls.fetch_add(1, Ordering::AcqRel);
                    eprintln!("[w1] phát hiện hook mất, gắn lại: ok={ok}");
                }
                HookNotice::ToggledEnabled(on) => eprintln!("[w1] bật/tắt tiếng Việt: {on}"),
                HookNotice::OpenEmojiPicker => eprintln!("[w1] mở bảng emoji"),
            }),
        )
        .expect("không gắn được hook")
    }

    // ---------- tìm và đưa cửa sổ lên trước ----------

    struct FindCtx {
        needle: String,
        found: HWND,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp as *mut FindCtx);
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n > 0 {
            let title = String::from_utf16_lossy(&buf[..n as usize]);
            if title.to_lowercase().contains(&ctx.needle) {
                ctx.found = hwnd;
                return 0;
            }
        }
        1
    }

    fn focus_window(needle: &str) -> Window {
        let mut ctx = FindCtx {
            needle: needle.to_lowercase(),
            found: null_mut(),
        };
        unsafe {
            EnumWindows(Some(enum_cb), &mut ctx as *mut FindCtx as LPARAM);
            let h = ctx.found;
            assert!(!h.is_null(), "không thấy cửa sổ có tiêu đề chứa '{needle}'");
            let fg = GetForegroundWindow();
            let fg_tid = GetWindowThreadProcessId(fg, null_mut());
            let me = GetCurrentThreadId();
            AttachThreadInput(me, fg_tid, 1);
            ShowWindow(h, SW_RESTORE);
            BringWindowToTop(h);
            SetForegroundWindow(h);
            AttachThreadInput(me, fg_tid, 0);
            sleep(Duration::from_millis(600));
            assert_eq!(
                GetForegroundWindow(),
                h,
                "không đưa được cửa sổ '{needle}' lên trước"
            );
            Window::from_raw(h)
        }
    }

    // ---------- clipboard ----------

    fn clipboard_text() -> Option<String> {
        unsafe {
            for _ in 0..20 {
                if OpenClipboard(null_mut()) != 0 {
                    break;
                }
                sleep(Duration::from_millis(50));
            }
            let h = GetClipboardData(CF_UNICODETEXT as u32);
            let out = if h.is_null() {
                None
            } else {
                let p = GlobalLock(h) as *const u16;
                let mut len = 0;
                while *p.add(len) != 0 {
                    len += 1;
                }
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                GlobalUnlock(h);
                Some(s)
            };
            CloseClipboard();
            out
        }
    }

    fn set_clipboard_text(text: &str) {
        unsafe {
            if OpenClipboard(null_mut()) == 0 {
                return;
            }
            EmptyClipboard();
            let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let h = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
            if !h.is_null() {
                let p = GlobalLock(h) as *mut u16;
                std::ptr::copy_nonoverlapping(units.as_ptr(), p, units.len());
                GlobalUnlock(h);
                if SetClipboardData(CF_UNICODETEXT as u32, h).is_null() {
                    GlobalFree(h);
                }
            }
            CloseClipboard();
        }
    }

    // ---------- bộ phát phím ----------

    fn tap(vk: u16, hold: Duration) {
        send_vk(vk, false, 0);
        sleep(hold);
        send_vk(vk, true, 0);
    }

    fn chord(modifier: u16, vk: u16) {
        send_vk(modifier, false, 0);
        sleep(Duration::from_millis(30));
        tap(vk, Duration::from_millis(30));
        sleep(Duration::from_millis(30));
        send_vk(modifier, true, 0);
        sleep(Duration::from_millis(150));
    }

    /// Phát phím. Trước MỖI phím kiểm cửa sổ đang dùng vẫn là `target`; khác thì dừng ngay và
    /// trả về tên tiến trình đã chiếm tiêu điểm, để phím thử không lạc sang cửa sổ khác.
    fn type_text(text: &str, wpm: u32, target: Window) -> Result<(), String> {
        let per_char = Duration::from_millis(60_000 / (wpm as u64 * 5));
        let hold = per_char / 3;
        let hkl = foreground_layout();
        for (i, ch) in text.chars().enumerate() {
            let fg = foreground_window();
            if fg != target {
                return Err(format!(
                    "mất tiêu điểm ở ký tự #{i}, cửa sổ đang dùng thuộc '{}'",
                    process_name_of(fg)
                ));
            }
            let code = unsafe { VkKeyScanExW(ch as u16, hkl.raw()) };
            assert!(code != -1, "bố cục hiện tại không gõ được ký tự thử");
            let vk = (code as u16) & 0xFF;
            let shift = (code as u16 >> 8) & 1 != 0;
            let t0 = Instant::now();
            if shift {
                send_vk(VK_SHIFT, false, 0);
            }
            tap(vk, hold);
            if shift {
                send_vk(VK_SHIFT, true, 0);
            }
            let spent = t0.elapsed();
            if spent < per_char {
                sleep(per_char - spent);
            }
        }
        Ok(())
    }

    /// Kết quả kỳ vọng: chạy cùng `Session` trên cùng chuỗi phím, áp lệnh lên văn bản giả lập.
    fn expected_for(input: &str, app_id: &str) -> String {
        let mut s = Session::new(EngineConfig::default());
        s.handle(SessionEvent::FocusChanged {
            app_id: app_id.to_string(),
        });
        let mut out = String::new();
        for ch in input.chars() {
            let ev = if is_boundary_char(ch) {
                SessionEvent::Boundary(ch)
            } else {
                SessionEvent::Char(ch)
            };
            match s.handle(ev) {
                SessionAction::Replace {
                    delete,
                    insert,
                    consume,
                } => {
                    apply_to_text(&mut out, delete, &insert);
                    if !consume {
                        out.push(ch);
                    }
                }
                _ => out.push(ch),
            }
        }
        out
    }

    fn corpus(words: usize, seed: u64) -> String {
        let mut x = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut out = Vec::with_capacity(words);
        out.push(SENTENCE.to_string());
        let mut count = SENTENCE.split(' ').count();
        while count < words {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            out.push(WORDS[(x >> 33) as usize % WORDS.len()].to_string());
            count += 1;
        }
        out.join(" ")
    }

    fn readback(mode: &str) -> String {
        match mode {
            "excel" => {
                tap(VK_RETURN, Duration::from_millis(30));
                sleep(Duration::from_millis(300));
                tap(VK_UP, Duration::from_millis(30));
                sleep(Duration::from_millis(300));
                chord(VK_CONTROL, b'C' as u16);
            }
            _ => {
                chord(VK_CONTROL, b'A' as u16);
                chord(VK_CONTROL, b'C' as u16);
            }
        }
        sleep(Duration::from_millis(400));
        clipboard_text().unwrap_or_default()
    }

    fn clear_field(mode: &str) {
        chord(VK_CONTROL, b'A' as u16);
        tap(VK_DELETE, Duration::from_millis(30));
        if mode == "excel" {
            // Ctrl+A rồi Delete xoá cả trang; trở về ô A1.
            chord(VK_CONTROL, 0x24);
        }
        sleep(Duration::from_millis(300));
    }

    fn normalize(s: &str) -> String {
        s.replace("\r\n", "\n")
            .trim_end_matches(['\n', '\r'])
            .to_string()
    }

    fn cmd_type(args: &[String]) {
        let focus = arg(args, "--focus").expect("cần --focus");
        let wpm: u32 = arg(args, "--wpm")
            .and_then(|v| v.parse().ok())
            .unwrap_or(120);
        let runs: u32 = arg(args, "--runs")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        let mode = arg(args, "--readback").unwrap_or_else(|| "select".into());

        let reinstalls = Arc::new(AtomicU64::new(0));
        let hook = start_hook(Arc::clone(&reinstalls));
        match arg(args, "--strategy").as_deref() {
            Some("delete-first") => hook.set_strategy(Some(Strategy::DeleteSuggestionFirst)),
            Some("backspace") => hook.set_strategy(Some(Strategy::BackspaceThenInsert)),
            _ => {}
        }
        let hwnd = focus_window(&focus);
        let app_id = process_name_of(hwnd);
        let saved_clip = clipboard_text();
        let mut fails = 0;

        for run in 1..=runs {
            let input = match arg(args, "--corpus") {
                Some(n) => corpus(n.parse().unwrap_or(250), run as u64),
                None => arg(args, "--text").unwrap_or_else(|| SENTENCE.to_string()),
            };
            let expected = expected_for(&input, &app_id);
            if foreground_window() != hwnd {
                focus_window(&focus);
            }
            if arg(args, "--prefocus").as_deref() == Some("ctrl-l") {
                chord(VK_CONTROL, b'L' as u16);
            }
            clear_field(&mode);
            hook.reset_stats();
            let t0 = Instant::now();
            if let Err(why) = type_text(&input, wpm, hwnd) {
                println!("[w1] lượt={run}/{runs} BỊ GIÁN ĐOẠN: {why}. Dừng, không tính lượt này.");
                break;
            }
            let secs = t0.elapsed().as_secs_f64();
            let stats = hook.callback_stats();
            let inject = hook.inject_stats();
            sleep(Duration::from_millis(500));
            let actual = normalize(&readback(&mode));
            let ok = actual == expected;
            if !ok {
                fails += 1;
            }
            let words = input.split(' ').count();
            println!(
                "[w1] app={app_id} wpm={wpm} lượt={run}/{runs} từ={words} giây={secs:.1} khớp={}",
                if ok { "ĐẠT" } else { "SAI" }
            );
            println!("[w1] {}", fmt_stats(stats));
            println!("[w1] luồng chèn, mỗi SendInput: {}", fmt_stats(inject));
            if words <= 20 || !ok {
                println!("[w1] hiện ra : {actual}");
                println!("[w1] kỳ vọng : {expected}");
            }
            if !ok {
                let a: Vec<&str> = actual.split(' ').collect();
                let e: Vec<&str> = expected.split(' ').collect();
                let mut shown = 0;
                for (i, (x, y)) in a.iter().zip(e.iter()).enumerate() {
                    if x != y && shown < 10 {
                        println!("[w1]   từ #{i}: hiện '{x}' / kỳ vọng '{y}'");
                        shown += 1;
                    }
                }
                if a.len() != e.len() {
                    println!("[w1]   số từ: hiện {} / kỳ vọng {}", a.len(), e.len());
                }
            }
        }
        let (sent, seen) = hook.probe_counts();
        println!(
            "[w1] tổng lượt sai={fails} gắn_lại_hook={} dò={sent}/{seen}",
            reinstalls.load(Ordering::Acquire)
        );
        if let Some(t) = saved_clip {
            set_clipboard_text(&t);
        }
        drop(hook);
    }

    fn cmd_hook(args: &[String]) {
        let secs: u64 = arg(args, "--secs")
            .and_then(|v| v.parse().ok())
            .unwrap_or(60);
        let reinstalls = Arc::new(AtomicU64::new(0));
        let hook = start_hook(Arc::clone(&reinstalls));
        println!("[w1] hook đang chạy {secs} giây (Telex). Ctrl+C để dừng sớm.");
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(secs) {
            sleep(Duration::from_secs(10));
            let (sent, seen) = hook.probe_counts();
            println!(
                "[w1] t={:>4}s {} gắn_lại={} dò={sent}/{seen}",
                t0.elapsed().as_secs(),
                fmt_stats(hook.callback_stats()),
                hook.reinstall_count()
            );
        }
    }

    fn cmd_slow(args: &[String]) {
        let focus = arg(args, "--focus").expect("cần --focus");
        let ms: u32 = arg(args, "--ms")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1500);
        let reinstalls = Arc::new(AtomicU64::new(0));
        let hook = start_hook(Arc::clone(&reinstalls));
        let hwnd = focus_window(&focus);
        let app_id = process_name_of(hwnd);
        clear_field("select");
        sleep(Duration::from_millis(2500));
        println!("[w1] callback phím kế tiếp sẽ ngủ {ms} ms");
        hook.fault_sleep_next_key(ms);
        let t0 = Instant::now();
        type_text("a", 60, hwnd).expect("mất tiêu điểm");
        println!("[w1] phím chậm xong sau {} ms", t0.elapsed().as_millis());
        // Ngay sau đó: hook còn nhận phím không?
        type_text(" khas", 120, hwnd).expect("mất tiêu điểm");
        sleep(Duration::from_millis(300));
        let right_after = normalize(&readback("select"));
        println!("[w1] ngay sau callback chậm, ô hiện: {right_after}");
        // Chờ lượt dò phát hiện và gắn lại.
        let wait0 = Instant::now();
        while reinstalls.load(Ordering::Acquire) == 0 && wait0.elapsed() < Duration::from_secs(8) {
            sleep(Duration::from_millis(100));
        }
        println!(
            "[w1] gắn lại sau {} ms (số lần gắn lại={})",
            wait0.elapsed().as_millis(),
            reinstalls.load(Ordering::Acquire)
        );
        clear_field("select");
        type_text(SENTENCE, 120, hwnd).expect("mất tiêu điểm");
        sleep(Duration::from_millis(300));
        let after = normalize(&readback("select"));
        println!("[w1] sau khi gắn lại, ô hiện: {after}");
        println!(
            "[w1] kỳ vọng            : {}",
            expected_for(SENTENCE, &app_id)
        );
    }

    /// Chuỗi gõ câu thử + đọc lại + so với kỳ vọng, trả về (khớp, chữ hiện ra).
    fn sentence_round(target: Window, app_id: &str) -> (bool, String) {
        clear_field("select");
        if let Err(why) = type_text(SENTENCE, 120, target) {
            return (false, format!("BỊ GIÁN ĐOẠN: {why}"));
        }
        sleep(Duration::from_millis(400));
        let actual = normalize(&readback("select"));
        (actual == expected_for(SENTENCE, app_id), actual)
    }

    fn cmd_lock(args: &[String]) {
        let focus = arg(args, "--focus").expect("cần --focus");
        let manual = args.iter().any(|a| a == "--manual");
        let hook = start_hook(Arc::new(AtomicU64::new(0)));
        let target = focus_window(&focus);
        let app_id = process_name_of(target);
        let (ok, text) = sentence_round(target, &app_id);
        println!("[w1] trước khi khoá: khớp={ok} ô hiện: {text}");
        let before = hook.probe_counts();
        if manual {
            println!("[w1] chờ máy bị khoá (khoá tay, cho ngủ, hoặc tự khoá) trong 30 phút…");
        } else {
            println!("[w1] khoá máy bằng LockWorkStation");
            unsafe { LockWorkStation() };
        }
        // Khi khoá, cửa sổ đang dùng không đọc được (rỗng) vì màn hình khoá ở desktop an toàn.
        let t0 = Instant::now();
        while !foreground_window().is_null() && t0.elapsed() < Duration::from_secs(1800) {
            sleep(Duration::from_millis(500));
        }
        let locked_at = Instant::now();
        println!("[w1] đã khoá; chờ mở khoá…");
        let mut stable = 0;
        while stable < 6 && locked_at.elapsed() < Duration::from_secs(3600) {
            sleep(Duration::from_millis(500));
            stable = if foreground_window().is_null() {
                0
            } else {
                stable + 1
            };
        }
        let during = hook.probe_counts();
        println!(
            "[w1] mở khoá sau {} s. Lượt dò trước khoá gửi/thấy={:?}, sau mở khoá={:?}, gắn lại={}",
            locked_at.elapsed().as_secs(),
            before,
            during,
            hook.reinstall_count()
        );
        // Chờ thêm 2 lượt dò để cơ chế gắn lại (nếu cần) chạy xong.
        sleep(Duration::from_millis(2 * 2_000 + 500));
        println!(
            "[w1] sau 2 lượt dò: gửi/thấy={:?}, gắn lại={}",
            hook.probe_counts(),
            hook.reinstall_count()
        );
        let target = focus_window(&focus);
        let (ok, text) = sentence_round(target, &app_id);
        println!("[w1] sau khi mở khoá: khớp={ok} ô hiện: {text}");
        println!("[w1] {}", fmt_stats(hook.callback_stats()));
    }

    pub fn main() {
        // Giữ màn hình sáng trong lúc thử: phím do SendInput phát không làm mới bộ đếm rảnh, máy
        // tự tắt màn hình rồi khoá giữa chừng (đo được ngày 19/12). Chỉ có hiệu lực khi tiến
        // trình còn chạy; không đổi cài đặt nguồn của máy.
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
        }
        let args: Vec<String> = std::env::args().collect();
        match args.get(1).map(String::as_str) {
            Some("hook") => cmd_hook(&args),
            Some("type") => cmd_type(&args),
            Some("slow") => cmd_slow(&args),
            Some("lock") => cmd_lock(&args),
            _ => eprintln!("dùng: w1 hook|type|slow … (xem đầu tệp)"),
        }
    }
}
