//! Chuyển đổi sự kiện phím macOS sang `SessionEvent` (lấy ký tự trực tiếp từ CGEvent).

use xone_session::{is_boundary_char, Modifiers, SessionEvent};

use crate::ffi::{
    cg_event_get_flags, cg_event_get_integer_value_field, cg_event_keyboard_get_unicode_string,
    CgEventFlags, CgEventRef, K_CG_EVENT_FLAG_MASK_ALTERNATE, K_CG_EVENT_FLAG_MASK_COMMAND,
    K_CG_EVENT_FLAG_MASK_CONTROL, K_CG_EVENT_FLAG_MASK_SHIFT, K_CG_KEYBOARD_EVENT_KEYCODE,
};

const VK_E: i64 = 0x0E;
const VK_RETURN: i64 = 0x24;
const VK_TAB: i64 = 0x30;
const VK_DELETE: i64 = 0x33; // Backspace
const VK_ESCAPE: i64 = 0x35;
const VK_KP_ENTER: i64 = 0x4C;
const VK_HOME: i64 = 0x73;
const VK_PAGE_UP: i64 = 0x74;
const VK_FORWARD_DELETE: i64 = 0x75;
const VK_END: i64 = 0x77;
const VK_PAGE_DOWN: i64 = 0x79;
const VK_LEFT: i64 = 0x7B;
const VK_RIGHT: i64 = 0x7C;
const VK_DOWN: i64 = 0x7D;
const VK_UP: i64 = 0x7E;

pub fn flags_to_modifiers(flags: CgEventFlags) -> Modifiers {
    Modifiers {
        ctrl: (flags & K_CG_EVENT_FLAG_MASK_CONTROL) != 0,
        shift: (flags & K_CG_EVENT_FLAG_MASK_SHIFT) != 0,
        alt: (flags & K_CG_EVENT_FLAG_MASK_ALTERNATE) != 0,
        cmd: (flags & K_CG_EVENT_FLAG_MASK_COMMAND) != 0,
    }
}

/// Phân loại một ký tự Unicode lấy từ sự kiện bàn phím macOS.
pub fn classify_unicode_char(ch: char) -> SessionEvent {
    if ('\u{F700}'..='\u{F8FF}').contains(&ch) {
        return SessionEvent::Navigation;
    }
    if is_boundary_char(ch) {
        SessionEvent::Boundary(ch)
    } else {
        SessionEvent::Char(ch)
    }
}

/// Chuyển tổ hợp phím có bổ trợ thành `ComboKey` hoặc `ShortcutModifiers`.
pub fn classify_modifier_combo(mods: Modifiers, keycode: i64) -> SessionEvent {
    if mods.ctrl && !mods.cmd && (mods.alt || mods.shift) && keycode == VK_E {
        SessionEvent::ComboKey { mods, key: 'e' }
    } else {
        SessionEvent::ShortcutModifiers
    }
}

/// Chuyển `CGEventRef` (`keyDown`) thành `SessionEvent` bằng `CGEventKeyboardGetUnicodeString`.
///
/// # Safety
/// `event` phải là con trỏ `CGEventRef` hợp lệ.
pub unsafe fn key_down_to_session_event(event: CgEventRef) -> Option<SessionEvent> {
    let flags = cg_event_get_flags(event);
    let mods = flags_to_modifiers(flags);

    let keycode = cg_event_get_integer_value_field(event, K_CG_KEYBOARD_EVENT_KEYCODE);
    if mods.cmd || mods.ctrl || mods.alt {
        return Some(classify_modifier_combo(mods, keycode));
    }

    match keycode {
        VK_DELETE => return Some(SessionEvent::Backspace),
        VK_ESCAPE => return Some(SessionEvent::Escape),
        VK_RETURN | VK_KP_ENTER => return Some(SessionEvent::Boundary('\n')),
        VK_TAB => return Some(SessionEvent::Boundary('\t')),
        VK_HOME | VK_END | VK_PAGE_UP | VK_PAGE_DOWN | VK_FORWARD_DELETE | VK_LEFT | VK_RIGHT
        | VK_DOWN | VK_UP => return Some(SessionEvent::Navigation),
        _ => {}
    }

    let mut buf = [0u16; 8];
    let mut actual_len: usize = 0;
    cg_event_keyboard_get_unicode_string(event, buf.len(), &mut actual_len, buf.as_mut_ptr());

    if actual_len == 0 || actual_len > buf.len() {
        return None;
    }

    let mut iter = std::char::decode_utf16(buf[..actual_len].iter().copied());
    let first = iter.next()?.ok()?;
    if iter.next().is_some() {
        return Some(SessionEvent::Boundary(first));
    }

    Some(classify_unicode_char(first))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_keys_are_navigation() {
        assert!(matches!(
            classify_unicode_char('\u{F700}'),
            SessionEvent::Navigation
        ));
        assert!(matches!(
            classify_unicode_char('\u{F8FF}'),
            SessionEvent::Navigation
        ));
        assert!(matches!(
            classify_unicode_char('a'),
            SessionEvent::Char('a')
        ));
        assert!(matches!(
            classify_unicode_char(' '),
            SessionEvent::Boundary(' ')
        ));
    }

    #[test]
    fn ctrl_alt_e_and_ctrl_shift_e_map_to_combo_key() {
        let ctrl_alt = Modifiers {
            ctrl: true,
            alt: true,
            ..Default::default()
        };
        assert!(matches!(
            classify_modifier_combo(ctrl_alt, VK_E),
            SessionEvent::ComboKey { key: 'e', .. }
        ));
        assert!(matches!(
            classify_modifier_combo(ctrl_alt, 0x00),
            SessionEvent::ShortcutModifiers
        ));
    }
}
