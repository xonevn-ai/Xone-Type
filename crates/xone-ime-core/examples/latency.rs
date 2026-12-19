use std::hint::black_box;
use std::time::Instant;
use xone_ime_core::compose::compose;
use xone_ime_core::config::EngineConfig;

fn measure_word(word: &str, cfg: &EngineConfig, rounds: usize) -> (u128, u128) {
    let chars: Vec<char> = word.chars().collect();
    let mut samples = Vec::with_capacity(rounds);

    // Warmup
    for _ in 0..200 {
        for len in 1..=chars.len() {
            black_box(compose(black_box(&chars[..len]), cfg));
        }
    }

    for _ in 0..rounds {
        for len in 1..=chars.len() {
            let t0 = Instant::now();
            black_box(compose(black_box(&chars[..len]), cfg));
            samples.push(t0.elapsed().as_nanos());
        }
    }

    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    let p99 = samples[(samples.len() * 99) / 100];
    (median, p99)
}

fn main() {
    let cfg = EngineConfig::default();
    let long_a = "a".repeat(32);
    let words = [
        "nghieengj",
        "thuowngf",
        "software",
        "khuyur",
        "internationalization",
        long_a.as_str(),
    ];

    let mut max_median = 0u128;
    for w in words {
        let label = if w.len() > 24 { "a*32" } else { w };
        let (median, p99) = measure_word(w, &cfg, 2000);
        if median > max_median {
            max_median = median;
        }
        println!("{label:<22} median={median:>6} ns   p99={p99:>6} ns");
    }
    println!(
        "max_median={max_median} ns ({:.2} us)",
        max_median as f64 / 1000.0
    );
}
