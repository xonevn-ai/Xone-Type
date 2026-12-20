//! Thống kê thời gian xử lý trong callback (chỉ số đo, không chứa phím).

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CallbackStats {
    pub count: usize,
    pub median_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
}

pub const MAX_LATENCY_SAMPLES: usize = 16_384;

/// Vòng đệm số đo cố định; không cấp phát trong callback sau khi tạo.
pub struct LatencyRing {
    buf: Vec<u64>,
    next: usize,
    filled: bool,
}

impl Default for LatencyRing {
    fn default() -> Self {
        Self {
            buf: vec![0; MAX_LATENCY_SAMPLES],
            next: 0,
            filled: false,
        }
    }
}

impl LatencyRing {
    pub fn push(&mut self, ns: u64) {
        self.buf[self.next] = ns;
        self.next += 1;
        if self.next == self.buf.len() {
            self.next = 0;
            self.filled = true;
        }
    }

    pub fn clear(&mut self) {
        self.next = 0;
        self.filled = false;
    }

    pub fn stats(&self) -> CallbackStats {
        let len = if self.filled {
            self.buf.len()
        } else {
            self.next
        };
        if len == 0 {
            return CallbackStats::default();
        }
        let mut sorted = self.buf[..len].to_vec();
        sorted.sort_unstable();
        CallbackStats {
            count: len,
            median_ns: sorted[len / 2],
            p99_ns: sorted[((len * 99) / 100).min(len - 1)],
            max_ns: sorted[len - 1],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_reports_median_and_p99() {
        let mut r = LatencyRing::default();
        assert_eq!(r.stats(), CallbackStats::default());
        for i in 1..=100u64 {
            r.push(i);
        }
        let s = r.stats();
        assert_eq!(s.count, 100);
        assert_eq!(s.median_ns, 51);
        assert_eq!(s.p99_ns, 100);
        assert_eq!(s.max_ns, 100);
    }

    #[test]
    fn ring_wraps_without_growing() {
        let mut r = LatencyRing::default();
        for _ in 0..MAX_LATENCY_SAMPLES + 10 {
            r.push(7);
        }
        assert_eq!(r.stats().count, MAX_LATENCY_SAMPLES);
        r.clear();
        assert_eq!(r.stats().count, 0);
    }
}
