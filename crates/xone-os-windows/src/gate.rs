//! Cổng thứ tự giữa phím thật và chữ tự chèn (thuần, có test, chạy trên mọi OS).
//!
//! Vấn đề: callback LL chỉ nuốt phím rồi đẩy lô chèn cho luồng `xone-injector` gọi `SendInput`.
//! Phím thật tới sau phải tới ứng dụng SAU lô đó.
//!
//! Cơ chế: đếm số NÉT đã chèn mà hook CHƯA thấy đi qua (`outstanding`). Mọi nét tự chèn cũng đi
//! qua chính hook này (mang dấu XONE) theo đúng thứ tự hàng đợi nhập liệu của Windows (RIT). Khi
//! hook xử lý một phím thật:
//! - `outstanding == 0`: mọi nét đã chèn đã đi qua hook, tức đã đứng TRƯỚC phím này trong hàng
//!   đợi → cho phím đi thẳng.
//! - `outstanding > 0`: còn nét chưa đi qua (đang nằm sau phím này trong RIT, hoặc chưa gửi) →
//!   nuốt phím và phát lại qua CÙNG hàng đợi chèn, nên nó tới sau.
//!
//! Chỉ luồng hook tăng `outstanding` (khi đẩy lô) và giảm (khi thấy nét có dấu), nên giữa "kiểm"
//! và "thêm vào hàng đợi" không có khe hở. Luồng chèn chỉ báo khi `SendInput` nhận THIẾU nét
//! (trừ đi số nét không bao giờ tới) hoặc bỏ lô thuộc thế hệ cũ.
//!
//! An toàn: nếu `outstanding > 0` quá `STALL_MS` (luồng chèn chết/kẹt), hoặc `SendInput` nhận thiếu
//! nét, cổng chuyển sang "đi thẳng" trong `BYPASS_MS`: xoá bộ đệm, không nuốt phím nào, tăng thế hệ
//! để luồng chèn bỏ các lô cũ còn tồn.

/// Còn nét chưa đi qua lâu hơn mức này thì coi như luồng chèn chết/kẹt.
pub const STALL_MS: u64 = 200;
/// Thời gian cho phím đi thẳng sau sự cố.
pub const BYPASS_MS: u64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    /// Không còn nét nào chưa đi qua: phím được đi thẳng (hoặc được chèn ngay).
    Clear,
    /// Còn nét chưa đi qua: phím phải xếp hàng sau.
    Busy,
    /// Đang trong thời gian đi thẳng sau sự cố: không xử lý, không nuốt.
    Bypass,
}

#[derive(Debug, Default)]
pub struct Gate {
    outstanding: u64,
    /// Thời điểm `outstanding` chuyển từ 0 lên > 0.
    busy_since_ms: Option<u64>,
    bypass_until_ms: Option<u64>,
    epoch: u64,
    /// Cần xoá bộ đệm phiên ở lần xử lý tới (sau sự cố).
    reset_requested: bool,
}

impl Gate {
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn outstanding(&self) -> u64 {
        self.outstanding
    }

    /// Trạng thái cho một phím thật tới lúc `now_ms`. Tự chuyển sang `Bypass` khi kẹt quá lâu.
    pub fn state(&mut self, now_ms: u64) -> GateState {
        if let Some(until) = self.bypass_until_ms {
            if now_ms < until {
                return GateState::Bypass;
            }
            self.bypass_until_ms = None;
        }
        if self.outstanding == 0 {
            return GateState::Clear;
        }
        let since = self.busy_since_ms.unwrap_or(now_ms);
        if now_ms.saturating_sub(since) > STALL_MS {
            self.trip(now_ms);
            return GateState::Bypass;
        }
        GateState::Busy
    }

    /// Đã đẩy một lô `steps` nét vào hàng đợi; trả về thế hệ gắn cho lô.
    pub fn on_enqueue(&mut self, steps: usize, now_ms: u64) -> u64 {
        if steps > 0 && self.outstanding == 0 {
            self.busy_since_ms = Some(now_ms);
        }
        self.outstanding += steps as u64;
        self.epoch
    }

    /// Hook vừa thấy một nét có dấu XONE đi qua.
    pub fn on_injected_seen(&mut self, now_ms: u64) {
        self.outstanding = self.outstanding.saturating_sub(1);
        if self.outstanding == 0 {
            self.busy_since_ms = None;
        } else {
            // Còn đang chảy: tính lại mốc kẹt từ nét gần nhất.
            self.busy_since_ms = Some(now_ms);
        }
    }

    /// Luồng chèn báo: lô thế hệ `epoch` có `expected` nét, `SendInput` nhận `sent`.
    pub fn on_sent(&mut self, epoch: u64, expected: usize, sent: usize, now_ms: u64) {
        if epoch != self.epoch {
            return;
        }
        if sent < expected {
            let missing = (expected - sent) as u64;
            self.outstanding = self.outstanding.saturating_sub(missing);
            self.trip(now_ms);
        }
    }

    /// Luồng chèn bỏ một lô thuộc thế hệ cũ (không gửi): không ảnh hưởng bộ đếm hiện tại.
    pub fn is_current(&self, epoch: u64) -> bool {
        epoch == self.epoch
    }

    /// Không đẩy được vào hàng đợi (luồng chèn đã chết).
    pub fn on_enqueue_failed(&mut self, now_ms: u64) {
        self.trip(now_ms);
    }

    /// Lấy và xoá cờ "cần xoá bộ đệm".
    pub fn take_reset_request(&mut self) -> bool {
        std::mem::take(&mut self.reset_requested)
    }

    fn trip(&mut self, now_ms: u64) {
        self.epoch += 1;
        self.outstanding = 0;
        self.busy_since_ms = None;
        self.bypass_until_ms = Some(now_ms + BYPASS_MS);
        self.reset_requested = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_until_something_is_enqueued() {
        let mut g = Gate::default();
        assert_eq!(g.state(0), GateState::Clear);
        g.on_enqueue(4, 0);
        assert_eq!(g.state(1), GateState::Busy);
    }

    #[test]
    fn clear_only_after_every_injected_stroke_passed_the_hook() {
        let mut g = Gate::default();
        g.on_enqueue(3, 0);
        g.on_injected_seen(1);
        g.on_injected_seen(1);
        assert_eq!(g.state(2), GateState::Busy, "còn 1 nét chưa đi qua");
        g.on_injected_seen(2);
        assert_eq!(g.state(3), GateState::Clear);
    }

    #[test]
    fn a_key_queued_behind_keeps_the_gate_busy_until_it_passes() {
        // Phím thật tới khi còn lô chờ: phát lại 1 nét → cũng phải đi qua hook rồi mới Clear.
        let mut g = Gate::default();
        g.on_enqueue(4, 0);
        assert_eq!(g.state(1), GateState::Busy);
        g.on_enqueue(1, 1);
        for _ in 0..4 {
            g.on_injected_seen(2);
        }
        assert_eq!(g.state(2), GateState::Busy);
        g.on_injected_seen(3);
        assert_eq!(g.state(3), GateState::Clear);
    }

    #[test]
    fn stalled_injector_switches_to_bypass_then_recovers() {
        let mut g = Gate::default();
        let e0 = g.on_enqueue(2, 0);
        assert_eq!(g.state(STALL_MS), GateState::Busy);
        assert_eq!(g.state(STALL_MS + 1), GateState::Bypass);
        assert!(g.take_reset_request());
        assert!(!g.take_reset_request());
        assert!(!g.is_current(e0), "lô cũ phải bị bỏ");
        assert_eq!(g.state(STALL_MS + 1 + BYPASS_MS - 1), GateState::Bypass);
        assert_eq!(g.state(STALL_MS + 1 + BYPASS_MS), GateState::Clear);
    }

    #[test]
    fn short_send_input_trips_bypass_and_does_not_wait_forever() {
        let mut g = Gate::default();
        let e = g.on_enqueue(6, 0);
        g.on_sent(e, 6, 2, 1);
        assert_eq!(g.outstanding(), 0);
        assert_eq!(g.state(2), GateState::Bypass);
        assert!(g.take_reset_request());
    }

    #[test]
    fn report_from_old_epoch_is_ignored() {
        let mut g = Gate::default();
        let old = g.on_enqueue(2, 0);
        g.on_enqueue_failed(1);
        let new = g.on_enqueue(3, 2_000);
        assert_ne!(old, new);
        g.on_sent(old, 2, 0, 2_001);
        assert_eq!(g.outstanding(), 3);
    }

    #[test]
    fn steady_stream_is_not_mistaken_for_a_stall() {
        // Giữ phím cho lặp: lô nối lô, mỗi nét đi qua đều đặn dưới STALL_MS.
        let mut g = Gate::default();
        let mut t = 0;
        for _ in 0..150 {
            g.on_enqueue(4, t);
            for _ in 0..4 {
                t += 10;
                g.on_injected_seen(t);
                assert_ne!(g.state(t), GateState::Bypass);
            }
        }
        assert_eq!(g.state(t), GateState::Clear);
    }

    #[test]
    fn enqueue_failure_bypasses() {
        let mut g = Gate::default();
        g.on_enqueue_failed(10);
        assert_eq!(g.state(11), GateState::Bypass);
    }
}
