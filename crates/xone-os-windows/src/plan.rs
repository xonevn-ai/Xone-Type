//! Dựng danh sách nét phím cho MỘT lần `SendInput`: xoá lùi, chuỗi Unicode, rồi (nếu phiên
//! không nuốt phím) phát lại đúng phím gốc.
//!
//! Vì sao phát lại phím gốc thay vì để nó đi qua: trong `WH_KEYBOARD_LL`, phím gốc được giao
//! cho ứng dụng NGAY khi callback trả về, còn chuỗi `SendInput` chỉ vào hàng đợi sau đó. Để phím
//! gốc đi qua sẽ ra thứ tự "phím gốc → xoá → chèn", ngược với macOS (`CGEventTapPostEvent` chèn
//! trước sự kiện đang xử lý). Nuốt phím gốc rồi phát lại ở cuối giữ đúng thứ tự trong một lô.

use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stroke {
    /// Phím Backspace (`VK_BACK`).
    Backspace,
    /// Một đơn vị UTF-16 gửi bằng `KEYEVENTF_UNICODE`.
    Unicode(u16),
    /// Phát lại phím gốc theo mã phím ảo + mã quét.
    Vk { vk: u16, scan: u16, extended: bool },
}

impl Default for Stroke {
    fn default() -> Self {
        Stroke::Unicode(0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Step {
    pub stroke: Stroke,
    pub up: bool,
}

// Cho phép `Zeroizing<Vec<Step>>` xoá sạch nội dung khi giải phóng.
impl zeroize::DefaultIsZeroes for Step {}

/// Ký tự tạm: NARROW NO-BREAK SPACE. Không phải chữ, không phải dấu cách thường nên trình duyệt
/// không gợi ý theo nó.
pub const PLACEHOLDER: u16 = 0x202F;

/// Số nét tối đa một lần chèn; vượt quá thì cắt (lõi không sinh chuỗi dài như vậy khi gõ).
pub const MAX_STEPS: usize = 512;

/// Cách chèn, chọn theo ứng dụng (ADR-0002).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Strategy {
    /// Xoá lùi rồi chèn (mặc định).
    #[default]
    BackspaceThenInsert,
    /// Chèn ký tự tạm `U+202F` trước (nó THAY phần gợi ý nội tuyến đang bôi chọn, nếu có), rồi
    /// xoá lùi N+1 (ký tự tạm + N ký tự cần thay), rồi chèn chuỗi mới. Không đụng chữ sau con trỏ.
    /// Chỉ áp dụng khi N > 0.
    PlaceholderThenBackspace,
}

/// Danh sách nét theo thứ tự gửi. Phím phát lại chỉ có nét nhấn: nét nhả thật của người dùng
/// vẫn đi tới ứng dụng như bình thường.
pub fn plan_replace(delete: u8, insert: &str, replay: Option<Stroke>) -> Zeroizing<Vec<Step>> {
    plan_replace_with(Strategy::BackspaceThenInsert, delete, insert, replay)
}

pub fn plan_replace_with(
    strategy: Strategy,
    delete: u8,
    insert: &str,
    replay: Option<Stroke>,
) -> Zeroizing<Vec<Step>> {
    let mut steps: Zeroizing<Vec<Step>> = Zeroizing::new(Vec::with_capacity(
        delete as usize * 2 + insert.len() * 2 + 3,
    ));
    let placeholder = strategy == Strategy::PlaceholderThenBackspace && delete > 0;
    if placeholder {
        steps.push(Step {
            stroke: Stroke::Unicode(PLACEHOLDER),
            up: false,
        });
        steps.push(Step {
            stroke: Stroke::Unicode(PLACEHOLDER),
            up: true,
        });
    }
    let backspaces = delete as usize + usize::from(placeholder);
    for _ in 0..backspaces {
        steps.push(Step {
            stroke: Stroke::Backspace,
            up: false,
        });
        steps.push(Step {
            stroke: Stroke::Backspace,
            up: true,
        });
    }
    for unit in insert.encode_utf16() {
        // Ký tự ngoài BMP: gửi nhấn-nhả từng nửa cặp surrogate theo thứ tự; ứng dụng ghép
        // hai WM_CHAR liên tiếp.
        steps.push(Step {
            stroke: Stroke::Unicode(unit),
            up: false,
        });
        steps.push(Step {
            stroke: Stroke::Unicode(unit),
            up: true,
        });
    }
    if let Some(stroke) = replay {
        steps.push(Step { stroke, up: false });
    }
    steps.truncate(MAX_STEPS);
    steps
}

/// Khi `SendInput` chỉ nhận một phần lô: các nét NHẤN đã gửi mà nét NHẢ tương ứng chưa gửi.
/// Gửi bù các nét nhả này để không phím nào bị coi là đang giữ.
pub fn dangling_ups(sent: &[Step]) -> Vec<Step> {
    let mut held: Vec<Stroke> = Vec::new();
    for s in sent {
        if s.up {
            if let Some(i) = held.iter().rposition(|h| *h == s.stroke) {
                held.remove(i);
            }
        } else {
            held.push(s.stroke);
        }
    }
    held.into_iter()
        .rev()
        .map(|stroke| Step { stroke, up: true })
        .collect()
}

/// Áp một lệnh thay thế lên văn bản mô phỏng (dùng để tính kết quả kỳ vọng khi thử tự động).
/// `delete` tính theo ký tự Unicode, khớp cách lõi đếm.
pub fn apply_to_text(text: &mut String, delete: u8, insert: &str) {
    for _ in 0..delete {
        text.pop();
    }
    text.push_str(insert);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletes_come_before_unicode_and_replay_is_last() {
        let replay = Stroke::Vk {
            vk: 0x20,
            scan: 0x39,
            extended: false,
        };
        let s = plan_replace(2, "á", Some(replay));
        let kinds: Vec<_> = s.iter().map(|x| (x.stroke, x.up)).collect();
        assert_eq!(
            kinds,
            vec![
                (Stroke::Backspace, false),
                (Stroke::Backspace, true),
                (Stroke::Backspace, false),
                (Stroke::Backspace, true),
                (Stroke::Unicode(0x00E1), false),
                (Stroke::Unicode(0x00E1), true),
                (replay, false),
            ]
        );
    }

    #[test]
    fn placeholder_then_n_plus_one_backspaces_then_insert() {
        let s = plan_replace_with(Strategy::PlaceholderThenBackspace, 1, "đ", None);
        let downs: Vec<Stroke> = s.iter().filter(|x| !x.up).map(|x| x.stroke).collect();
        assert_eq!(
            downs,
            vec![
                Stroke::Unicode(PLACEHOLDER),
                Stroke::Backspace,
                Stroke::Backspace,
                Stroke::Unicode(0x0111),
            ]
        );
    }

    #[test]
    fn placeholder_only_when_something_is_deleted() {
        let s = plan_replace_with(Strategy::PlaceholderThenBackspace, 0, "a", None);
        assert!(s.iter().all(|x| x.stroke != Stroke::Unicode(PLACEHOLDER)));
        assert!(s.iter().all(|x| x.stroke != Stroke::Backspace));
    }

    /// Mô phỏng ô có phần gợi ý đang bôi chọn sau con trỏ: gõ ký tự thay phần chọn, xoá lùi xoá
    /// phần chọn (nếu có) hoặc 1 ký tự trước con trỏ.
    fn simulate(before: &str, selected: &str, after: &str, steps: &[Step]) -> String {
        let mut left: Vec<char> = before.chars().collect();
        let mut sel: Vec<char> = selected.chars().collect();
        for s in steps.iter().filter(|s| !s.up) {
            match s.stroke {
                Stroke::Unicode(u) => {
                    sel.clear();
                    left.push(char::from_u32(u as u32).unwrap());
                }
                Stroke::Backspace => {
                    if sel.is_empty() {
                        left.pop();
                    } else {
                        sel.clear();
                    }
                }
                Stroke::Vk { .. } => {}
            }
        }
        let mut out: String = left.into_iter().collect();
        out.extend(sel);
        out.push_str(after);
        out
    }

    #[test]
    fn placeholder_survives_inline_suggestion_where_backspace_fails() {
        // Ô địa chỉ: đã có "d", gợi ý "antri.com.vn" đang bôi chọn; lõi muốn thay "d" bằng "đ".
        let plain = plan_replace_with(Strategy::BackspaceThenInsert, 1, "đ", None);
        assert_eq!(simulate("d", "antri.com.vn", "", &plain), "dđ");
        let ph = plan_replace_with(Strategy::PlaceholderThenBackspace, 1, "đ", None);
        assert_eq!(simulate("d", "antri.com.vn", "", &ph), "đ");
    }

    #[test]
    fn placeholder_keeps_text_after_caret() {
        let ph = plan_replace_with(Strategy::PlaceholderThenBackspace, 2, "ặ", None);
        let out = simulate("TRUOC hoa", "", "c SAU", &ph);
        assert_eq!(out, "TRUOC hặc SAU");
        let placeholder = char::from_u32(PLACEHOLDER as u32).unwrap();
        assert!(!out.contains(placeholder));
    }

    #[test]
    fn dangling_ups_release_every_key_left_down() {
        let full = plan_replace(2, "đ", None);
        // Gửi được 3 nét: BS↓ BS↑ BS↓ → còn BS đang giữ.
        assert_eq!(
            dangling_ups(&full[..3]),
            vec![Step {
                stroke: Stroke::Backspace,
                up: true
            }]
        );
        assert!(dangling_ups(&full[..4]).is_empty());
        assert!(dangling_ups(&full).is_empty());
    }

    #[test]
    fn surrogate_pair_is_sent_in_order() {
        let s = plan_replace(0, "😀", None);
        let units: Vec<_> = s
            .iter()
            .filter(|x| !x.up)
            .map(|x| match x.stroke {
                Stroke::Unicode(u) => u,
                _ => 0,
            })
            .collect();
        assert_eq!(units, vec![0xD83D, 0xDE00]);
        assert_eq!(s.len(), 4);
    }

    #[test]
    fn plan_is_capped() {
        let long = "a".repeat(1000);
        assert_eq!(plan_replace(255, &long, None).len(), MAX_STEPS);
    }

    #[test]
    fn apply_to_text_counts_chars_not_bytes() {
        let mut t = String::from("hoă");
        apply_to_text(&mut t, 1, "ặ");
        assert_eq!(t, "hoặ");
    }
}
