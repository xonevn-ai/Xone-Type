//! Vòng lặp `CGEventTap` trên luồng riêng với `CFRunLoop`:
//! - Tự gỡ nếu mất quyền Accessibility hoặc quá giờ 3 lần trong 10 giây
//! - Khôi phục khi `Mutex<Session>` bị nhiễm độc (poisoned)
//! - Không gọi `AXIsProcessTrusted` trong callback

use std::collections::HashMap;
use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU16, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use xone_ime_core::{EngineConfig, Winner};
use xone_session::{Session, SessionAction, SessionEvent, SessionOptions};

use crate::ffi::{
    cf_mach_port_create_run_loop_source, cf_mach_port_invalidate, cf_release, cf_retain,
    cf_run_loop_add_source, cf_run_loop_get_current, cf_run_loop_run, cf_run_loop_stop,
    cg_event_get_flags, cg_event_get_integer_value_field, cg_event_source_create,
    cg_event_tap_create, cg_event_tap_enable, CfMachPortRef, CfRunLoopRef, CgEventMask, CgEventRef,
    CgEventTapProxy, K_CF_RUN_LOOP_COMMON_MODES, K_CG_EVENT_FLAGS_CHANGED, K_CG_EVENT_KEY_DOWN,
    K_CG_EVENT_LEFT_MOUSE_DOWN, K_CG_EVENT_OTHER_MOUSE_DOWN, K_CG_EVENT_RIGHT_MOUSE_DOWN,
    K_CG_EVENT_SOURCE_STATE_PRIVATE, K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT,
    K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT, K_CG_EVENT_TAP_OPTION_DEFAULT,
    K_CG_HEAD_INSERT_EVENT_TAP, K_CG_KEYBOARD_EVENT_AUTOREPEAT, K_CG_SESSION_EVENT_TAP,
};
use crate::hotkey::{flags_to_modifiers, key_down_to_session_event};
use crate::inject::{is_self_injected, post_replace, DEFAULT_UNICODE_KEYCODE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapNotice {
    ToggledEnabled(bool),
    DisabledByTimeout,
    OpenEmojiPicker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CallbackStats {
    pub count: usize,
    pub median_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
}

const MAX_LATENCY_SAMPLES: usize = 4096;
const TIMEOUT_WINDOW: Duration = Duration::from_secs(10);
const MAX_TIMEOUTS_IN_WINDOW: usize = 3;

struct SharedState {
    session: Mutex<Session>,
    latencies_ns: Mutex<Vec<u64>>,
    timeout_history: Mutex<Vec<Instant>>,
    tap_port: AtomicPtr<c_void>,
    run_loop: AtomicPtr<c_void>,
    inject_source: AtomicPtr<c_void>,
    inject_vk: AtomicU16,
    trusted: AtomicBool,
    disabled_by_timeout: AtomicBool,
    on_notice: Box<dyn Fn(TapNotice) + Send + Sync>,
}

/// Lấy `MutexGuard<Session>`, tự động khôi phục và tạo phiên mới nếu mutex bị nhiễm độc do panic.
pub fn lock_session_recover(mutex: &Mutex<Session>) -> MutexGuard<'_, Session> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => {
            let mut guard = poisoned.into_inner();
            let cfg = guard.config();
            *guard = Session::new(cfg);
            mutex.clear_poison();
            guard
        }
    }
}

impl SharedState {
    fn record_latency(&self, ns: u64) {
        if let Ok(mut list) = self.latencies_ns.try_lock() {
            if list.len() >= MAX_LATENCY_SAMPLES {
                list.remove(0);
            }
            list.push(ns);
        }
    }

    fn record_timeout_and_should_stop(&self, now: Instant) -> bool {
        let Ok(mut hist) = self.timeout_history.lock() else {
            return true;
        };
        hist.retain(|&t| now.saturating_duration_since(t) <= TIMEOUT_WINDOW);
        hist.push(now);
        hist.len() >= MAX_TIMEOUTS_IN_WINDOW
    }
}

extern "C" fn tap_callback(
    proxy: CgEventTapProxy,
    event_type: u32,
    event: CgEventRef,
    user_info: *mut c_void,
) -> CgEventRef {
    if user_info.is_null() {
        return event;
    }

    // SAFETY: `user_info` trỏ tới `Arc<SharedState>` còn sống trong suốt vòng đời tap.
    let shared = unsafe { &*(user_info as *const SharedState) };

    let result = catch_unwind(AssertUnwindSafe(|| -> CgEventRef {
        let t0 = Instant::now();

        if event_type == K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT {
            let port = shared.tap_port.load(Ordering::Acquire) as CfMachPortRef;
            let rl = shared.run_loop.load(Ordering::Acquire) as CfRunLoopRef;
            let too_many_timeouts = shared.record_timeout_and_should_stop(Instant::now());

            if too_many_timeouts || !shared.trusted.load(Ordering::Acquire) {
                if !port.is_null() {
                    unsafe { cg_event_tap_enable(port, false) };
                }
                if !rl.is_null() {
                    unsafe { cf_run_loop_stop(rl) };
                }
                if too_many_timeouts && !shared.disabled_by_timeout.swap(true, Ordering::AcqRel) {
                    (shared.on_notice)(TapNotice::DisabledByTimeout);
                }
            } else if !port.is_null() {
                unsafe { cg_event_tap_enable(port, true) };
            }
            lock_session_recover(&shared.session).reset();
            return event;
        }

        if event_type == K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT {
            let port = shared.tap_port.load(Ordering::Acquire) as CfMachPortRef;
            if shared.trusted.load(Ordering::Acquire)
                && !shared.disabled_by_timeout.load(Ordering::Acquire)
                && !port.is_null()
            {
                unsafe { cg_event_tap_enable(port, true) };
            }
            lock_session_recover(&shared.session).reset();
            return event;
        }

        if event.is_null() || unsafe { is_self_injected(event) } {
            return event;
        }

        let session_event = match event_type {
            K_CG_EVENT_KEY_DOWN => match unsafe { key_down_to_session_event(event) } {
                Some(ev) => ev,
                None => return event,
            },
            K_CG_EVENT_FLAGS_CHANGED => {
                let flags = unsafe { cg_event_get_flags(event) };
                SessionEvent::FlagsChanged(flags_to_modifiers(flags))
            }
            K_CG_EVENT_LEFT_MOUSE_DOWN
            | K_CG_EVENT_RIGHT_MOUSE_DOWN
            | K_CG_EVENT_OTHER_MOUSE_DOWN => SessionEvent::MouseDown,
            _ => return event,
        };

        let action = {
            let mut session = lock_session_recover(&shared.session);
            session.handle(session_event)
        };

        let out_event = match action {
            SessionAction::PassThrough => event,
            SessionAction::ToggledEnabled(enabled) => {
                (shared.on_notice)(TapNotice::ToggledEnabled(enabled));
                event
            }
            SessionAction::OpenEmojiPicker => {
                // Giữ phím sinh sự kiện lặp: chỉ lần nhấn đầu mở bảng.
                let repeat = unsafe {
                    cg_event_get_integer_value_field(event, K_CG_KEYBOARD_EVENT_AUTOREPEAT)
                };
                if repeat == 0 {
                    (shared.on_notice)(TapNotice::OpenEmojiPicker);
                }
                null_mut()
            }
            SessionAction::Replace {
                delete,
                insert,
                consume,
            } => {
                unsafe {
                    post_replace(
                        proxy,
                        shared.inject_source.load(Ordering::Acquire),
                        shared.inject_vk.load(Ordering::Relaxed),
                        delete,
                        &insert,
                    );
                }
                if consume {
                    null_mut()
                } else {
                    event
                }
            }
        };

        shared.record_latency(t0.elapsed().as_nanos() as u64);
        out_event
    }));

    match result {
        Ok(ev) => ev,
        Err(_) => {
            lock_session_recover(&shared.session).reset();
            event
        }
    }
}

pub struct MacOsTap {
    shared: Arc<SharedState>,
    raw_ptr_addr: AtomicUsize,
    thread: Option<JoinHandle<()>>,
}

impl MacOsTap {
    pub fn start(
        cfg: EngineConfig,
        on_notice: Box<dyn Fn(TapNotice) + Send + Sync>,
    ) -> Result<Self, &'static str> {
        let shared = Arc::new(SharedState {
            session: Mutex::new(Session::new(cfg)),
            latencies_ns: Mutex::new(Vec::with_capacity(MAX_LATENCY_SAMPLES)),
            timeout_history: Mutex::new(Vec::with_capacity(4)),
            tap_port: AtomicPtr::new(null_mut()),
            run_loop: AtomicPtr::new(null_mut()),
            inject_source: AtomicPtr::new(null_mut()),
            inject_vk: AtomicU16::new(DEFAULT_UNICODE_KEYCODE),
            trusted: AtomicBool::new(true),
            disabled_by_timeout: AtomicBool::new(false),
            on_notice,
        });

        let raw_arc = Arc::into_raw(Arc::clone(&shared));
        let raw_addr = raw_arc as usize;

        let (tx, rx) = mpsc::channel::<Result<(), &'static str>>();
        let shared_thread = Arc::clone(&shared);

        let handle = thread::Builder::new()
            .name("xone-cgeventtap".into())
            .spawn(move || {
                let mask: CgEventMask = (1 << K_CG_EVENT_KEY_DOWN)
                    | (1 << K_CG_EVENT_FLAGS_CHANGED)
                    | (1 << K_CG_EVENT_LEFT_MOUSE_DOWN)
                    | (1 << K_CG_EVENT_RIGHT_MOUSE_DOWN)
                    | (1 << K_CG_EVENT_OTHER_MOUSE_DOWN);

                let port = unsafe {
                    cg_event_tap_create(
                        K_CG_SESSION_EVENT_TAP,
                        K_CG_HEAD_INSERT_EVENT_TAP,
                        K_CG_EVENT_TAP_OPTION_DEFAULT,
                        mask,
                        tap_callback,
                        raw_addr as *mut c_void,
                    )
                };

                if port.is_null() {
                    let _ = tx.send(Err(
                        "Không tạo được CGEventTap (thiếu quyền Accessibility hoặc bị chặn)",
                    ));
                    return;
                }

                let source = unsafe { cf_mach_port_create_run_loop_source(null_mut(), port, 0) };
                if source.is_null() {
                    unsafe {
                        cf_mach_port_invalidate(port);
                        cf_release(port);
                    }
                    let _ = tx.send(Err("Không tạo được CFRunLoopSource cho CGEventTap"));
                    return;
                }

                unsafe {
                    let rl = cf_run_loop_get_current();
                    let inject_src = cg_event_source_create(K_CG_EVENT_SOURCE_STATE_PRIVATE);
                    // Giữ thêm 1 tham chiếu cho `SharedState` để `drop` dùng an toàn sau khi luồng thoát.
                    cf_retain(port);
                    cf_retain(rl);
                    shared_thread.tap_port.store(port, Ordering::Release);
                    shared_thread.run_loop.store(rl, Ordering::Release);
                    shared_thread
                        .inject_source
                        .store(inject_src, Ordering::Release);
                    cf_run_loop_add_source(rl, source, K_CF_RUN_LOOP_COMMON_MODES);
                    cg_event_tap_enable(port, true);
                    let _ = tx.send(Ok(()));
                    cf_run_loop_run();

                    let src = shared_thread
                        .inject_source
                        .swap(null_mut(), Ordering::AcqRel);
                    if !src.is_null() {
                        cf_release(src);
                    }
                    cf_mach_port_invalidate(port);
                    cf_release(source);
                    cf_release(port);
                }
            })
            .map_err(|_| "Không khởi tạo được luồng CGEventTap")?;

        match rx.recv() {
            Ok(Ok(())) => Ok(Self {
                shared,
                raw_ptr_addr: AtomicUsize::new(raw_addr),
                thread: Some(handle),
            }),
            Ok(Err(e)) => {
                let _ = handle.join();
                unsafe {
                    drop(Arc::from_raw(raw_addr as *const SharedState));
                }
                Err(e)
            }
            Err(_) => {
                let _ = handle.join();
                unsafe {
                    drop(Arc::from_raw(raw_addr as *const SharedState));
                }
                Err("Luồng CGEventTap thoát bất ngờ")
            }
        }
    }

    pub fn set_trusted(&self, trusted: bool) {
        self.shared.trusted.store(trusted, Ordering::Release);
    }

    pub fn set_config(&self, cfg: EngineConfig) {
        lock_session_recover(&self.shared.session).set_config(cfg);
    }

    pub fn add_macro(&self, trigger: &str, expansion: &str) {
        lock_session_recover(&self.shared.session).add_macro(trigger, expansion);
    }

    pub fn replace_macros(&self, items: Vec<(String, String)>) {
        lock_session_recover(&self.shared.session).replace_macros(items);
    }

    pub fn set_session_options(&self, options: SessionOptions) {
        lock_session_recover(&self.shared.session).set_options(options);
    }

    pub fn replace_word_overrides(&self, items: Vec<(String, Winner)>) {
        lock_session_recover(&self.shared.session).replace_word_overrides(items);
    }

    pub fn replace_app_states(&self, items: HashMap<String, bool>, base_enabled: bool) {
        lock_session_recover(&self.shared.session).replace_app_states(items, base_enabled);
    }

    pub fn set_raw_entry(&self, active: bool) {
        lock_session_recover(&self.shared.session).set_raw_entry(active);
    }

    pub fn set_current_app(&self, app_id: String) -> Option<bool> {
        match lock_session_recover(&self.shared.session)
            .handle(SessionEvent::FocusChanged { app_id })
        {
            SessionAction::ToggledEnabled(enabled) => Some(enabled),
            _ => None,
        }
    }

    pub fn set_secure_input(&self, active: bool) {
        lock_session_recover(&self.shared.session).handle(SessionEvent::SecureInputChanged(active));
    }

    pub fn set_external_ime(&self, active: bool) {
        lock_session_recover(&self.shared.session).handle(SessionEvent::ExternalImeChanged(active));
    }

    pub fn set_inject_vk(&self, vk: u16) {
        self.shared.inject_vk.store(vk, Ordering::Relaxed);
    }

    pub fn is_disabled_by_timeout(&self) -> bool {
        self.shared.disabled_by_timeout.load(Ordering::Acquire)
    }

    pub fn callback_stats(&self) -> CallbackStats {
        let Ok(list) = self.shared.latencies_ns.lock() else {
            return CallbackStats::default();
        };
        if list.is_empty() {
            return CallbackStats::default();
        }
        let mut sorted = list.clone();
        sorted.sort_unstable();
        let count = sorted.len();
        let median_ns = sorted[count / 2];
        let p99_ns = sorted[(count * 99) / 100];
        let max_ns = *sorted.last().unwrap_or(&0);
        CallbackStats {
            count,
            median_ns,
            p99_ns,
            max_ns,
        }
    }
}

impl Drop for MacOsTap {
    fn drop(&mut self) {
        self.shared.trusted.store(false, Ordering::Release);
        let port = self.shared.tap_port.load(Ordering::Acquire) as CfMachPortRef;
        if !port.is_null() {
            unsafe { cg_event_tap_enable(port, false) };
        }
        let rl = self.shared.run_loop.load(Ordering::Acquire) as CfRunLoopRef;
        if !rl.is_null() {
            unsafe { cf_run_loop_stop(rl) };
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        let port = self.shared.tap_port.swap(null_mut(), Ordering::AcqRel) as CfMachPortRef;
        if !port.is_null() {
            unsafe { cf_release(port) };
        }
        let rl = self.shared.run_loop.swap(null_mut(), Ordering::AcqRel) as CfRunLoopRef;
        if !rl.is_null() {
            unsafe { cf_release(rl) };
        }
        let addr = self.raw_ptr_addr.swap(0, Ordering::AcqRel);
        if addr != 0 {
            unsafe {
                drop(Arc::from_raw(addr as *const SharedState));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poisoned_mutex_recovers_clean_session() {
        let mutex = Mutex::new(Session::new(EngineConfig::default()));
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let mut guard = mutex.lock().unwrap();
            guard.handle(SessionEvent::Char('v'));
            panic!("simulated panic while holding session lock");
        }));
        assert!(mutex.is_poisoned());

        let mut recovered = lock_session_recover(&mutex);
        assert!(!mutex.is_poisoned());
        // Bộ đệm đã được tạo lại sạch từ cấu hình
        assert!(matches!(
            recovered.handle(SessionEvent::Char('a')),
            SessionAction::PassThrough
        ));
    }

    #[test]
    fn drop_after_tap_thread_exits_releases_retained_refs_safely() {
        let shared = Arc::new(SharedState {
            session: Mutex::new(Session::new(EngineConfig::default())),
            latencies_ns: Mutex::new(Vec::new()),
            timeout_history: Mutex::new(Vec::new()),
            tap_port: AtomicPtr::new(null_mut()),
            run_loop: AtomicPtr::new(null_mut()),
            inject_source: AtomicPtr::new(null_mut()),
            inject_vk: AtomicU16::new(DEFAULT_UNICODE_KEYCODE),
            trusted: AtomicBool::new(true),
            disabled_by_timeout: AtomicBool::new(false),
            on_notice: Box::new(|_| {}),
        });
        let raw_addr = Arc::into_raw(Arc::clone(&shared)) as usize;
        let (tx_ready, rx_ready) = mpsc::channel::<()>();
        let exited = Arc::new(AtomicBool::new(false));
        let exited_t = Arc::clone(&exited);
        let shared_t = Arc::clone(&shared);

        let handle = thread::spawn(move || {
            unsafe {
                let rl = cf_run_loop_get_current();
                cf_retain(rl);
                shared_t.run_loop.store(rl, Ordering::Release);
                // Mô phỏng luồng tự dừng và thoát trước khi `MacOsTap::drop` chạy.
                cf_run_loop_stop(rl);
            }
            exited_t.store(true, Ordering::Release);
            let _ = tx_ready.send(());
        });

        rx_ready.recv().unwrap();
        while !exited.load(Ordering::Acquire) {
            thread::yield_now();
        }

        let tap = MacOsTap {
            shared: Arc::clone(&shared),
            raw_ptr_addr: AtomicUsize::new(raw_addr),
            thread: Some(handle),
        };
        assert!(!shared.run_loop.load(Ordering::Acquire).is_null());
        drop(tap);
        assert!(shared.run_loop.load(Ordering::Acquire).is_null());
    }
}
