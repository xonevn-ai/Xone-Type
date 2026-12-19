//! Vòng lặp `CGEventTap` trên luồng riêng với `CFRunLoop`, tự bật lại khi bị tắt.

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use xone_ime_core::EngineConfig;
use xone_session::{Session, SessionAction, SessionEvent};

use crate::ffi::{
    cf_mach_port_create_run_loop_source, cf_mach_port_invalidate, cf_release,
    cf_run_loop_add_source, cf_run_loop_get_current, cf_run_loop_run, cf_run_loop_stop,
    cg_event_get_flags, cg_event_tap_create, cg_event_tap_enable, CfMachPortRef, CfRunLoopRef,
    CgEventMask, CgEventRef, CgEventTapProxy, K_CF_RUN_LOOP_COMMON_MODES, K_CG_EVENT_FLAGS_CHANGED,
    K_CG_EVENT_KEY_DOWN, K_CG_EVENT_LEFT_MOUSE_DOWN, K_CG_EVENT_OTHER_MOUSE_DOWN,
    K_CG_EVENT_RIGHT_MOUSE_DOWN, K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT,
    K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT, K_CG_EVENT_TAP_OPTION_DEFAULT,
    K_CG_HEAD_INSERT_EVENT_TAP, K_CG_SESSION_EVENT_TAP,
};
use crate::hotkey::{flags_to_modifiers, key_down_to_session_event};
use crate::inject::{is_self_injected, post_replace};
use crate::permission::is_accessibility_trusted;
use crate::secure::is_secure_input_enabled;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StatusSnapshot {
    pub enabled: bool,
    pub accessibility_trusted: bool,
    pub secure_input: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CallbackStats {
    pub count: usize,
    pub median_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
}

const MAX_LATENCY_SAMPLES: usize = 4096;

struct SharedState {
    session: Mutex<Session>,
    latencies_ns: Mutex<Vec<u64>>,
    tap_port: AtomicPtr<c_void>,
    run_loop: AtomicPtr<c_void>,
    last_secure: AtomicBool,
    on_status: Box<dyn Fn(StatusSnapshot) + Send + Sync>,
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

    fn emit_status(&self, enabled: bool, secure: bool) {
        (self.on_status)(StatusSnapshot {
            enabled,
            accessibility_trusted: is_accessibility_trusted(),
            secure_input: secure,
        });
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

    // SAFETY: `user_info` là con trỏ thô trỏ tới `Arc<SharedState>` còn sống trong suốt vòng đời tap.
    let shared = unsafe { &*(user_info as *const SharedState) };

    let result = catch_unwind(AssertUnwindSafe(|| -> CgEventRef {
        let t0 = Instant::now();

        if event_type == K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT
            || event_type == K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT
        {
            let port = shared.tap_port.load(Ordering::Acquire) as CfMachPortRef;
            if !port.is_null() {
                unsafe { cg_event_tap_enable(port, true) };
            }
            if let Ok(mut session) = shared.session.lock() {
                session.reset();
            }
            return event;
        }

        if event.is_null() {
            return event;
        }

        if unsafe { is_self_injected(event) } {
            return event;
        }

        let secure_now = is_secure_input_enabled();
        let prev_secure = shared.last_secure.swap(secure_now, Ordering::AcqRel);
        if secure_now != prev_secure {
            if let Ok(mut session) = shared.session.lock() {
                session.handle(SessionEvent::SecureInputChanged(secure_now));
                shared.emit_status(session.config().enabled, secure_now);
            }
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
            let Ok(mut session) = shared.session.lock() else {
                return event;
            };
            session.handle(session_event)
        };

        let out_event = match action {
            SessionAction::PassThrough => event,
            SessionAction::ToggledEnabled(enabled) => {
                shared.emit_status(enabled, secure_now);
                event
            }
            SessionAction::Replace {
                delete,
                insert,
                consume,
            } => {
                unsafe { post_replace(proxy, delete, &insert) };
                if consume {
                    null_mut()
                } else {
                    event
                }
            }
        };

        let elapsed = t0.elapsed().as_nanos() as u64;
        shared.record_latency(elapsed);
        out_event
    }));

    match result {
        Ok(ev) => ev,
        Err(_) => {
            if let Ok(mut session) = shared.session.lock() {
                session.reset();
            }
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
        on_status: Box<dyn Fn(StatusSnapshot) + Send + Sync>,
    ) -> Result<Self, &'static str> {
        let shared = Arc::new(SharedState {
            session: Mutex::new(Session::new(cfg)),
            latencies_ns: Mutex::new(Vec::with_capacity(MAX_LATENCY_SAMPLES)),
            tap_port: AtomicPtr::new(null_mut()),
            run_loop: AtomicPtr::new(null_mut()),
            last_secure: AtomicBool::new(is_secure_input_enabled()),
            on_status,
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
                    shared_thread.tap_port.store(port, Ordering::Release);
                    shared_thread.run_loop.store(rl, Ordering::Release);
                    cf_run_loop_add_source(rl, source, K_CF_RUN_LOOP_COMMON_MODES);
                    cg_event_tap_enable(port, true);
                    let _ = tx.send(Ok(()));
                    cf_run_loop_run();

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

    pub fn set_config(&self, cfg: EngineConfig) {
        if let Ok(mut session) = self.shared.session.lock() {
            session.set_config(cfg);
            let secure = self.shared.last_secure.load(Ordering::Acquire);
            self.shared.emit_status(cfg.enabled, secure);
        }
    }

    pub fn set_current_app(&self, app_id: String) {
        if let Ok(mut session) = self.shared.session.lock() {
            session.handle(SessionEvent::FocusChanged { app_id });
        }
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
        let rl = self.shared.run_loop.load(Ordering::Acquire) as CfRunLoopRef;
        if !rl.is_null() {
            unsafe { cf_run_loop_stop(rl) };
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        let addr = self.raw_ptr_addr.swap(0, Ordering::AcqRel);
        if addr != 0 {
            unsafe {
                drop(Arc::from_raw(addr as *const SharedState));
            }
        }
    }
}
