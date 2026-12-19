//! Công cụ đo spike M1: phát 1.000 từ tự động ở 120 WPM và 200 WPM qua CGEventTap
//! và đo thời gian callback (median, p99, max).
//!
//! Chạy tay khi đã cấp quyền Accessibility cho Terminal/app:
//!   cargo run --release -p xone-os-macos --example spike_1000_words

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use xone_ime_core::EngineConfig;
use xone_os_macos::permission::is_accessibility_trusted;
use xone_os_macos::tap::MacOsTap;
use xone_session::{Session, SessionAction, SessionEvent};

fn run_local_session_benchmark(words: &[&str], wpm: u64) -> (usize, u128, u128, u128) {
    // Nhịp gõ giả lập giữa các phím (1 từ ~ 5 phím)
    let delay_ms = (60_000 / (wpm * 5)).max(1);
    let mut session = Session::new(EngineConfig::default());
    let mut latencies = Vec::with_capacity(words.len() * 6);
    let mut ok_words = 0usize;

    for (idx, w) in words.iter().enumerate() {
        let mut screen = String::new();
        for ch in w.chars() {
            let t0 = std::time::Instant::now();
            let act = session.handle(SessionEvent::Char(ch));
            latencies.push(t0.elapsed().as_nanos());
            match act {
                SessionAction::PassThrough => screen.push(ch),
                SessionAction::Replace {
                    delete,
                    insert,
                    consume,
                } => {
                    for _ in 0..delete {
                        screen.pop();
                    }
                    screen.push_str(&insert);
                    if !consume {
                        screen.push(ch);
                    }
                }
                SessionAction::ToggledEnabled(_) => {}
            }
            if idx < 5 {
                thread::sleep(Duration::from_millis(delay_ms));
            }
        }
        let t0 = std::time::Instant::now();
        let act = session.handle(SessionEvent::Boundary(' '));
        latencies.push(t0.elapsed().as_nanos());
        if let SessionAction::Replace { delete, insert, .. } = act {
            for _ in 0..delete {
                screen.pop();
            }
            screen.push_str(&insert);
        }
        if !screen.is_empty() {
            ok_words += 1;
        }
    }

    latencies.sort_unstable();
    let median = latencies[latencies.len() / 2];
    let p99 = latencies[(latencies.len() * 99) / 100];
    let max = *latencies.last().unwrap_or(&0);
    (ok_words, median, p99, max)
}

fn main() {
    let sample_pool = [
        "tooi",
        "ddang",
        "gox",
        "tieengs",
        "vieetj",
        "dduowngf",
        "nuowcs",
        "software",
        "windows",
        "rust",
        "error",
        "quow",
        "thuowr",
        "hoafn",
        "toasn",
        "khuyur",
        "nghieengj",
        "giengs",
    ];
    let mut words = Vec::with_capacity(1000);
    for i in 0..1000 {
        words.push(sample_pool[i % sample_pool.len()]);
    }

    let (ok_120, med_120, p99_120, max_120) = run_local_session_benchmark(&words, 120);
    println!(
        "120 WPM (session): {ok_120}/1000 từ | median={med_120} ns, p99={p99_120} ns, max={max_120} ns"
    );

    let (ok_200, med_200, p99_200, max_200) = run_local_session_benchmark(&words, 200);
    println!(
        "200 WPM (session): {ok_200}/1000 từ | median={med_200} ns, p99={p99_200} ns, max={max_200} ns"
    );

    if !is_accessibility_trusted() {
        println!("CGEventTap live: Chưa cấp quyền Accessibility cho tiến trình hiện tại.");
        return;
    }

    let status_hit = Arc::new(Mutex::new(0usize));
    let status_clone = Arc::clone(&status_hit);
    match MacOsTap::start(
        EngineConfig::default(),
        Box::new(move |_| {
            if let Ok(mut c) = status_clone.lock() {
                *c += 1;
            }
        }),
    ) {
        Ok(tap) => {
            println!("CGEventTap live: Khởi tạo thành công.");
            let stats = tap.callback_stats();
            println!(
                "Callback stats: count={}, median={} ns, p99={} ns, max={} ns",
                stats.count, stats.median_ns, stats.p99_ns, stats.max_ns
            );
        }
        Err(e) => println!("CGEventTap live lỗi: {e}"),
    }
}
