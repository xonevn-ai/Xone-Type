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
    /// Phím Delete (`VK_DELETE`): bỏ phần gợi ý đang được bôi chọn sau con trỏ.
    ForwardDelete,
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

/// Số nét tối đa một lần chèn; vượt quá thì cắt (lõi không sinh chuỗi dài như vậy khi gõ).
pub const MAX_STEPS: usize = 512;

/// Cách chèn, chọn theo ứng dụng (ADR-0002).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Strategy {
    /// Xoá lùi rồi chèn (mặc định).
    #[default]
    BackspaceThenInsert,
    /// Gửi Delete trước để bỏ phần gợi ý nội tuyến đang bôi chọn (ô địa chỉ trình duyệt), rồi
    /// mới xoá lùi. CHỈ dùng khi biết con trỏ ở cuối ô: giữa văn bản, Delete xoá mất ký tự sau.
    DeleteSuggestionFirst,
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
    if strategy == Strategy::DeleteSuggestionFirst && delete > 0 {
        steps.push(Step {
            stroke: Stroke::ForwardDelete,
            up: false,
        });
        steps.push(Step {
            stroke: Stroke::ForwardDelete,
            up: true,
        });
    }
    for _ in 0..delete {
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
    fn delete_suggestion_first_only_when_something_is_deleted() {
        let s = plan_replace_with(Strategy::DeleteSuggestionFirst, 1, "đ", None);
        assert_eq!(s[0].stroke, Stroke::ForwardDelete);
        assert_eq!(s[2].stroke, Stroke::Backspace);
        let s = plan_replace_with(Strategy::DeleteSuggestionFirst, 0, "a", None);
        assert!(s.iter().all(|x| x.stroke != Stroke::ForwardDelete));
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
