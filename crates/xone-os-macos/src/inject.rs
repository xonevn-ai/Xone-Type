//! Chèn phím xoá và chuỗi Unicode qua `CGEventTapPostEvent` với dấu riêng `kCGEventSourceUserData`
//! và cờ bổ trợ đặt bằng 0.

use zeroize::Zeroizing;

use crate::ffi::{
    cf_release, cg_event_create_keyboard_event, cg_event_get_integer_value_field,
    cg_event_keyboard_set_unicode_string, cg_event_post, cg_event_set_flags,
    cg_event_set_integer_value_field, cg_event_source_create, cg_event_tap_post_event, CgEventRef,
    CgEventSourceRef, CgEventTapProxy, K_CG_EVENT_SOURCE_STATE_PRIVATE,
    K_CG_EVENT_SOURCE_USER_DATA, K_CG_KEYBOARD_EVENT_AUTOREPEAT, K_CG_SESSION_EVENT_TAP,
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

fn is_skin_tone_unit(hi: u16, lo: u16) -> bool {
    hi == 0xD83C && (0xDFFB..=0xDFFF).contains(&lo)
}

fn is_regional_indicator_unit(hi: u16, lo: u16) -> bool {
    hi == 0xD83C && (0xDDE6..=0xDDFF).contains(&lo)
}

fn is_tag_unit(hi: u16, lo: u16) -> bool {
    hi == 0xDB40 && (0xDC20..=0xDC7F).contains(&lo)
}

fn is_safe_emoji_boundary(utf16: &[u16], idx: usize) -> bool {
    if idx == 0 || idx >= utf16.len() {
        return true;
    }
    let prev = utf16[idx - 1];
    let next = utf16[idx];
    // Không cắt giữa surrogate pair
    if (0xD800..=0xDBFF).contains(&prev) && (0xDC00..=0xDFFF).contains(&next) {
        return false;
    }
    // Không cắt trước hoặc sau ZWJ
    if prev == 0x200D || next == 0x200D {
        return false;
    }
    // Không cắt trước variation selector hoặc enclosing keycap
    if matches!(next, 0xFE00..=0xFE0F | 0x20E3) {
        return false;
    }
    // Không cắt trước skin tone hoặc tag char (suy từ cặp surrogate đứng ở idx..idx+2)
    if idx + 1 < utf16.len() {
        let next_lo = utf16[idx + 1];
        if is_skin_tone_unit(next, next_lo) || is_tag_unit(next, next_lo) {
            return false;
        }
        // Không cắt giữa cặp Regional Indicator (cờ 2 ký tự 4 UTF-16 units)
        if is_regional_indicator_unit(next, next_lo) {
            let mut ri_before = 0usize;
            let mut pos = idx;
            while pos >= 2 && is_regional_indicator_unit(utf16[pos - 2], utf16[pos - 1]) {
                ri_before += 1;
                pos -= 2;
            }
            if ri_before % 2 == 1 {
                return false;
            }
        }
    }
    true
}

/// Chia slice UTF-16 thành các đoạn <= 20 code units, tuyệt đối không cắt giữa cặp surrogate
/// hay giữa cụm emoji ZWJ / cờ / màu da.
pub fn split_utf16_chunks(utf16: &[u16]) -> Vec<&[u16]> {
    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < utf16.len() {
        let max_end = (start + MAX_UTF16_CHUNK).min(utf16.len());
        let mut end = max_end;
        if end < utf16.len() {
            let mut candidate = end;
            while candidate > start && !is_safe_emoji_boundary(utf16, candidate) {
                candidate -= 1;
            }
            if candidate > start {
                end = candidate;
            } else {
                // Cụm đơn vượt quá 20 UTF-16 units: tối thiểu không cắt đôi surrogate pair.
                let last = utf16[end - 1];
                if (0xD800..=0xDBFF).contains(&last) && end > start + 1 {
                    end -= 1;
                }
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

/// Chèn chuỗi Unicode trực tiếp vào session event tap (dùng cho bảng chọn emoji ngoài callback).
pub fn post_unicode_session(unicode_vk: u16, insert: &str) -> bool {
    if insert.is_empty() {
        return true;
    }
    unsafe {
        let source = cg_event_source_create(K_CG_EVENT_SOURCE_STATE_PRIVATE);
        if source.is_null() {
            return false;
        }
        let utf16: Zeroizing<Vec<u16>> = Zeroizing::new(insert.encode_utf16().collect());
        for chunk in split_utf16_chunks(&utf16) {
            let down = cg_event_create_keyboard_event(source, unicode_vk, true);
            if !down.is_null() {
                cg_event_set_flags(down, 0);
                cg_event_set_integer_value_field(down, K_CG_KEYBOARD_EVENT_AUTOREPEAT, 0);
                cg_event_set_integer_value_field(down, K_CG_EVENT_SOURCE_USER_DATA, XONE_EVENT_TAG);
                cg_event_keyboard_set_unicode_string(down, chunk.len(), chunk.as_ptr());
                cg_event_post(K_CG_SESSION_EVENT_TAP, down);
                cf_release(down);
            }

            let up = cg_event_create_keyboard_event(source, unicode_vk, false);
            if !up.is_null() {
                cg_event_set_flags(up, 0);
                cg_event_set_integer_value_field(up, K_CG_KEYBOARD_EVENT_AUTOREPEAT, 0);
                cg_event_set_integer_value_field(up, K_CG_EVENT_SOURCE_USER_DATA, XONE_EVENT_TAG);
                cg_event_keyboard_set_unicode_string(up, chunk.len(), chunk.as_ptr());
                cg_event_post(K_CG_SESSION_EVENT_TAP, up);
                cf_release(up);
            }
        }
        cf_release(source);
    }
    true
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

    #[test]
    fn utf16_chunk_never_splits_long_zwj_family_or_flag() {
        let s = "👨‍👩‍👧‍👦👨‍👩‍👧‍👦🇻🇳";
        let utf16: Vec<u16> = s.encode_utf16().collect();
        let chunks = split_utf16_chunks(&utf16);
        assert!(chunks.len() >= 2);
        let mut rebuilt = String::new();
        for ch in chunks {
            assert!(ch.len() <= MAX_UTF16_CHUNK);
            let decoded = String::from_utf16(ch).expect("chunk phải là UTF-16 hợp lệ");
            assert!(!decoded.ends_with('\u{200D}'), "cắt sau ZWJ: {decoded:?}");
            assert!(
                !decoded.starts_with('\u{200D}'),
                "cắt trước ZWJ: {decoded:?}"
            );
            rebuilt.push_str(&decoded);
        }
        assert_eq!(rebuilt, s);
    }
}
