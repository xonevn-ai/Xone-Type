//! Chèn phím xoá và chuỗi Unicode qua `CGEventTapPostEvent` với dấu riêng `kCGEventSourceUserData`
//! và cờ bổ trợ đặt bằng 0.

use zeroize::Zeroizing;

use crate::ffi::{
    cf_release, cg_event_create_keyboard_event, cg_event_get_integer_value_field,
    cg_event_keyboard_set_unicode_string, cg_event_set_flags, cg_event_set_integer_value_field,
    cg_event_tap_post_event, CgEventRef, CgEventSourceRef, CgEventTapProxy,
    K_CG_EVENT_SOURCE_USER_DATA, K_CG_KEYBOARD_EVENT_AUTOREPEAT,
};

pub const XONE_EVENT_TAG: i64 = 0x584F_4E45_5459_5045;
/// Mã phím mang chuỗi Unicode khi chèn: `kVK_ISO_Section` (phím `§` của bàn phím ISO).
///
/// Đo trên macOS bằng `spike_1000_words --inject-vk`:
/// - Mã `0x7F` và `0xFF`: macOS bỏ sự kiện, chữ chèn không tới cửa sổ.
/// - Mã `0` là phím `A`, có thể trùng phím người dùng đang giữ khi gõ gối.
/// - `0x0A` tới cửa sổ đầy đủ và không trùng phím chữ, số hay dấu cách.
pub const DEFAULT_UNICODE_KEYCODE: u16 = 0x0A;
const VK_DELETE: u16 = 0x33;
const MAX_UTF16_CHUNK: usize = 20;

/// Kiểm tra xem sự kiện có phải do chính XONE Type chèn hay không.
///
/// # Safety
/// `event` phải là con trỏ `CGEventRef` hợp lệ.
pub unsafe fn is_self_injected(event: CgEventRef) -> bool {
    cg_event_get_integer_value_field(event, K_CG_EVENT_SOURCE_USER_DATA) == XONE_EVENT_TAG
}

/// Chia slice UTF-16 thành các đoạn <= 20 code units, tuyệt đối không cắt giữa cặp surrogate.
pub fn split_utf16_chunks(utf16: &[u16]) -> Vec<&[u16]> {
    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < utf16.len() {
        let mut end = (start + MAX_UTF16_CHUNK).min(utf16.len());
        if end < utf16.len() {
            let last = utf16[end - 1];
            if (0xD800..=0xDBFF).contains(&last) && end > start + 1 {
                end -= 1;
            }
        }
        chunks.push(&utf16[start..end]);
        start = end;
    }
    chunks
}

/// Gửi `delete` phím Backspace rồi chèn chuỗi `insert` qua `CGEventTapPostEvent(proxy, ...)`.
/// Mọi sự kiện tự chèn đều đặt cờ bổ trợ bằng 0 để không thừa hưởng Shift/phím đang giữ.
///
/// # Safety
/// `proxy` phải là `CGEventTapProxy` hợp lệ từ callback `CGEventTap`.
pub unsafe fn post_replace(
    proxy: CgEventTapProxy,
    source: CgEventSourceRef,
    unicode_vk: u16,
    delete: u8,
    insert: &str,
) {
    for _ in 0..delete {
        post_key_tap(proxy, source, VK_DELETE);
    }

    if !insert.is_empty() {
        let utf16: Zeroizing<Vec<u16>> = Zeroizing::new(insert.encode_utf16().collect());
        for chunk in split_utf16_chunks(&utf16) {
            let down = cg_event_create_keyboard_event(source, unicode_vk, true);
            if !down.is_null() {
                cg_event_set_flags(down, 0);
                cg_event_set_integer_value_field(down, K_CG_KEYBOARD_EVENT_AUTOREPEAT, 0);
                cg_event_set_integer_value_field(down, K_CG_EVENT_SOURCE_USER_DATA, XONE_EVENT_TAG);
                cg_event_keyboard_set_unicode_string(down, chunk.len(), chunk.as_ptr());
                cg_event_tap_post_event(proxy, down);
                cf_release(down);
            }

            let up = cg_event_create_keyboard_event(source, unicode_vk, false);
            if !up.is_null() {
                cg_event_set_flags(up, 0);
                cg_event_set_integer_value_field(up, K_CG_KEYBOARD_EVENT_AUTOREPEAT, 0);
                cg_event_set_integer_value_field(up, K_CG_EVENT_SOURCE_USER_DATA, XONE_EVENT_TAG);
                cg_event_keyboard_set_unicode_string(up, chunk.len(), chunk.as_ptr());
                cg_event_tap_post_event(proxy, up);
                cf_release(up);
            }
        }
    }
}

unsafe fn post_key_tap(proxy: CgEventTapProxy, source: CgEventSourceRef, keycode: u16) {
    let down = cg_event_create_keyboard_event(source, keycode, true);
    if !down.is_null() {
        cg_event_set_flags(down, 0);
        cg_event_set_integer_value_field(down, K_CG_KEYBOARD_EVENT_AUTOREPEAT, 0);
        cg_event_set_integer_value_field(down, K_CG_EVENT_SOURCE_USER_DATA, XONE_EVENT_TAG);
        cg_event_tap_post_event(proxy, down);
        cf_release(down);
    }
    let up = cg_event_create_keyboard_event(source, keycode, false);
    if !up.is_null() {
        cg_event_set_flags(up, 0);
        cg_event_set_integer_value_field(up, K_CG_KEYBOARD_EVENT_AUTOREPEAT, 0);
        cg_event_set_integer_value_field(up, K_CG_EVENT_SOURCE_USER_DATA, XONE_EVENT_TAG);
        cg_event_tap_post_event(proxy, up);
        cf_release(up);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_keycode_is_deliverable_and_not_a_typing_key() {
        let dropped_by_macos = [0x7F, 0xFF];
        assert!(!dropped_by_macos.contains(&DEFAULT_UNICODE_KEYCODE));
        // Phím trên bàn phím ANSI nằm trong 0x00..=0x35, trừ 0x0A và 0x34.
        let mut ansi_keys = (0x00..=0x35u16).filter(|vk| !matches!(vk, 0x0A | 0x34));
        assert!(!ansi_keys.any(|vk| vk == DEFAULT_UNICODE_KEYCODE));
    }

    #[test]
    fn utf16_chunk_never_splits_surrogate_pair() {
        let mut s = "a".repeat(19);
        s.push('😀');
        let utf16: Vec<u16> = s.encode_utf16().collect();
        let chunks = split_utf16_chunks(&utf16);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].len(), 19);
        assert_eq!(chunks[1].len(), 2);
        assert_eq!(String::from_utf16(chunks[1]).unwrap(), "😀");
    }
}
