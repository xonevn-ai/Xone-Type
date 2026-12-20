//! Phân loại phím Windows (thuần, không gọi API): trạng thái phím bổ trợ, AltGr, nhóm phím.
//!
//! AltGr: trên bố cục có AltGr, Windows phát một `LCtrl` giả (mã quét `0x21D`) ngay trước
//! `RAlt`. Ta theo dõi riêng `LCtrl` giả đó, nên AltGr không bị coi là Ctrl+Alt và ký tự AltGr
//! (ví dụ `@`, `€` trên bố cục Đức/Pháp) vẫn vào lõi như chữ thường.

use xone_session::Modifiers;

pub const VK_BACK: u16 = 0x08;
pub const VK_TAB: u16 = 0x09;
pub const VK_RETURN: u16 = 0x0D;
pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;
pub const VK_CAPITAL: u16 = 0x14;
pub const VK_ESCAPE: u16 = 0x1B;
pub const VK_PRIOR: u16 = 0x21;
pub const VK_NEXT: u16 = 0x22;
pub const VK_END: u16 = 0x23;
pub const VK_HOME: u16 = 0x24;
pub const VK_LEFT: u16 = 0x25;
pub const VK_UP: u16 = 0x26;
pub const VK_RIGHT: u16 = 0x27;
pub const VK_DOWN: u16 = 0x28;
pub const VK_INSERT: u16 = 0x2D;
pub const VK_DELETE: u16 = 0x2E;
pub const VK_E: u16 = 0x45;
pub const VK_LWIN: u16 = 0x5B;
pub const VK_RWIN: u16 = 0x5C;
pub const VK_F1: u16 = 0x70;
pub const VK_F10: u16 = 0x79;
pub const VK_F24: u16 = 0x87;
pub const VK_LSHIFT: u16 = 0xA0;
pub const VK_RSHIFT: u16 = 0xA1;
pub const VK_LCONTROL: u16 = 0xA2;
pub const VK_RCONTROL: u16 = 0xA3;
pub const VK_LMENU: u16 = 0xA4;
pub const VK_RMENU: u16 = 0xA5;
pub const VK_PACKET: u16 = 0xE7;
/// Mã phím chưa gán (0x97–0x9F theo tài liệu Microsoft) dùng cho phím dò sức sống của hook.
pub const VK_PROBE: u16 = 0x9F;

/// Mã quét của `LCtrl` giả mà Windows phát kèm AltGr.
pub const ALTGR_FAKE_LCTRL_SCAN: u32 = 0x21D;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct ModState {
    pub lshift: bool,
    pub rshift: bool,
    pub lctrl: bool,
    pub lctrl_fake: bool,
    pub rctrl: bool,
    pub lalt: bool,
    pub ralt: bool,
    pub lwin: bool,
    pub rwin: bool,
    /// Trạng thái bật của CapsLock.
    pub caps: bool,
}

impl ModState {
    /// Cập nhật theo một sự kiện phím. Trả về `true` nếu đó là phím bổ trợ (kể cả CapsLock).
    pub fn update(&mut self, vk: u16, scan: u32, up: bool) -> bool {
        let down = !up;
        match vk {
            VK_LSHIFT => self.lshift = down,
            VK_RSHIFT => self.rshift = down,
            VK_SHIFT => {
                self.lshift = down;
                if up {
                    self.rshift = false;
                }
            }
            VK_LCONTROL | VK_CONTROL => {
                if scan == ALTGR_FAKE_LCTRL_SCAN {
                    self.lctrl_fake = down;
                } else {
                    self.lctrl = down;
                }
            }
            VK_RCONTROL => self.rctrl = down,
            VK_LMENU | VK_MENU => self.lalt = down,
            VK_RMENU => {
                self.ralt = down;
                if up {
                    // Một số bản Windows không phát nét nhả cho LCtrl giả khi thả AltGr nhanh.
                    self.lctrl_fake = false;
                }
            }
            VK_LWIN => self.lwin = down,
            VK_RWIN => self.rwin = down,
            VK_CAPITAL => {
                if down {
                    self.caps = !self.caps;
                }
            }
            _ => return false,
        }
        true
    }

    pub fn altgr(&self) -> bool {
        self.ralt && self.lctrl_fake
    }

    pub fn shift(&self) -> bool {
        self.lshift || self.rshift
    }

    /// Ctrl do người dùng giữ thật (không tính `LCtrl` giả của AltGr).
    pub fn real_ctrl(&self) -> bool {
        self.lctrl || self.rctrl
    }

    /// Alt thật: LAlt, hoặc RAlt trên bố cục KHÔNG có AltGr.
    pub fn real_alt(&self) -> bool {
        self.lalt || (self.ralt && !self.lctrl_fake)
    }

    pub fn win(&self) -> bool {
        self.lwin || self.rwin
    }

    /// Có phím bổ trợ biến phím chữ thành phím tắt (Ctrl, Alt, Win; AltGr KHÔNG tính).
    pub fn is_command(&self) -> bool {
        self.real_ctrl() || self.real_alt() || self.win()
    }

    pub fn session_mods(&self) -> Modifiers {
        Modifiers {
            ctrl: self.real_ctrl(),
            shift: self.shift(),
            alt: self.real_alt(),
            cmd: self.win(),
        }
    }

    /// Bảng trạng thái 256 byte cho `ToUnicodeEx`: chỉ Shift, AltGr (Ctrl+Alt) và CapsLock.
    pub fn key_state_for_text(&self) -> [u8; 256] {
        let mut st = [0u8; 256];
        if self.shift() {
            st[VK_SHIFT as usize] = 0x80;
            st[if self.rshift { VK_RSHIFT } else { VK_LSHIFT } as usize] = 0x80;
        }
        if self.altgr() {
            st[VK_CONTROL as usize] = 0x80;
            st[VK_LCONTROL as usize] = 0x80;
            st[VK_MENU as usize] = 0x80;
            st[VK_RMENU as usize] = 0x80;
        }
        if self.caps {
            st[VK_CAPITAL as usize] = 0x01;
        }
        st
    }
}

/// Ngôn ngữ nhập mà Windows đã có bộ gõ riêng: XONE phải tạm dừng để không xử lý hai lần.
/// - `0x042A` tiếng Việt: bàn phím Vietnamese Telex của Windows (TIP) hoặc bố cục Vietnamese
///   (phím số ra `ă â ê…`). HKL không cho biết TIP nào đang bật, nên coi cả ngôn ngữ là bộ gõ ngoài.
/// - Trung (`0x0404`, `0x0804`, `0x0C04`, `0x1004`, `0x1404`), Nhật `0x0411`, Hàn `0x0412`.
pub fn is_external_ime_lang(langid: u16) -> bool {
    matches!(
        langid,
        0x042A | 0x0404 | 0x0804 | 0x0C04 | 0x1004 | 0x1404 | 0x0411 | 0x0412
    )
}

/// Nhận biết nhấn-thả Alt hoặc Win MỘT MÌNH: Windows mở thanh menu / menu Start, tiêu điểm rời
/// ô nhập. Bộ đệm phải xoá, nếu không Esc đóng menu sau đó sẽ kích hoạt "khôi phục chữ gốc" vào
/// lúc menu còn ăn phím (đo được: `đầu` → Alt → Esc ra `đddaauf`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct MenuTap {
    armed: Option<u16>,
}

impl MenuTap {
    /// Gọi với MỌI sự kiện phím thật. Trả về `true` khi vừa thả Alt/Win sau một lần nhấn đơn.
    pub fn on_key(&mut self, vk: u16, up: bool, mods_before: &ModState) -> bool {
        let is_menu_key = matches!(vk, VK_LMENU | VK_RMENU | VK_MENU | VK_LWIN | VK_RWIN);
        let is_modifier = is_menu_key
            || matches!(
                vk,
                VK_SHIFT
                    | VK_LSHIFT
                    | VK_RSHIFT
                    | VK_CONTROL
                    | VK_LCONTROL
                    | VK_RCONTROL
                    | VK_CAPITAL
            );
        if !up {
            if is_menu_key {
                // AltGr (RAlt kèm LCtrl giả) không mở menu; Alt khi đang giữ phím bổ trợ khác
                // (Ctrl+Alt, Shift+Alt…) cũng không.
                let altgr = vk == VK_RMENU && mods_before.lctrl_fake;
                let others = mods_before.shift()
                    || mods_before.real_ctrl()
                    || mods_before.win()
                    || mods_before.real_alt();
                if self.armed.is_none() && !altgr && !others {
                    self.armed = Some(vk);
                } else if self.armed != Some(vk) {
                    self.armed = None;
                }
            } else if !is_modifier || vk == VK_CAPITAL {
                self.armed = None;
            } else {
                // Shift/Ctrl xen vào: tổ hợp, không phải nhấn đơn.
                self.armed = None;
            }
            return false;
        }
        if is_menu_key && self.armed == Some(vk) {
            self.armed = None;
            return true;
        }
        false
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyClass {
    Backspace,
    Escape,
    Enter,
    Tab,
    Navigation,
    /// Cần `ToUnicodeEx` theo bố cục của cửa sổ đang dùng.
    Text,
    /// Phím chức năng, phím đa phương tiện…: cho đi qua, không đụng bộ đệm.
    Ignore,
}

pub fn classify_vk(vk: u16) -> KeyClass {
    match vk {
        VK_BACK => KeyClass::Backspace,
        VK_ESCAPE => KeyClass::Escape,
        VK_RETURN => KeyClass::Enter,
        VK_TAB => KeyClass::Tab,
        VK_PRIOR | VK_NEXT | VK_END | VK_HOME | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN
        | VK_INSERT | VK_DELETE => KeyClass::Navigation,
        // F10 bật thanh menu như Alt: rời ô nhập, phải xoá bộ đệm.
        VK_F10 => KeyClass::Navigation,
        VK_F1..=VK_F24 => KeyClass::Ignore,
        // Phím phát âm thanh, trình duyệt, khởi chạy ứng dụng
        0xA6..=0xB7 => KeyClass::Ignore,
        _ => KeyClass::Text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn altgr_is_not_ctrl_alt() {
        let mut m = ModState::default();
        assert!(m.update(VK_LCONTROL, ALTGR_FAKE_LCTRL_SCAN, false));
        assert!(m.update(VK_RMENU, 0x38, false));
        assert!(m.altgr());
        assert!(!m.is_command());
        let mods = m.session_mods();
        assert!(!mods.ctrl && !mods.alt);
        let st = m.key_state_for_text();
        assert_eq!(st[VK_CONTROL as usize], 0x80);
        assert_eq!(st[VK_MENU as usize], 0x80);
    }

    #[test]
    fn real_ctrl_alt_is_command() {
        let mut m = ModState::default();
        m.update(VK_LCONTROL, 0x1D, false);
        m.update(VK_LMENU, 0x38, false);
        assert!(m.is_command());
        assert!(m.session_mods().ctrl && m.session_mods().alt);
        assert_eq!(m.key_state_for_text()[VK_CONTROL as usize], 0);
    }

    #[test]
    fn right_alt_on_layout_without_altgr_is_alt() {
        let mut m = ModState::default();
        m.update(VK_RMENU, 0x38, false);
        assert!(!m.altgr());
        assert!(m.real_alt());
        assert!(m.is_command());
    }

    #[test]
    fn releasing_altgr_clears_fake_ctrl() {
        let mut m = ModState::default();
        m.update(VK_LCONTROL, ALTGR_FAKE_LCTRL_SCAN, false);
        m.update(VK_RMENU, 0x38, false);
        m.update(VK_RMENU, 0x38, true);
        assert_eq!(m, ModState::default());
    }

    #[test]
    fn capslock_toggles_on_press_only() {
        let mut m = ModState::default();
        m.update(VK_CAPITAL, 0x3A, false);
        m.update(VK_CAPITAL, 0x3A, true);
        assert!(m.caps);
        assert_eq!(m.key_state_for_text()[VK_CAPITAL as usize], 0x01);
        m.update(VK_CAPITAL, 0x3A, false);
        assert!(!m.caps);
    }

    fn tap(t: &mut MenuTap, m: &mut ModState, vk: u16, scan: u32, up: bool) -> bool {
        let before = *m;
        m.update(vk, scan, up);
        t.on_key(vk, up, &before)
    }

    #[test]
    fn single_alt_or_win_tap_opens_menu() {
        let (mut t, mut m) = (MenuTap::default(), ModState::default());
        assert!(!tap(&mut t, &mut m, VK_LMENU, 0x38, false));
        assert!(tap(&mut t, &mut m, VK_LMENU, 0x38, true));
        assert!(!tap(&mut t, &mut m, VK_LWIN, 0x5B, false));
        assert!(tap(&mut t, &mut m, VK_LWIN, 0x5B, true));
    }

    #[test]
    fn alt_combo_or_altgr_is_not_a_menu_tap() {
        let (mut t, mut m) = (MenuTap::default(), ModState::default());
        tap(&mut t, &mut m, VK_LMENU, 0x38, false);
        tap(&mut t, &mut m, 0x09, 0x0F, false); // Tab
        tap(&mut t, &mut m, 0x09, 0x0F, true);
        assert!(!tap(&mut t, &mut m, VK_LMENU, 0x38, true), "Alt+Tab");

        tap(&mut t, &mut m, VK_LCONTROL, 0x1D, false);
        tap(&mut t, &mut m, VK_LMENU, 0x38, false);
        assert!(!tap(&mut t, &mut m, VK_LMENU, 0x38, true), "Ctrl+Alt");
        tap(&mut t, &mut m, VK_LCONTROL, 0x1D, true);

        tap(&mut t, &mut m, VK_LCONTROL, ALTGR_FAKE_LCTRL_SCAN, false);
        tap(&mut t, &mut m, VK_RMENU, 0x38, false);
        tap(&mut t, &mut m, VK_LCONTROL, ALTGR_FAKE_LCTRL_SCAN, true);
        assert!(!tap(&mut t, &mut m, VK_RMENU, 0x38, true), "AltGr");
    }

    #[test]
    fn f10_is_navigation() {
        assert_eq!(classify_vk(VK_F10), KeyClass::Navigation);
    }

    #[test]
    fn vietnamese_and_cjk_input_languages_pause_xone() {
        // HKL 0x0409042A: ngôn ngữ Vietnamese (low word) trên bố cục US.
        assert!(is_external_ime_lang(0x042A));
        assert!(is_external_ime_lang(0x0411));
        assert!(is_external_ime_lang(0x0804));
        assert!(!is_external_ime_lang(0x0409));
        assert!(!is_external_ime_lang(0x0407));
    }

    #[test]
    fn letters_are_text_and_arrows_are_navigation() {
        assert_eq!(classify_vk(0x41), KeyClass::Text);
        assert_eq!(classify_vk(0x20), KeyClass::Text);
        assert_eq!(classify_vk(VK_LEFT), KeyClass::Navigation);
        assert_eq!(classify_vk(VK_BACK), KeyClass::Backspace);
        assert_eq!(classify_vk(0x74), KeyClass::Ignore);
        assert!(!ModState::default().update(0x41, 0x1E, false));
    }
}
