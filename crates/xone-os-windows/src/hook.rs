//! `WH_KEYBOARD_LL` + `WH_MOUSE_LL` trên luồng riêng có vòng lặp thông điệp.
//!
//! - Phiên gõ (`Session`) chạy NGAY trong callback; chèn bằng MỘT lần `SendInput`, gọi từ
//!   luồng chèn riêng: đo trên Windows 11, `SendInput` gọi ngay trong callback LL tốn trung vị
//!   ~2,4 ms (p99 ~5 ms), vượt ngưỡng 2 ms. Callback chỉ nuốt phím và đẩy lô chèn vào hàng đợi.
//! - Giữ thứ tự: khi còn lô chèn chưa gửi xong, mọi phím thật tới sau (kể cả nét nhả và phím
//!   bổ trợ) cũng bị nuốt và phát lại qua cùng hàng đợi, nên ứng dụng nhận đúng thứ tự gõ.
//! - Sự kiện tự chèn mang `XONE_INJECT_TAG` trong `dwExtraInfo` và được bỏ qua.
//! - Windows lặng lẽ gỡ hook LL khi callback quá `LowLevelHooksTimeout` và không báo gì.
//!   Cơ chế phát hiện: mỗi `PROBE_INTERVAL_MS` luồng hook gửi một phím dò (mã chưa gán, dấu
//!   `XONE_PROBE_TAG`); hook còn sống thì nuốt phím dò và ghi nhận. Lượt sau thấy phím dò trước
//!   chưa tới mà `SendInput` đã nhận → gắn lại hook. Khi máy khoá, `SendInput` không nhận nét
//!   nào nên không tính là mất hook; mở khoá xong lượt dò kế tiếp sẽ kiểm lại.
//! - Đổi cửa sổ (`EVENT_SYSTEM_FOREGROUND`) và nhấp chuột xoá bộ đệm qua `Session`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, KillTimer, PostThreadMessageW, SetTimer, SetWindowsHookExW,
    UnhookWindowsHookEx, EVENT_SYSTEM_FOREGROUND, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_EXTENDED, LLKHF_UP, MSG, WH_KEYBOARD_LL, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_TIMER,
    WM_XBUTTONDOWN,
};

use xone_ime_core::EngineConfig;
use xone_session::{is_boundary_char, Session, SessionAction, SessionEvent};
use zeroize::Zeroizing;

use crate::keys::{classify_vk, KeyClass, ModState, VK_E, VK_PACKET, VK_PROBE};
use crate::plan::{plan_replace_with, Step, Strategy, Stroke};
use crate::stats::{CallbackStats, LatencyRing};
use crate::sys::{
    focus_in_chromium_browser_ui, foreground_layout, foreground_window, process_name_of,
    send_steps, send_vk, to_unicode, TextResult, Window,
};
use crate::{XONE_INJECT_TAG, XONE_PROBE_TAG};

pub const PROBE_INTERVAL_MS: u32 = 2_000;
const WM_XONE_STOP: u32 = WM_APP + 1;
const WM_XONE_REINSTALL: u32 = WM_APP + 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookNotice {
    ToggledEnabled(bool),
    OpenEmojiPicker,
    /// Phát hiện hook đã bị Windows gỡ và đã gắn lại (`ok` = gắn lại thành công).
    Reinstalled {
        ok: bool,
    },
}

struct Local {
    mods: ModState,
    /// Vừa có phím chết: phím chữ kế tiếp do ứng dụng tự ghép, ta không đưa vào lõi.
    dead_pending: bool,
}

struct Shared {
    session: Mutex<Session>,
    local: Mutex<Local>,
    latencies: Mutex<LatencyRing>,
    /// Riêng phần `SendInput` trong các callback có chèn.
    inject_latencies: Mutex<LatencyRing>,
    kb_hook: AtomicPtr<core::ffi::c_void>,
    mouse_hook: AtomicPtr<core::ffi::c_void>,
    probes_sent: AtomicU64,
    probes_seen: AtomicU64,
    reinstalls: AtomicU64,
    fault_sleep_ms: AtomicU32,
    /// Cách chèn: 0 = tự chọn (bỏ gợi ý trước khi tiêu điểm ở giao diện trình duyệt Chromium,
    /// còn lại xoá lùi rồi chèn), 1 = luôn bỏ gợi ý trước, 2 = luôn xoá lùi rồi chèn.
    strategy: AtomicU32,
    /// Số lô đã đẩy vào hàng đợi mà luồng chèn chưa gửi xong.
    pending: AtomicUsize,
    injector: mpsc::Sender<Zeroizing<Vec<Step>>>,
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

fn lock_local(m: &Mutex<Local>) -> MutexGuard<'_, Local> {
    m.lock().unwrap_or_else(|p| {
        m.clear_poison();
        p.into_inner()
    })
}

enum Decision {
    Pass,
    Swallow,
    Inject(Zeroizing<Vec<Step>>),
}

fn enqueue(shared: &Shared, steps: Zeroizing<Vec<Step>>) {
    shared.pending.fetch_add(1, Ordering::AcqRel);
    if shared.injector.send(steps).is_err() {
        shared.pending.fetch_sub(1, Ordering::AcqRel);
    }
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

fn handle_key(shared: &Shared, kb: &KBDLLHOOKSTRUCT) -> Decision {
    let up = kb.flags & LLKHF_UP != 0;
    let vk = kb.vkCode as u16;

    if vk == VK_PACKET {
        // Phần mềm khác chèn Unicode: văn bản đổi mà ta không biết, bỏ bộ đệm.
        if !up {
            lock_session(&shared.session).handle(SessionEvent::Navigation);
        }
        return Decision::Pass;
    }

    let mut local = lock_local(&shared.local);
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
            KeyClass::Text => match to_unicode(vk, kb.scanCode, &mods, foreground_layout()) {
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
            },
        }
    };
    drop(local);

    let action = lock_session(&shared.session).handle(event);
    match action {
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
            let delete_first = match shared.strategy.load(Ordering::Relaxed) {
                1 => true,
                2 => false,
                _ => delete > 0 && focus_in_chromium_browser_ui(),
            };
            let strategy = if delete_first {
                Strategy::DeleteSuggestionFirst
            } else {
                Strategy::BackspaceThenInsert
            };
            Decision::Inject(plan_replace_with(strategy, delete, &insert, replay))
        }
    }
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

    if kb.dwExtraInfo == XONE_PROBE_TAG {
        if kb.vkCode as u16 == VK_PROBE {
            shared.probes_seen.fetch_add(1, Ordering::AcqRel);
        }
        return 1;
    }
    if kb.dwExtraInfo == XONE_INJECT_TAG {
        return CallNextHookEx(null_mut(), code, wparam, lparam);
    }

    let t0 = Instant::now();
    let fault = shared.fault_sleep_ms.swap(0, Ordering::AcqRel);
    if fault > 0 {
        // Chỉ dùng khi thử: cố tình làm callback chậm để đo Windows có gỡ hook không.
        thread::sleep(Duration::from_millis(fault as u64));
    }
    let decision = catch_unwind(AssertUnwindSafe(|| handle_key(shared, kb)));
    let result = match decision {
        Ok(Decision::Swallow) => 1,
        Ok(Decision::Inject(steps)) => {
            enqueue(shared, steps);
            1
        }
        Ok(Decision::Pass) if shared.pending.load(Ordering::Acquire) > 0 => {
            // Còn lô chèn chưa gửi: phím này phải tới SAU lô đó.
            enqueue(shared, Zeroizing::new(vec![replay_of(kb)]));
            1
        }
        Ok(Decision::Pass) => CallNextHookEx(null_mut(), code, wparam, lparam),
        Err(_) => {
            lock_session(&shared.session).reset();
            CallNextHookEx(null_mut(), code, wparam, lparam)
        }
    };
    if let Ok(mut ring) = shared.latencies.try_lock() {
        ring.push(t0.elapsed().as_nanos() as u64);
    }
    result
}

fn injector_thread(weak: std::sync::Weak<Shared>, rx: mpsc::Receiver<Zeroizing<Vec<Step>>>) {
    while let Ok(steps) = rx.recv() {
        let t0 = Instant::now();
        send_steps(&steps, XONE_INJECT_TAG);
        let ns = t0.elapsed().as_nanos() as u64;
        drop(steps);
        let Some(shared) = weak.upgrade() else { break };
        if let Ok(mut ring) = shared.inject_latencies.try_lock() {
            ring.push(ns);
        }
        shared.pending.fetch_sub(1, Ordering::AcqRel);
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        if let Some(shared) = active() {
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
    let app_id = process_name_of(Window::from_raw(hwnd));
    lock_local(&shared.local).dead_pending = false;
    let action = lock_session(&shared.session).handle(SessionEvent::FocusChanged { app_id });
    if let SessionAction::ToggledEnabled(on) = action {
        (shared.on_notice)(HookNotice::ToggledEnabled(on));
    }
}

fn install_hooks(shared: &Shared) -> bool {
    // SAFETY: tham số hợp lệ; tay cầm cũ (nếu còn) được gỡ trước khi thay.
    unsafe {
        let hmod = GetModuleHandleW(null_mut());
        let old = shared.kb_hook.swap(null_mut(), Ordering::AcqRel);
        if !old.is_null() {
            UnhookWindowsHookEx(old as HHOOK);
        }
        let old = shared.mouse_hook.swap(null_mut(), Ordering::AcqRel);
        if !old.is_null() {
            UnhookWindowsHookEx(old as HHOOK);
        }
        let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hmod, 0);
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0);
        shared.kb_hook.store(kb, Ordering::Release);
        shared.mouse_hook.store(mouse, Ordering::Release);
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

/// Lượt dò: kiểm lượt trước rồi gửi phím dò mới. Trả về `true` nếu vừa gắn lại hook.
fn probe_tick(shared: &Shared) -> bool {
    let sent = shared.probes_sent.load(Ordering::Acquire);
    let seen = shared.probes_seen.load(Ordering::Acquire);
    let mut reinstalled = false;
    if sent > seen {
        let ok = install_hooks(shared);
        shared.reinstalls.fetch_add(1, Ordering::AcqRel);
        shared.probes_seen.store(sent, Ordering::Release);
        lock_session(&shared.session).reset();
        *lock_local(&shared.local) = Local {
            mods: ModState::default(),
            dead_pending: false,
        };
        (shared.on_notice)(HookNotice::Reinstalled { ok });
        reinstalled = true;
    }
    // Chỉ nét nhả: hook nuốt nên ứng dụng không thấy; nếu hook đã mất thì ứng dụng nhận một nét
    // nhả của phím chưa gán, vô hại.
    if send_vk(VK_PROBE, true, XONE_PROBE_TAG) == 1 {
        shared.probes_sent.fetch_add(1, Ordering::AcqRel);
    }
    reinstalled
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
        let (inject_tx, inject_rx) = mpsc::channel::<Zeroizing<Vec<Step>>>();
        let shared = Arc::new(Shared {
            session: Mutex::new(Session::new(cfg)),
            local: Mutex::new(Local {
                mods: ModState::default(),
                dead_pending: false,
            }),
            latencies: Mutex::new(LatencyRing::default()),
            inject_latencies: Mutex::new(LatencyRing::default()),
            kb_hook: AtomicPtr::new(null_mut()),
            mouse_hook: AtomicPtr::new(null_mut()),
            probes_sent: AtomicU64::new(0),
            probes_seen: AtomicU64::new(0),
            reinstalls: AtomicU64::new(0),
            fault_sleep_ms: AtomicU32::new(0),
            strategy: AtomicU32::new(0),
            pending: AtomicUsize::new(0),
            injector: inject_tx,
            on_notice,
        });
        // Luồng chèn tự thoát khi `Shared` (giữ đầu gửi của kênh) được giải phóng.
        let weak = Arc::downgrade(&shared);
        thread::Builder::new()
            .name("xone-injector".into())
            .spawn(move || injector_thread(weak, inject_rx))
            .map_err(|_| "Không tạo được luồng chèn")?;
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

        let (tx, rx) = mpsc::channel::<Result<u32, &'static str>>();
        let shared_t = Arc::clone(&shared);
        let spawn = thread::Builder::new()
            .name("xone-ll-hook".into())
            .spawn(move || hook_thread(shared_t, tx));
        let handle = match spawn {
            Ok(h) => h,
            Err(_) => {
                ACTIVE.store(null_mut(), Ordering::Release);
                unsafe { drop(Arc::from_raw(raw)) };
                return Err("Không tạo được luồng hook");
            }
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
                ACTIVE.store(null_mut(), Ordering::Release);
                unsafe { drop(Arc::from_raw(raw)) };
                Err(e)
            }
            Err(_) => {
                let _ = handle.join();
                ACTIVE.store(null_mut(), Ordering::Release);
                unsafe { drop(Arc::from_raw(raw)) };
                Err("Luồng hook thoát bất ngờ")
            }
        }
    }

    pub fn set_config(&self, cfg: EngineConfig) {
        lock_session(&self.shared.session).set_config(cfg);
    }

    pub fn callback_stats(&self) -> CallbackStats {
        self.shared
            .latencies
            .lock()
            .map(|r| r.stats())
            .unwrap_or_default()
    }

    /// Thời gian mỗi lần `SendInput` trên luồng chèn (không nằm trong callback).
    pub fn inject_stats(&self) -> CallbackStats {
        self.shared
            .inject_latencies
            .lock()
            .map(|r| r.stats())
            .unwrap_or_default()
    }

    pub fn reset_stats(&self) {
        for m in [&self.shared.latencies, &self.shared.inject_latencies] {
            if let Ok(mut r) = m.lock() {
                r.clear();
            }
        }
    }

    pub fn reinstall_count(&self) -> u64 {
        self.shared.reinstalls.load(Ordering::Acquire)
    }

    /// Số phím dò đã gửi và đã thấy (hook còn sống thì hai số bằng nhau hoặc lệch 1).
    pub fn probe_counts(&self) -> (u64, u64) {
        (
            self.shared.probes_sent.load(Ordering::Acquire),
            self.shared.probes_seen.load(Ordering::Acquire),
        )
    }

    /// Yêu cầu luồng hook gắn lại ngay (ví dụ khi nhận thông báo mở khoá máy).
    pub fn request_reinstall(&self) {
        // SAFETY: gửi thông điệp tới luồng hook còn sống.
        unsafe { PostThreadMessageW(self.thread_id, WM_XONE_REINSTALL, 0, 0) };
    }

    /// Ép một cách chèn cho mọi ô (`None` = tự chọn theo ô đang có tiêu điểm, mặc định).
    pub fn set_strategy(&self, strategy: Option<Strategy>) {
        let v = match strategy {
            None => 0,
            Some(Strategy::DeleteSuggestionFirst) => 1,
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
        let timer = SetTimer(null_mut(), 0, PROBE_INTERVAL_MS, None);
        // Báo ứng dụng đang dùng lúc khởi động.
        let fg = foreground_window();
        let app_id = process_name_of(fg);
        lock_session(&shared.session).handle(SessionEvent::FocusChanged { app_id });
        let _ = tx.send(Ok(tid));

        let mut msg: MSG = std::mem::zeroed();
        loop {
            let r = GetMessageW(&mut msg, null_mut(), 0, 0);
            if r <= 0 {
                break;
            }
            match msg.message {
                WM_TIMER => {
                    probe_tick(&shared);
                }
                WM_XONE_REINSTALL => {
                    let ok = install_hooks(&shared);
                    shared.reinstalls.fetch_add(1, Ordering::AcqRel);
                    lock_session(&shared.session).reset();
                    (shared.on_notice)(HookNotice::Reinstalled { ok });
                }
                WM_XONE_STOP => break,
                _ => {}
            }
        }

        if timer != 0 {
            KillTimer(null_mut(), timer);
        }
        if !win_event.is_null() {
            UnhookWinEvent(win_event);
        }
        uninstall_hooks(&shared);
    }
}

impl Drop for WindowsHook {
    fn drop(&mut self) {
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
