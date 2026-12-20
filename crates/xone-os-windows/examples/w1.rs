//! Chương trình thử cổng W1 (chỉ Windows).
//!
//! ```text
//! cargo run --release -p xone-os-windows --example w1 -- hook  [--secs N]
//! cargo run --release -p xone-os-windows --example w1 -- type  --focus <tiêu đề> --wpm W
//!         (--text "<chuỗi Telex>" | --corpus <số từ>) [--runs R] [--readback select|excel]
//!         [--prefocus ctrl-l]   (ô địa chỉ trình duyệt)
//!         [--strategy placeholder|backspace]  (mặc định: tự chọn theo ứng dụng)
//!         [--no-hook]  (chỉ phát phím + đọc lại; agent XONE đang chạy làm phần gõ)
//!         [--expect "<chữ kỳ vọng>"] [--prefocus ctrl-shift|tab|f5|ctrl-l]
//! cargo run --release -p xone-os-windows --example w1 -- slow  --focus <tiêu đề> (--ms N | --unhook)
//! cargo run --release -p xone-os-windows --example w1 -- stress --focus <tiêu đề>   (A3)
//! cargo run --release -p xone-os-windows --example w1 -- mousegen --secs 20          (A4)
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
    use windows_sys::Win32::Foundation::FILETIME;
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
    use windows_sys::Win32::System::Threading::{
        AttachThreadInput, GetCurrentProcess, GetCurrentThreadId, GetProcessTimes,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, VkKeyScanExW, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE,
        MOUSEINPUT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    use xone_ime_core::EngineConfig;
    use xone_os_windows::hook::{HookNotice, HookOptions, WindowsHook, PROFILE_PARTS};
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
    const VK_F5: u16 = 0x74;
    const VK_LEFT: u16 = 0x25;
    const VK_RIGHT: u16 = 0x27;
    const VK_TAB: u16 = 0x09;
    const VK_END: u16 = 0x23;
    const VK_MENU: u16 = 0x12;
    const VK_LWIN: u16 = 0x5B;
    const VK_ESCAPE: u16 = 0x1B;
    const PLACEHOLDER_CHAR: char = '\u{202F}';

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
        start_hook_with(reinstalls, HookOptions::default())
    }

    fn start_hook_with(reinstalls: Arc<AtomicU64>, options: HookOptions) -> WindowsHook {
        WindowsHook::start_with(
            EngineConfig::default(),
            options,
            Box::new(move |n| match n {
                HookNotice::Reinstalled { ok } => {
                    reinstalls.fetch_add(1, Ordering::AcqRel);
                    eprintln!("[w1] phát hiện hook mất, gắn lại: ok={ok}");
                }
                HookNotice::ToggledEnabled(on) => eprintln!("[w1] bật/tắt tiếng Việt: {on}"),
                HookNotice::OpenEmojiPicker => eprintln!("[w1] mở bảng emoji"),
                HookNotice::PasswordField(on) => eprintln!("[w1] ô mật khẩu: {on}"),
                HookNotice::ExternalImeChanged(on) => {
                    eprintln!("[w1] bộ gõ khác của Windows đang bật, XONE tạm dừng: {on}")
                }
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

    fn window_title(w: Window) -> String {
        let mut buf = [0u16; 512];
        let n = unsafe { GetWindowTextW(w.raw(), buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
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
        // `{LEFT}`/`{RIGHT}`: phím mũi tên (thử xoá bộ đệm khi di chuyển con trỏ).
        let text = text
            .replace("{LEFT}", "\u{E001}")
            .replace("{RIGHT}", "\u{E002}");
        for (i, ch) in text.chars().enumerate() {
            let fg = foreground_window();
            if fg != target {
                return Err(format!(
                    "mất tiêu điểm ở ký tự #{i}, cửa sổ đang dùng thuộc '{}'",
                    process_name_of(fg)
                ));
            }
            if let Some(vk) = match ch {
                '\u{E001}' => Some(VK_LEFT),
                '\u{E002}' => Some(VK_RIGHT),
                _ => None,
            } {
                tap(vk, hold);
                sleep(per_char);
                continue;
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

    const CLIP_SENTINEL: &str = "<w1: chưa chép>";

    /// Đọc lại ô qua clipboard. Đặt giá trị đánh dấu trước; nếu sau khi chép vẫn là giá trị đó
    /// thì phép chép không chạy (ví dụ thanh menu đang mở) và báo rõ, không đọc nhầm clipboard cũ.
    fn readback(mode: &str) -> String {
        set_clipboard_text(CLIP_SENTINEL);
        match mode {
            "excel-ac" | "excel" => {
                if mode == "excel-ac" {
                    // Bỏ phần AutoComplete của Excel đang bôi chọn sau con trỏ (nếu có).
                    tap(VK_DELETE, Duration::from_millis(30));
                    sleep(Duration::from_millis(200));
                }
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
        let text = match clipboard_text() {
            Some(t) if t == CLIP_SENTINEL => return "<KHÔNG CHÉP ĐƯỢC TỪ Ô>".to_string(),
            Some(t) => t,
            None => String::new(),
        };
        if mode == "console" {
            // Bỏ vùng chọn, lấy phần sau dấu nhắc '>' ở dòng cuối có chữ.
            tap(VK_ESCAPE, Duration::from_millis(30));
            let last = text
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("");
            return last
                .rsplit_once('>')
                .map(|(_, r)| r)
                .unwrap_or(last)
                .trim_end()
                .to_string();
        }
        text
    }

    fn clear_field(mode: &str) {
        if mode == "console" {
            // Esc xoá dòng lệnh đang gõ trong cmd/PowerShell. Không bao giờ bấm Enter.
            tap(VK_ESCAPE, Duration::from_millis(30));
            sleep(Duration::from_millis(300));
            return;
        }
        chord(VK_CONTROL, b'A' as u16);
        tap(VK_DELETE, Duration::from_millis(30));
        if mode.starts_with("excel") {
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
        // --no-hook: chỉ phát phím và đọc lại, để một agent XONE đang chạy làm phần gõ.
        let hook = if args.iter().any(|a| a == "--no-hook") {
            None
        } else {
            Some(start_hook(Arc::clone(&reinstalls)))
        };
        if let Some(h) = &hook {
            match arg(args, "--strategy").as_deref() {
                Some("placeholder") => h.set_strategy(Some(Strategy::PlaceholderThenBackspace)),
                Some("backspace") => h.set_strategy(Some(Strategy::BackspaceThenInsert)),
                _ => {}
            }
        }
        let profile = args.iter().any(|a| a == "--profile");
        if let Some(h) = &hook {
            h.set_profiling(profile);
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
            let mut expected = expected_for(&input, &app_id);
            if let Some(e) = arg(args, "--expect") {
                expected = e;
            }
            if let Some(around) = arg(args, "--around") {
                let (left, right) = around.split_once('|').expect("--around \"TRÁI|PHẢI\"");
                expected = format!("{left}{expected}{right}");
            }
            if foreground_window() != hwnd {
                focus_window(&focus);
            }
            match arg(args, "--prefocus").as_deref() {
                Some("ctrl-l") => chord(VK_CONTROL, b'L' as u16),
                Some("ctrl-shift") => {
                    // Nhấn rồi thả Ctrl+Shift, không phím nào xen vào: đổi Việt/Anh.
                    send_vk(VK_CONTROL, false, 0);
                    sleep(Duration::from_millis(30));
                    send_vk(VK_SHIFT, false, 0);
                    sleep(Duration::from_millis(30));
                    send_vk(VK_SHIFT, true, 0);
                    sleep(Duration::from_millis(30));
                    send_vk(VK_CONTROL, true, 0);
                    sleep(Duration::from_millis(300));
                }
                Some("ctrl-shift-a") => {
                    // Ctrl+Shift có phím khác xen vào: KHÔNG được đổi Việt/Anh.
                    send_vk(VK_CONTROL, false, 0);
                    sleep(Duration::from_millis(30));
                    send_vk(VK_SHIFT, false, 0);
                    sleep(Duration::from_millis(30));
                    tap(b'A' as u16, Duration::from_millis(30));
                    send_vk(VK_SHIFT, true, 0);
                    sleep(Duration::from_millis(30));
                    send_vk(VK_CONTROL, true, 0);
                    sleep(Duration::from_millis(300));
                }
                Some("tab") => {
                    tap(VK_TAB, Duration::from_millis(30));
                    sleep(Duration::from_millis(300));
                }
                Some("f5") => {
                    // Tải lại trang: trang tự đặt văn bản có sẵn, con trỏ, rồi đổi tiêu đề. Chờ
                    // tiêu đề đổi để không gõ khi trang còn đang tải.
                    let before = window_title(hwnd);
                    tap(VK_F5, Duration::from_millis(30));
                    let t = Instant::now();
                    while window_title(hwnd) == before && t.elapsed() < Duration::from_secs(10) {
                        sleep(Duration::from_millis(50));
                    }
                    assert_ne!(window_title(hwnd), before, "trang không tải lại trong 10 s");
                    sleep(Duration::from_millis(400));
                }
                _ => {}
            }
            if let Some(seed) = arg(args, "--excel-seed") {
                clear_field("excel");
                set_clipboard_text(&seed);
                chord(VK_CONTROL, b'V' as u16);
                sleep(Duration::from_millis(300));
                tap(VK_RETURN, Duration::from_millis(30));
                sleep(Duration::from_millis(300));
            } else if !args.iter().any(|a| a == "--no-clear") {
                clear_field(&mode);
            }
            if let Some(h) = &hook {
                h.reset_stats();
            }
            let t0 = Instant::now();
            if let Err(why) = type_text(&input, wpm, hwnd) {
                println!("[w1] lượt={run}/{runs} BỊ GIÁN ĐOẠN: {why}. Dừng, không tính lượt này.");
                break;
            }
            let secs = t0.elapsed().as_secs_f64();
            let stats = hook
                .as_ref()
                .map(|h| h.callback_stats())
                .unwrap_or_default();
            let inject = hook.as_ref().map(|h| h.inject_stats()).unwrap_or_default();
            sleep(Duration::from_millis(500));
            let actual = normalize(&readback(&mode));
            // So từng mã ký tự (so chuỗi Rust là so từng code point) và đếm riêng U+202F.
            let ok = actual == expected;
            let stray = actual.chars().filter(|&c| c == PLACEHOLDER_CHAR).count();
            if stray > 0 {
                println!("[w1] CÒN SÓT {stray} ký tự U+202F trong ô!");
            }
            if !ok {
                let pos = actual
                    .chars()
                    .zip(expected.chars())
                    .position(|(a, e)| a != e)
                    .unwrap_or(actual.chars().count().min(expected.chars().count()));
                let a: Vec<String> = actual
                    .chars()
                    .skip(pos)
                    .take(6)
                    .map(|c| format!("U+{:04X}", c as u32))
                    .collect();
                let e: Vec<String> = expected
                    .chars()
                    .skip(pos)
                    .take(6)
                    .map(|c| format!("U+{:04X}", c as u32))
                    .collect();
                println!("[w1] lệch từ ký tự #{pos}: hiện {a:?} / kỳ vọng {e:?}");
            }
            if !ok {
                fails += 1;
            }
            let words = input.split(' ').count();
            println!(
                "[w1] app={app_id} wpm={wpm} lượt={run}/{runs} từ={words} giây={secs:.1} khớp={}",
                if ok { "ĐẠT" } else { "SAI" }
            );
            println!(
                "[w1] cổng: phím_đi_thẳng_do_sự_cố={} nét_còn_chờ={}",
                hook.as_ref().map_or(0, |h| h.bypass_count()),
                hook.as_ref().map_or(0, |h| h.outstanding())
            );
            println!("[w1] {}", fmt_stats(stats));
            println!("[w1] luồng chèn, mỗi SendInput: {}", fmt_stats(inject));
            if profile {
                for (name, st) in PROFILE_PARTS
                    .iter()
                    .zip(hook.as_ref().map(|h| h.profile_stats()).unwrap_or_default())
                {
                    println!("[w1]   phần '{name}': {}", fmt_stats(st));
                }
            }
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
        let (sent, seen) = hook.as_ref().map_or((0, 0), |h| h.probe_counts());
        println!(
            "[w1] tổng lượt sai={fails} gắn_lại_hook={} dò={sent}/{seen}",
            reinstalls.load(Ordering::Acquire)
        );
        if let Some(t) = saved_clip {
            set_clipboard_text(&t);
        }
        drop(hook);
    }

    /// Tổng thời gian CPU (người dùng + nhân) của tiến trình này, tính bằng 100 ns.
    fn process_cpu_100ns() -> u64 {
        let z = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut c, mut e, mut k, mut u) = (z, z, z, z);
        unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
        let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        f(k) + f(u)
    }

    fn cmd_hook(args: &[String]) {
        let secs: u64 = arg(args, "--secs")
            .and_then(|v| v.parse().ok())
            .unwrap_or(60);
        let options = HookOptions {
            mouse_hook: !args.iter().any(|a| a == "--no-mouse-hook"),
        };
        let reinstalls = Arc::new(AtomicU64::new(0));
        let hook = start_hook_with(Arc::clone(&reinstalls), options);
        println!(
            "[w1] hook đang chạy {secs} giây (Telex, hook chuột={}). Ctrl+C để dừng sớm.",
            options.mouse_hook
        );
        let cpu0 = process_cpu_100ns();
        let wall0 = Instant::now();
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
        let cpu = (process_cpu_100ns() - cpu0) as f64 / 1e7;
        let wall = wall0.elapsed().as_secs_f64();
        println!(
            "[w1] CPU tiến trình: {cpu:.3} s trong {wall:.1} s = {:.3}% một lõi",
            cpu / wall * 100.0
        );
    }

    /// Rê chuột liên tục (bước nhỏ theo vòng tròn) trong `--secs` giây, mỗi 4 ms một bước.
    fn cmd_mousegen(args: &[String]) {
        let secs: u64 = arg(args, "--secs")
            .and_then(|v| v.parse().ok())
            .unwrap_or(20);
        let t0 = Instant::now();
        let mut i = 0i32;
        let mut moves = 0u64;
        while t0.elapsed() < Duration::from_secs(secs) {
            let (dx, dy) = [(3, 0), (0, 3), (-3, 0), (0, -3)][((i / 10) % 4) as usize];
            i += 1;
            let input = [INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx,
                        dy,
                        mouseData: 0,
                        dwFlags: MOUSEEVENTF_MOVE,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            }];
            unsafe { SendInput(1, input.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
            moves += 1;
            sleep(Duration::from_millis(4));
        }
        println!("[w1] đã rê chuột {moves} bước trong {secs} s");
    }

    fn key_down(vk: u16) -> bool {
        (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0
    }

    /// Gõ thật nhanh (không chờ giữa các phím) để rơi vào lúc còn lô chờ.
    fn burst(text: &str) {
        let hkl = foreground_layout();
        for ch in text.chars() {
            let code = unsafe { VkKeyScanExW(ch as u16, hkl.raw()) };
            let vk = (code as u16) & 0xFF;
            send_vk(vk, false, 0);
            send_vk(vk, true, 0);
        }
    }

    fn cmd_stress(args: &[String]) {
        let focus = arg(args, "--focus").expect("cần --focus");
        let reinstalls = Arc::new(AtomicU64::new(0));
        let hook = start_hook(Arc::clone(&reinstalls));
        let target = focus_window(&focus);
        let saved_clip = clipboard_text();
        let mods = [
            (VK_SHIFT, "Shift"),
            (VK_CONTROL, "Ctrl"),
            (VK_MENU, "Alt"),
            (VK_LWIN, "Win"),
        ];

        // 1. Giữ phím bổ trợ đúng lúc còn lô chờ. `--mods alt,shift` chọn ca và thứ tự.
        let chosen: Vec<(u16, &str)> = match arg(args, "--mods") {
            Some(list) => list
                .split(',')
                .filter_map(|n| {
                    mods.iter()
                        .find(|(_, m)| m.eq_ignore_ascii_case(n.trim()))
                        .copied()
                })
                .collect(),
            None => mods.to_vec(),
        };
        for (vk, name) in chosen {
            focus_window(&focus);
            clear_field("select");
            burst("ddaau");
            // 'f' sinh lô chèn; phím bổ trợ đi NGAY sau, khi lô còn chờ (trừ khi có --mod-delay).
            burst("f");
            if let Some(ms) = arg(args, "--mod-delay").and_then(|v| v.parse().ok()) {
                sleep(Duration::from_millis(ms));
            }
            send_vk(vk, false, 0);
            if vk == VK_LWIN {
                // Ctrl xen vào để thả Win không mở menu Start.
                send_vk(VK_CONTROL, false, 0);
                send_vk(VK_CONTROL, true, 0);
            }
            sleep(Duration::from_millis(5));
            send_vk(vk, true, 0);
            sleep(Duration::from_millis(400));
            if vk == VK_MENU {
                // Alt đơn bật thanh menu trong Notepad: tắt đi.
                tap(VK_ESCAPE, Duration::from_millis(20));
            }
            let stuck: Vec<&str> = [
                (VK_SHIFT, "Shift"),
                (VK_CONTROL, "Ctrl"),
                (VK_MENU, "Alt"),
                (VK_LWIN, "LWin"),
                (0x5C, "RWin"),
                (b'F' as u16, "F"),
            ]
            .iter()
            .filter(|(v, _)| key_down(*v))
            .map(|(_, n)| *n)
            .collect();
            let text = normalize(&readback("select"));
            println!(
                "[w1] A3 giữ {name} khi còn lô chờ: kẹt={stuck:?} hàng_đợi_còn={} ô hiện: {text}",
                hook.outstanding()
            );
        }

        if args.iter().any(|x| x == "--mods-only") {
            if let Some(t) = saved_clip {
                set_clipboard_text(&t);
            }
            return;
        }

        // 2. Ctrl+C / Ctrl+V ngay sau từ có dấu.
        focus_window(&focus);
        clear_field("select");
        burst("ddaauf");
        chord_fast(VK_CONTROL, b'A' as u16);
        chord_fast(VK_CONTROL, b'C' as u16);
        sleep(Duration::from_millis(300));
        let copied = clipboard_text().unwrap_or_default();
        tap(VK_END, Duration::from_millis(20));
        burst("ddi");
        chord_fast(VK_CONTROL, b'V' as u16);
        sleep(Duration::from_millis(400));
        let text = normalize(&readback("select"));
        println!("[w1] A3 Ctrl+C ngay sau 'ddaauf': clipboard='{copied}' (kỳ vọng 'đầu')");
        println!("[w1] A3 gõ 'ddi' rồi Ctrl+V ngay: ô hiện '{text}' (kỳ vọng 'đầuđiđầu')");

        // 3. Alt+Tab ngay sau từ có dấu.
        clear_field("select");
        burst("ddaauf");
        chord_fast(VK_MENU, VK_TAB);
        sleep(Duration::from_millis(600));
        let away = foreground_window() != target;
        println!(
            "[w1] A3 Alt+Tab ngay sau 'ddaauf': đã chuyển cửa sổ={away} (sang '{}')",
            process_name_of(foreground_window())
        );
        focus_window(&focus);
        let text = normalize(&readback("select"));
        println!("[w1] A3   ô đích hiện '{text}' (kỳ vọng 'đầu')");

        // 4. Win+D ngay sau từ có dấu.
        clear_field("select");
        burst("ddaauf");
        chord_fast(VK_LWIN, b'D' as u16);
        sleep(Duration::from_millis(900));
        let desk = process_name_of(foreground_window());
        println!("[w1] A3 Win+D ngay sau 'ddaauf': cửa sổ trước mặt thuộc '{desk}' (kỳ vọng explorer.exe)");
        chord_fast(VK_LWIN, b'D' as u16);
        sleep(Duration::from_millis(900));
        focus_window(&focus);
        let text = normalize(&readback("select"));
        println!("[w1] A3   ô đích hiện '{text}' (kỳ vọng 'đầu')");

        // 5. SendInput nhận thiếu nét.
        clear_field("select");
        hook.fault_short_send_next(1);
        burst("ddaauf");
        sleep(Duration::from_millis(300));
        let out_after = hook.outstanding();
        let bypass_before = hook.bypass_count();
        burst(" xin");
        sleep(Duration::from_millis(1_300));
        burst(" ddi");
        sleep(Duration::from_millis(400));
        let text = normalize(&readback("select"));
        println!(
            "[w1] A3 SendInput nhận thiếu: hàng_đợi_còn={out_after} phím_đi_thẳng={} ô hiện '{text}'",
            hook.bypass_count() - bypass_before
        );

        // 6. Luồng chèn kẹt 400 ms.
        clear_field("select");
        hook.fault_injector_sleep_next(400);
        let bypass_before = hook.bypass_count();
        let t = Instant::now();
        burst("ddaauf");
        sleep(Duration::from_millis(250));
        burst(" xin");
        let burst_ms = t.elapsed().as_millis();
        sleep(Duration::from_millis(1_300));
        burst(" ddi");
        sleep(Duration::from_millis(400));
        let text = normalize(&readback("select"));
        println!(
            "[w1] A3 luồng chèn kẹt 400 ms: phím_đi_thẳng={} (gõ xong sau {burst_ms} ms) hàng_đợi_còn={} ô hiện '{text}'",
            hook.bypass_count() - bypass_before,
            hook.outstanding()
        );

        // 7. Giữ phím 'd' cho lặp 5 giây (30 lần/giây như lặp phím của Windows).
        clear_field("select");
        let t = Instant::now();
        let mut repeats = 0;
        while t.elapsed() < Duration::from_secs(5) {
            send_vk(b'D' as u16, false, 0);
            repeats += 1;
            sleep(Duration::from_millis(33));
        }
        send_vk(b'D' as u16, true, 0);
        let max_q = hook.outstanding();
        sleep(Duration::from_millis(300));
        let q_after = hook.outstanding();
        let a = normalize(&readback("select"));
        sleep(Duration::from_millis(1_000));
        let b = normalize(&readback("select"));
        println!(
            "[w1] A3 giữ 'd' 5 s ({repeats} lần lặp): hàng_đợi lúc thả={max_q}, sau 300 ms={q_after}, d_kẹt={}, độ dài ô {} → {} sau 1 s",
            key_down(b'D' as u16),
            a.chars().count(),
            b.chars().count()
        );

        if let Some(t) = saved_clip {
            set_clipboard_text(&t);
        }
        let _ = target;
    }

    /// Tổ hợp phím không chờ giữa các nét (để rơi vào lúc còn lô chờ).
    fn chord_fast(modifier: u16, vk: u16) {
        send_vk(modifier, false, 0);
        send_vk(vk, false, 0);
        send_vk(vk, true, 0);
        send_vk(modifier, true, 0);
        sleep(Duration::from_millis(150));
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
        if args.iter().any(|x| x == "--unhook") {
            println!("[w1] giả lập Windows lặng lẽ gỡ hook bàn phím");
            hook.fault_silent_unhook();
            sleep(Duration::from_millis(300));
        } else {
            println!("[w1] callback phím kế tiếp sẽ ngủ {ms} ms");
            hook.fault_sleep_next_key(ms);
        }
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
            "[w1] gắn lại sau {} ms (số lần gắn lại={}, dò gửi/thấy={:?})",
            wait0.elapsed().as_millis(),
            reinstalls.load(Ordering::Acquire),
            hook.probe_counts()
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
            Some("stress") => cmd_stress(&args),
            Some("mousegen") => cmd_mousegen(&args),
            _ => eprintln!("dùng: w1 hook|type|slow … (xem đầu tệp)"),
        }
    }
}
