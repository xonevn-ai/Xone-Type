//! `WH_KEYBOARD_LL` (+ tuỳ chọn `WH_MOUSE_LL`) trên luồng riêng có vòng lặp thông điệp.
//!
//! - Phiên gõ (`Session`) chạy NGAY trong callback. Chèn bằng MỘT lần `SendInput` cho mỗi lô,
//!   gọi từ luồng `xone-injector`: đo trên Windows 11, `SendInput` mất trung vị ~2,4 ms (p99
//!   ~5 ms), gọi trong callback sẽ vượt ngưỡng 2 ms.
//! - Thứ tự giữa phím thật và chữ tự chèn do `gate::Gate` giữ (xem giải thích ở đó).
//! - Sự kiện tự chèn mang `XONE_INJECT_TAG` trong `dwExtraInfo`; phím dò mang `XONE_PROBE_TAG`.
//! - Windows lặng lẽ gỡ hook LL khi callback quá `LowLevelHooksTimeout`. Phát hiện: mỗi giây so
//!   `GetLastInputInfo` (lần nhập liệu cuối của hệ thống) với lần cuối hook thấy sự kiện. Chỉ
//!   khi hệ thống có nhập liệu MỚI HƠN mà hook không thấy mới gửi MỘT phím dò; phím dò không tới
//!   thì gắn lại. Máy rảnh thì không phát phím nào, nên không ảnh hưởng tự tắt màn hình/khoá/ngủ.
//! - Đổi cửa sổ (`EVENT_SYSTEM_FOREGROUND`) và nhấp chuột xoá bộ đệm qua `Session`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, KillTimer, PostThreadMessageW, SetTimer, SetWindowsHookExW,
    UnhookWindowsHookEx, EVENT_OBJECT_FOCUS, EVENT_SYSTEM_FOREGROUND, HC_ACTION, HHOOK,
    KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_UP, MSG, WH_KEYBOARD_LL, WH_MOUSE_LL,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
    WM_RBUTTONDOWN, WM_TIMER, WM_XBUTTONDOWN,
};

use xone_ime_core::EngineConfig;
use xone_session::{is_boundary_char, Session, SessionAction, SessionEvent};
use zeroize::Zeroizing;

use crate::gate::{Gate, GateState};
use crate::keys::{classify_vk, KeyClass, MenuTap, ModState, VK_E, VK_PACKET, VK_PROBE};
use crate::password;
use crate::plan::{dangling_ups, plan_replace_with, Step, Strategy, Stroke};
use crate::stats::{CallbackStats, LatencyRing};
use crate::sys::{
    foreground_layout, foreground_window, layout_of_thread, process_name_of, send_steps, send_vk,
    thread_of, to_unicode, TextResult, Window,
};
use crate::{XONE_INJECT_TAG, XONE_PROBE_TAG};

/// Chu kỳ kiểm hook còn sống (không phát phím nào nếu hook vẫn thấy mọi nhập liệu).
pub const LIVENESS_TICK_MS: u32 = 1_000;
/// Hệ thống có nhập liệu mới hơn lần cuối hook thấy quá mức này thì mới nghi hook mất.
const LIVENESS_SLACK_MS: u32 = 500;
/// Phím dò không tới trong khoảng này thì gắn lại.
const PROBE_TIMEOUT_MS: u64 = 1_000;
const WM_XONE_STOP: u32 = WM_APP + 1;
const WM_XONE_REINSTALL: u32 = WM_APP + 2;
const WM_XONE_FAULT_UNHOOK: u32 = WM_APP + 3;

/// Tiến trình trình duyệt: ô địa chỉ có gợi ý nội tuyến nên dùng `PlaceholderThenBackspace`.
const PLACEHOLDER_APPS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "brave.exe",
    "vivaldi.exe",
    "opera.exe",
    "firefox.exe",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookNotice {
    ToggledEnabled(bool),
    OpenEmojiPicker,
    /// Phát hiện hook đã bị Windows gỡ và đã gắn lại (`ok` = gắn lại thành công).
    Reinstalled {
        ok: bool,
    },
    /// Cửa sổ đang dùng chuyển sang/ra ngôn ngữ nhập có bộ gõ riêng (XONE tạm dừng/chạy lại).
    ExternalImeChanged(bool),
    /// Tiêu điểm vào/ra ô mật khẩu (XONE cho phím đi thẳng khi ở ô mật khẩu).
    PasswordField(bool),
}

#[derive(Debug, Clone, Copy)]
pub struct HookOptions {
    /// Gắn `WH_MOUSE_LL` để biết nhấp chuột (xoá bộ đệm).
    pub mouse_hook: bool,
}

impl Default for HookOptions {
    fn default() -> Self {
        Self { mouse_hook: true }
    }
}

/// Các phần đo tách trong callback (A5), theo thứ tự.
pub const PROFILE_PARTS: [&str; 9] = [
    "chờ khoá Local",
    "GetForegroundWindow",
    "GetWindowThreadProcessId",
    "GetKeyboardLayout",
    "ToUnicodeEx",
    "chờ khoá Session",
    "lõi Session::handle",
    "dựng lô + xếp hàng",
    "CallNextHookEx (các hook khác phía sau)",
];

struct Local {
    mods: ModState,
    /// Vừa có phím chết: phím chữ kế tiếp do ứng dụng tự ghép, ta không đưa vào lõi.
    dead_pending: bool,
    /// Lần cuối thấy ngôn ngữ nhập có bộ gõ riêng (Vietnamese Telex của Windows, CJK).
    external_ime: bool,
    menu_tap: MenuTap,
}

struct Job {
    epoch: u64,
    steps: Zeroizing<Vec<Step>>,
}

struct Shared {
    session: Mutex<Session>,
    local: Mutex<Local>,
    gate: Mutex<Gate>,
    latencies: Mutex<LatencyRing>,
    inject_latencies: Mutex<LatencyRing>,
    profile: AtomicBool,
    parts: Mutex<Vec<LatencyRing>>,
    kb_hook: AtomicPtr<core::ffi::c_void>,
    mouse_hook: AtomicPtr<core::ffi::c_void>,
    options: HookOptions,
    /// `GetTickCount` lần cuối hook (phím hoặc chuột) thấy một sự kiện.
    last_seen_tick: AtomicU32,
    probes_sent: AtomicU64,
    probes_seen: AtomicU64,
    reinstalls: AtomicU64,
    bypass_events: AtomicU64,
    fault_sleep_ms: AtomicU32,
    /// Ép số nét `SendInput` "nhận" ít hơn (chỉ để thử A3). 0 = tắt.
    fault_short_send: AtomicU32,
    /// Ép luồng chèn ngủ trước lô kế tiếp (chỉ để thử A3). 0 = tắt.
    fault_injector_sleep_ms: AtomicU32,
    /// 0 = tự chọn theo ứng dụng, 1 = luôn ký tự tạm, 2 = luôn xoá lùi rồi chèn.
    strategy: AtomicU32,
    injector: mpsc::Sender<Job>,
    /// Báo luồng `xone-uia` kiểm lại ô đang có tiêu điểm.
    focus_tx: mpsc::Sender<password::Signal>,
    on_notice: Box<dyn Fn(HookNotice) + Send + Sync>,
}

/// Chỉ một hook mỗi tiến trình: callback LL không có tham số người dùng.
static ACTIVE: AtomicPtr<Shared> = AtomicPtr::new(null_mut());

fn active() -> Option<&'static Shared> {
    let p = ACTIVE.load(Ordering::Acquire);
    if p.is_null() {
        None
    } else {
        // SAFETY: con trỏ lấy từ `Arc::into_raw`, chỉ giải phóng sau khi luồng hook đã thoát
        // và `ACTIVE` đã về rỗng.
        Some(unsafe { &*p })
    }
}

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn tick() -> u32 {
    // SAFETY: không tham số.
    unsafe { GetTickCount() }
}

fn lock_recover<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| {
        m.clear_poison();
        p.into_inner()
    })
}

fn lock_session(m: &Mutex<Session>) -> MutexGuard<'_, Session> {
    match m.lock() {
        Ok(g) => g,
        Err(poisoned) => {
            let mut g = poisoned.into_inner();
            let cfg = g.config();
            *g = Session::new(cfg);
            m.clear_poison();
            g
        }
    }
}

enum Decision {
    Pass,
    Swallow,
    Inject(Zeroizing<Vec<Step>>),
}

fn replay_of(kb: &KBDLLHOOKSTRUCT) -> Step {
    Step {
        stroke: Stroke::Vk {
            vk: kb.vkCode as u16,
            scan: kb.scanCode as u16,
            extended: kb.flags & LLKHF_EXTENDED != 0,
        },
        up: kb.flags & LLKHF_UP != 0,
    }
}

fn classify_char(ch: char, more: bool) -> SessionEvent {
    if more || is_boundary_char(ch) {
        SessionEvent::Boundary(ch)
    } else {
        SessionEvent::Char(ch)
    }
}

/// Cách chèn cho ứng dụng `app_id` (tên tệp chạy, chữ thường).
pub fn strategy_for_app(app_id: &str) -> Strategy {
    if PLACEHOLDER_APPS.contains(&app_id) {
        Strategy::PlaceholderThenBackspace
    } else {
        Strategy::BackspaceThenInsert
    }
}

struct Profiler<'a> {
    shared: &'a Shared,
    on: bool,
    last: Instant,
}

impl Profiler<'_> {
    fn mark(&mut self, part: usize) {
        if !self.on {
            return;
        }
        let now = Instant::now();
        let ns = now.duration_since(self.last).as_nanos() as u64;
        self.last = now;
        if let Ok(mut parts) = self.shared.parts.try_lock() {
            if let Some(r) = parts.get_mut(part) {
                r.push(ns);
            }
        }
    }
}

fn handle_key(shared: &Shared, kb: &KBDLLHOOKSTRUCT) -> Decision {
    let up = kb.flags & LLKHF_UP != 0;
    let vk = kb.vkCode as u16;
    let mut prof = Profiler {
        shared,
        on: shared.profile.load(Ordering::Relaxed),
        last: Instant::now(),
    };

    if vk == VK_PACKET {
        // Phần mềm khác chèn Unicode: văn bản đổi mà ta không biết, bỏ bộ đệm.
        if !up {
            lock_session(&shared.session).handle(SessionEvent::Navigation);
        }
        return Decision::Pass;
    }

    let mut local = lock_recover(&shared.local);
    prof.mark(0);
    let mods_before = local.mods;
    if local.menu_tap.on_key(vk, up, &mods_before) {
        // Alt/Win nhấn đơn: Windows mở menu, tiêu điểm rời ô nhập.
        lock_session(&shared.session).handle(SessionEvent::Navigation);
    }
    let before = local.mods.session_mods();
    if local.mods.update(vk, kb.scanCode, up) {
        let after = local.mods.session_mods();
        drop(local);
        if after != before {
            let action = lock_session(&shared.session).handle(SessionEvent::FlagsChanged(after));
            if let SessionAction::ToggledEnabled(on) = action {
                (shared.on_notice)(HookNotice::ToggledEnabled(on));
            }
        }
        return Decision::Pass;
    }
    if up {
        return Decision::Pass;
    }

    let mods = local.mods;
    let event = if mods.is_command() {
        local.dead_pending = false;
        if vk == VK_E {
            SessionEvent::ComboKey {
                mods: mods.session_mods(),
                key: 'e',
            }
        } else {
            SessionEvent::ShortcutModifiers
        }
    } else {
        match classify_vk(vk) {
            KeyClass::Backspace => SessionEvent::Backspace,
            KeyClass::Escape => SessionEvent::Escape,
            KeyClass::Enter => SessionEvent::Boundary('\n'),
            KeyClass::Tab => SessionEvent::Boundary('\t'),
            KeyClass::Navigation => SessionEvent::Navigation,
            KeyClass::Ignore => return Decision::Pass,
            KeyClass::Text => {
                let layout = if prof.on {
                    let w = foreground_window();
                    prof.mark(1);
                    let tid = thread_of(w);
                    prof.mark(4);
                    let l = layout_of_thread(tid);
                    prof.mark(3);
                    l
                } else {
                    foreground_layout()
                };
                let external = layout.is_external_ime();
                if external != local.external_ime {
                    local.external_ime = external;
                    lock_session(&shared.session)
                        .handle(SessionEvent::ExternalImeChanged(external));
                    (shared.on_notice)(HookNotice::ExternalImeChanged(external));
                }
                if external {
                    // Bộ gõ của Windows đang xử lý phím: XONE đứng yên.
                    return Decision::Pass;
                }
                let text = to_unicode(vk, kb.scanCode, &mods, layout);
                prof.mark(2);
                match text {
                    TextResult::Dead => {
                        local.dead_pending = true;
                        SessionEvent::Navigation
                    }
                    TextResult::Char { ch, more } => {
                        if std::mem::take(&mut local.dead_pending) {
                            SessionEvent::Navigation
                        } else {
                            classify_char(ch, more)
                        }
                    }
                    TextResult::None => return Decision::Pass,
                }
            }
        }
    };
    drop(local);

    let mut session = lock_session(&shared.session);
    prof.mark(5);
    let action = session.handle(event);
    let app_strategy = strategy_for_app(session.current_app());
    drop(session);
    prof.mark(6);

    let decision = match action {
        SessionAction::PassThrough => Decision::Pass,
        SessionAction::ToggledEnabled(on) => {
            (shared.on_notice)(HookNotice::ToggledEnabled(on));
            Decision::Pass
        }
        SessionAction::OpenEmojiPicker => {
            (shared.on_notice)(HookNotice::OpenEmojiPicker);
            Decision::Swallow
        }
        SessionAction::Replace {
            delete,
            insert,
            consume,
        } => {
            let replay = if consume {
                None
            } else {
                Some(Stroke::Vk {
                    vk,
                    scan: kb.scanCode as u16,
                    extended: kb.flags & LLKHF_EXTENDED != 0,
                })
            };
            let strategy = match shared.strategy.load(Ordering::Relaxed) {
                1 => Strategy::PlaceholderThenBackspace,
                2 => Strategy::BackspaceThenInsert,
                _ => app_strategy,
            };
            Decision::Inject(plan_replace_with(strategy, delete, &insert, replay))
        }
    };
    prof.mark(7);
    decision
}

/// Đẩy lô vào hàng đợi; `false` nếu luồng chèn đã chết.
fn enqueue(shared: &Shared, gate: &mut Gate, steps: Zeroizing<Vec<Step>>) -> bool {
    let n = steps.len();
    let epoch = gate.on_enqueue(n, now_ms());
    if shared.injector.send(Job { epoch, steps }).is_err() {
        gate.on_enqueue_failed(now_ms());
        return false;
    }
    true
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code != HC_ACTION as i32 || lparam == 0 {
        return CallNextHookEx(null_mut(), code, wparam, lparam);
    }
    let Some(shared) = active() else {
        return CallNextHookEx(null_mut(), code, wparam, lparam);
    };
    // SAFETY: với HC_ACTION, `lparam` trỏ tới KBDLLHOOKSTRUCT hợp lệ trong suốt lời gọi.
    let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
    shared.last_seen_tick.store(tick(), Ordering::Release);

    if kb.dwExtraInfo == XONE_PROBE_TAG {
        if kb.vkCode as u16 == VK_PROBE {
            shared.probes_seen.fetch_add(1, Ordering::AcqRel);
        }
        return 1;
    }
    if kb.dwExtraInfo == XONE_INJECT_TAG {
        lock_recover(&shared.gate).on_injected_seen(now_ms());
        return CallNextHookEx(null_mut(), code, wparam, lparam);
    }

    let t0 = Instant::now();
    let fault = shared.fault_sleep_ms.swap(0, Ordering::AcqRel);
    if fault > 0 {
        // Chỉ dùng khi thử: cố tình làm callback chậm để đo Windows có gỡ hook không.
        thread::sleep(Duration::from_millis(fault as u64));
    }

    let state = {
        let mut gate = lock_recover(&shared.gate);
        let st = gate.state(now_ms());
        if gate.take_reset_request() {
            lock_session(&shared.session).reset();
        }
        st
    };
    let result = if state == GateState::Bypass {
        // Sau sự cố hàng đợi: chỉ theo dõi phím bổ trợ, cho mọi phím đi thẳng.
        shared.bypass_events.fetch_add(1, Ordering::Relaxed);
        lock_recover(&shared.local).mods.update(
            kb.vkCode as u16,
            kb.scanCode,
            kb.flags & LLKHF_UP != 0,
        );
        Outcome::Next
    } else {
        let decision = catch_unwind(AssertUnwindSafe(|| handle_key(shared, kb)));
        let mut gate = lock_recover(&shared.gate);
        // Kiểm lại dưới khoá: chỉ luồng hook tăng bộ đếm, nên trạng thái chỉ có thể đã GIẢM.
        let busy = gate.state(now_ms()) == GateState::Busy;
        match decision {
            Ok(Decision::Swallow) => Outcome::Swallow,
            Ok(Decision::Inject(steps)) => {
                if enqueue(shared, &mut gate, steps) {
                    Outcome::Swallow
                } else {
                    lock_session(&shared.session).reset();
                    Outcome::Next
                }
            }
            Ok(Decision::Pass) if busy => {
                // Còn nét chèn chưa đi qua hook: phím này phải tới SAU chúng.
                if enqueue(shared, &mut gate, Zeroizing::new(vec![replay_of(kb)])) {
                    Outcome::Swallow
                } else {
                    Outcome::Next
                }
            }
            Ok(Decision::Pass) => Outcome::Next,
            Err(_) => {
                lock_session(&shared.session).reset();
                Outcome::Next
            }
        }
    };
    if let Ok(mut ring) = shared.latencies.try_lock() {
        ring.push(t0.elapsed().as_nanos() as u64);
    }
    result.resolve(shared, code, wparam, lparam)
}

/// Kết quả callback: nuốt phím, hoặc chuyển tiếp cho hook kế trong chuỗi. Gọi `CallNextHookEx`
/// SAU khi đo thời gian của XONE, vì nó chạy cả hook của phần mềm khác đứng sau.
enum Outcome {
    Swallow,
    Next,
}

impl Outcome {
    unsafe fn resolve(self, shared: &Shared, code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match self {
            Outcome::Swallow => 1,
            Outcome::Next => {
                if !shared.profile.load(Ordering::Relaxed) {
                    return CallNextHookEx(null_mut(), code, wparam, lparam);
                }
                let t = Instant::now();
                let r = CallNextHookEx(null_mut(), code, wparam, lparam);
                if let Ok(mut parts) = shared.parts.try_lock() {
                    if let Some(ring) = parts.get_mut(8) {
                        ring.push(t.elapsed().as_nanos() as u64);
                    }
                }
                r
            }
        }
    }
}

fn injector_thread(weak: std::sync::Weak<Shared>, rx: mpsc::Receiver<Job>) {
    while let Ok(job) = rx.recv() {
        let Some(shared) = weak.upgrade() else { break };
        let sleep_ms = shared.fault_injector_sleep_ms.swap(0, Ordering::AcqRel);
        if sleep_ms > 0 {
            thread::sleep(Duration::from_millis(sleep_ms as u64));
        }
        if !lock_recover(&shared.gate).is_current(job.epoch) {
            // Lô thuộc thế hệ trước sự cố: bỏ, không gửi.
            continue;
        }
        let short = shared.fault_short_send.swap(0, Ordering::AcqRel) as usize;
        let to_send = if short > 0 {
            &job.steps[..short.min(job.steps.len())]
        } else {
            &job.steps[..]
        };
        let t0 = Instant::now();
        let sent = send_steps(to_send, XONE_INJECT_TAG) as usize;
        let ns = t0.elapsed().as_nanos() as u64;
        if sent < job.steps.len() {
            // Lô gửi thiếu: nhả mọi phím đã nhấn trong phần đã gửi để không phím nào bị kẹt.
            let ups = dangling_ups(&job.steps[..sent.min(job.steps.len())]);
            send_steps(&ups, XONE_INJECT_TAG);
        }
        lock_recover(&shared.gate).on_sent(job.epoch, job.steps.len(), sent, now_ms());
        lock_recover(&shared.inject_latencies).push(ns);
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        if let Some(shared) = active() {
            shared.last_seen_tick.store(tick(), Ordering::Release);
            let msg = wparam as u32;
            if matches!(
                msg,
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
            ) {
                if let Ok(mut s) = shared.session.try_lock() {
                    s.handle(SessionEvent::MouseDown);
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn foreground_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let Some(shared) = active() else { return };
    let _ = shared.focus_tx.send(password::Signal::FocusChanged);
    let app_id = process_name_of(Window::from_raw(hwnd));
    lock_recover(&shared.local).dead_pending = false;
    let action = lock_session(&shared.session).handle(SessionEvent::FocusChanged { app_id });
    if let SessionAction::ToggledEnabled(on) = action {
        (shared.on_notice)(HookNotice::ToggledEnabled(on));
    }
}

unsafe extern "system" fn focus_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if let Some(shared) = active() {
        let _ = shared.focus_tx.send(password::Signal::FocusChanged);
    }
}

fn install_hooks(shared: &Shared) -> bool {
    // SAFETY: tham số hợp lệ; tay cầm cũ (nếu còn) được gỡ trước khi thay.
    unsafe {
        let hmod = GetModuleHandleW(null_mut());
        uninstall_hooks(shared);
        let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hmod, 0);
        shared.kb_hook.store(kb, Ordering::Release);
        if shared.options.mouse_hook {
            let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0);
            shared.mouse_hook.store(mouse, Ordering::Release);
        }
        shared.last_seen_tick.store(tick(), Ordering::Release);
        !kb.is_null()
    }
}

fn uninstall_hooks(shared: &Shared) {
    // SAFETY: chỉ gỡ tay cầm do chính luồng này tạo.
    unsafe {
        for h in [&shared.kb_hook, &shared.mouse_hook] {
            let old = h.swap(null_mut(), Ordering::AcqRel);
            if !old.is_null() {
                UnhookWindowsHookEx(old as HHOOK);
            }
        }
    }
}

fn reinstall(shared: &Shared) {
    let ok = install_hooks(shared);
    shared.reinstalls.fetch_add(1, Ordering::AcqRel);
    lock_session(&shared.session).reset();
    *lock_recover(&shared.local) = Local {
        mods: ModState::default(),
        dead_pending: false,
        external_ime: false,
        menu_tap: MenuTap::default(),
    };
    (shared.on_notice)(HookNotice::Reinstalled { ok });
}

/// Lần nhập liệu cuối của hệ thống (`GetTickCount`), `None` nếu không đọc được.
fn last_input_tick() -> Option<u32> {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: cấu trúc cục bộ đặt đúng `cbSize`.
    (unsafe { GetLastInputInfo(&mut info) } != 0).then_some(info.dwTime)
}

#[derive(Default)]
struct Liveness {
    /// Phím dò đang chờ: (số `probes_seen` lúc gửi, thời điểm gửi).
    probe: Option<(u64, u64)>,
}

impl Liveness {
    fn tick(&mut self, shared: &Shared) {
        let Some(last_input) = last_input_tick() else {
            return;
        };
        let seen = shared.last_seen_tick.load(Ordering::Acquire);
        // `wrapping_sub` vì GetTickCount quay vòng sau ~49 ngày.
        let lag = last_input.wrapping_sub(seen) as i32;
        let stale = lag > LIVENESS_SLACK_MS as i32;

        if let Some((seen_before, sent_at)) = self.probe {
            if shared.probes_seen.load(Ordering::Acquire) > seen_before {
                self.probe = None;
                // Hook phím còn sống. Nếu vẫn lệch, phần lệch là chuột: hook chuột đã mất.
                if stale && shared.options.mouse_hook {
                    reinstall(shared);
                }
            } else if now_ms().saturating_sub(sent_at) > PROBE_TIMEOUT_MS {
                self.probe = None;
                reinstall(shared);
            }
            return;
        }
        if stale {
            let seen_before = shared.probes_seen.load(Ordering::Acquire);
            // Chỉ nét nhả của mã chưa gán: hook nuốt; nếu hook đã mất, ứng dụng nhận một nét
            // nhả vô hại. Máy đang khoá thì `SendInput` không nhận nét nào: không tính.
            if send_vk(VK_PROBE, true, XONE_PROBE_TAG) == 1 {
                shared.probes_sent.fetch_add(1, Ordering::AcqRel);
                self.probe = Some((seen_before, now_ms()));
            }
        }
    }
}

pub struct WindowsHook {
    shared: Arc<Shared>,
    raw: *const Shared,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

// SAFETY: `raw` chỉ dùng để giải phóng trong `Drop`, sau khi luồng hook đã thoát.
unsafe impl Send for WindowsHook {}

impl WindowsHook {
    pub fn start(
        cfg: EngineConfig,
        on_notice: Box<dyn Fn(HookNotice) + Send + Sync>,
    ) -> Result<Self, &'static str> {
        Self::start_with(cfg, HookOptions::default(), on_notice)
    }

    pub fn start_with(
        cfg: EngineConfig,
        options: HookOptions,
        on_notice: Box<dyn Fn(HookNotice) + Send + Sync>,
    ) -> Result<Self, &'static str> {
        let (inject_tx, inject_rx) = mpsc::channel::<Job>();
        let (focus_tx, focus_rx) = mpsc::channel::<password::Signal>();
        let shared = Arc::new(Shared {
            session: Mutex::new(Session::new(cfg)),
            local: Mutex::new(Local {
                mods: ModState::default(),
                dead_pending: false,
                external_ime: false,
                menu_tap: MenuTap::default(),
            }),
            gate: Mutex::new(Gate::default()),
            latencies: Mutex::new(LatencyRing::default()),
            inject_latencies: Mutex::new(LatencyRing::default()),
            profile: AtomicBool::new(false),
            parts: Mutex::new(Vec::new()),
            kb_hook: AtomicPtr::new(null_mut()),
            mouse_hook: AtomicPtr::new(null_mut()),
            options,
            last_seen_tick: AtomicU32::new(tick()),
            probes_sent: AtomicU64::new(0),
            probes_seen: AtomicU64::new(0),
            reinstalls: AtomicU64::new(0),
            bypass_events: AtomicU64::new(0),
            fault_sleep_ms: AtomicU32::new(0),
            fault_short_send: AtomicU32::new(0),
            fault_injector_sleep_ms: AtomicU32::new(0),
            strategy: AtomicU32::new(0),
            injector: inject_tx,
            focus_tx,
            on_notice,
        });
        let raw = Arc::into_raw(Arc::clone(&shared));
        if ACTIVE
            .compare_exchange(
                null_mut(),
                raw as *mut Shared,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_err()
        {
            // SAFETY: `raw` vừa tạo, chưa ai dùng.
            unsafe { drop(Arc::from_raw(raw)) };
            return Err("Đã có một hook XONE trong tiến trình này");
        }
        let fail = |e: &'static str| {
            ACTIVE.store(null_mut(), Ordering::Release);
            // SAFETY: `raw` chưa trao cho luồng nào còn sống.
            unsafe { drop(Arc::from_raw(raw)) };
            Err(e)
        };

        // Luồng chèn tự thoát khi `Shared` (giữ đầu gửi của kênh) được giải phóng.
        let weak = Arc::downgrade(&shared);
        if thread::Builder::new()
            .name("xone-injector".into())
            .spawn(move || injector_thread(weak, inject_rx))
            .is_err()
        {
            return fail("Không tạo được luồng chèn");
        }

        // Luồng UIA nhận biết ô mật khẩu; thoát khi nhận Signal::Stop hoặc kênh đóng.
        let weak = Arc::downgrade(&shared);
        if thread::Builder::new()
            .name("xone-uia".into())
            .spawn(move || {
                password::run(focus_rx, |is_password| {
                    if let Some(shared) = weak.upgrade() {
                        lock_session(&shared.session)
                            .handle(SessionEvent::SecureInputChanged(is_password));
                        (shared.on_notice)(HookNotice::PasswordField(is_password));
                    }
                })
            })
            .is_err()
        {
            return fail("Không tạo được luồng UIA");
        }

        let (tx, rx) = mpsc::channel::<Result<u32, &'static str>>();
        let shared_t = Arc::clone(&shared);
        let handle = match thread::Builder::new()
            .name("xone-ll-hook".into())
            .spawn(move || hook_thread(shared_t, tx))
        {
            Ok(h) => h,
            Err(_) => return fail("Không tạo được luồng hook"),
        };
        match rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                shared,
                raw,
                thread_id,
                thread: Some(handle),
            }),
            Ok(Err(e)) => {
                let _ = handle.join();
                fail(e)
            }
            Err(_) => {
                let _ = handle.join();
                fail("Luồng hook thoát bất ngờ")
            }
        }
    }

    pub fn set_config(&self, cfg: EngineConfig) {
        lock_session(&self.shared.session).set_config(cfg);
    }

    pub fn callback_stats(&self) -> CallbackStats {
        lock_recover(&self.shared.latencies).stats()
    }

    /// Thời gian mỗi lần `SendInput` trên luồng chèn (không nằm trong callback).
    pub fn inject_stats(&self) -> CallbackStats {
        lock_recover(&self.shared.inject_latencies).stats()
    }

    pub fn reset_stats(&self) {
        lock_recover(&self.shared.latencies).clear();
        lock_recover(&self.shared.inject_latencies).clear();
        for r in lock_recover(&self.shared.parts).iter_mut() {
            r.clear();
        }
    }

    /// Bật đo tách từng phần của callback (`PROFILE_PARTS`).
    pub fn set_profiling(&self, on: bool) {
        let mut parts = lock_recover(&self.shared.parts);
        if on && parts.is_empty() {
            parts.extend((0..PROFILE_PARTS.len()).map(|_| LatencyRing::default()));
        }
        self.shared.profile.store(on, Ordering::Relaxed);
    }

    pub fn profile_stats(&self) -> Vec<CallbackStats> {
        lock_recover(&self.shared.parts)
            .iter()
            .map(|r| r.stats())
            .collect()
    }

    pub fn reinstall_count(&self) -> u64 {
        self.shared.reinstalls.load(Ordering::Acquire)
    }

    /// (phím dò đã gửi, đã thấy).
    pub fn probe_counts(&self) -> (u64, u64) {
        (
            self.shared.probes_sent.load(Ordering::Acquire),
            self.shared.probes_seen.load(Ordering::Acquire),
        )
    }

    /// Số phím đã cho đi thẳng do hàng đợi gặp sự cố.
    pub fn bypass_count(&self) -> u64 {
        self.shared.bypass_events.load(Ordering::Relaxed)
    }

    /// Số nét đã chèn mà hook chưa thấy đi qua (0 khi rảnh).
    pub fn outstanding(&self) -> u64 {
        lock_recover(&self.shared.gate).outstanding()
    }

    /// Yêu cầu luồng hook gắn lại ngay (ví dụ khi nhận thông báo mở khoá máy).
    pub fn request_reinstall(&self) {
        // SAFETY: gửi thông điệp tới luồng hook còn sống.
        unsafe { PostThreadMessageW(self.thread_id, WM_XONE_REINSTALL, 0, 0) };
    }

    /// Ép một cách chèn cho mọi ô (`None` = tự chọn theo ứng dụng, mặc định).
    pub fn set_strategy(&self, strategy: Option<Strategy>) {
        let v = match strategy {
            None => 0,
            Some(Strategy::PlaceholderThenBackspace) => 1,
            Some(Strategy::BackspaceThenInsert) => 2,
        };
        self.shared.strategy.store(v, Ordering::Relaxed);
    }

    /// Chạy `f` trên phiên gõ (đổi cấu hình, gõ tắt, trạng thái theo ứng dụng…).
    pub fn with_session<R>(&self, f: impl FnOnce(&mut Session) -> R) -> R {
        f(&mut lock_session(&self.shared.session))
    }

    /// CHỈ ĐỂ THỬ: callback phím kế tiếp ngủ `ms` mili giây để đo Windows có gỡ hook không.
    pub fn fault_sleep_next_key(&self, ms: u32) {
        self.shared.fault_sleep_ms.store(ms, Ordering::Release);
    }

    /// CHỈ ĐỂ THỬ: gỡ hook bàn phím mà không báo cho bộ dò, như khi Windows lặng lẽ gỡ hook.
    pub fn fault_silent_unhook(&self) {
        // SAFETY: gửi thông điệp tới luồng hook còn sống.
        unsafe { PostThreadMessageW(self.thread_id, WM_XONE_FAULT_UNHOOK, 0, 0) };
    }

    /// CHỈ ĐỂ THỬ: lô kế tiếp chỉ gửi `n` nét đầu (giả lập `SendInput` nhận thiếu).
    pub fn fault_short_send_next(&self, n: u32) {
        self.shared.fault_short_send.store(n, Ordering::Release);
    }

    /// CHỈ ĐỂ THỬ: luồng chèn ngủ `ms` trước lô kế tiếp (giả lập luồng chèn kẹt).
    pub fn fault_injector_sleep_next(&self, ms: u32) {
        self.shared
            .fault_injector_sleep_ms
            .store(ms, Ordering::Release);
    }
}

fn hook_thread(shared: Arc<Shared>, tx: mpsc::Sender<Result<u32, &'static str>>) {
    // SAFETY: các lời gọi Win32 trên chính luồng này; tay cầm được gỡ trước khi thoát.
    unsafe {
        let tid = GetCurrentThreadId();
        if !install_hooks(&shared) {
            uninstall_hooks(&shared);
            let _ = tx.send(Err("SetWindowsHookExW(WH_KEYBOARD_LL) thất bại"));
            return;
        }
        let win_event = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            Some(foreground_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let focus_event = SetWinEventHook(
            EVENT_OBJECT_FOCUS,
            EVENT_OBJECT_FOCUS,
            null_mut(),
            Some(focus_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let _ = shared.focus_tx.send(password::Signal::FocusChanged);
        let timer = SetTimer(null_mut(), 0, LIVENESS_TICK_MS, None);
        // Báo ứng dụng đang dùng lúc khởi động.
        let app_id = process_name_of(foreground_window());
        lock_session(&shared.session).handle(SessionEvent::FocusChanged { app_id });
        let _ = tx.send(Ok(tid));

        let mut liveness = Liveness::default();
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let r = GetMessageW(&mut msg, null_mut(), 0, 0);
            if r <= 0 {
                break;
            }
            match msg.message {
                WM_TIMER => liveness.tick(&shared),
                WM_XONE_REINSTALL => reinstall(&shared),
                WM_XONE_FAULT_UNHOOK => {
                    // Giả lập Windows lặng lẽ gỡ hook: gỡ thật nhưng giữ tay cầm cũ, không báo.
                    let kb = shared.kb_hook.load(Ordering::Acquire);
                    if !kb.is_null() {
                        UnhookWindowsHookEx(kb as HHOOK);
                    }
                }
                WM_XONE_STOP => break,
                _ => {}
            }
        }

        if timer != 0 {
            KillTimer(null_mut(), timer);
        }
        for h in [win_event, focus_event] {
            if !h.is_null() {
                UnhookWinEvent(h);
            }
        }
        uninstall_hooks(&shared);
    }
}

impl Drop for WindowsHook {
    fn drop(&mut self) {
        // Chờ mọi nét đã chèn đi qua hook (tối đa 300 ms) để không phím nào kẹt khi thoát.
        let t = Instant::now();
        while self.outstanding() > 0 && t.elapsed() < Duration::from_millis(300) {
            thread::sleep(Duration::from_millis(5));
        }
        let _ = self.shared.focus_tx.send(password::Signal::Stop);
        // SAFETY: luồng hook còn sống tới khi nhận WM_XONE_STOP.
        unsafe { PostThreadMessageW(self.thread_id, WM_XONE_STOP, 0, 0) };
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
        ACTIVE.store(null_mut(), Ordering::Release);
        // SAFETY: luồng hook đã thoát và `ACTIVE` đã rỗng; không còn callback nào dùng `raw`.
        unsafe { drop(Arc::from_raw(self.raw)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsers_use_placeholder_others_default() {
        assert_eq!(
            strategy_for_app("chrome.exe"),
            Strategy::PlaceholderThenBackspace
        );
        assert_eq!(
            strategy_for_app("msedge.exe"),
            Strategy::PlaceholderThenBackspace
        );
        assert_eq!(
            strategy_for_app("notepad.exe"),
            Strategy::BackspaceThenInsert
        );
        assert_eq!(
            strategy_for_app("winword.exe"),
            Strategy::BackspaceThenInsert
        );
    }
}
