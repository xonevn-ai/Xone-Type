//! Lời gọi Win32 dùng chung: gửi nét phím, đổi mã phím thành ký tự theo bố cục cửa sổ đang dùng,
//! tên tiến trình của cửa sổ.

use std::mem::size_of;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, SendInput, ToUnicodeEx, HKL, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, GUITHREADINFO,
};

use crate::keys::{ModState, VK_BACK, VK_DELETE};
use crate::plan::{Step, Stroke};

/// Cờ `ToUnicodeEx`: không đổi trạng thái bàn phím trong nhân (Windows 10 1607 trở lên), nhờ đó
/// không làm hỏng phím chết đang chờ của ứng dụng.
const TOUNICODE_NO_STATE_CHANGE: u32 = 0x4;

fn key_input(vk: u16, scan: u16, flags: u32, extra: usize) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: extra,
            },
        },
    }
}

/// Gửi toàn bộ nét trong MỘT lần `SendInput`, mỗi nét mang dấu `extra`.
/// Trả về số nét Windows nhận (bằng `steps.len()` khi thành công).
pub fn send_steps(steps: &[Step], extra: usize) -> u32 {
    if steps.is_empty() {
        return 0;
    }
    let mut inputs: Vec<INPUT> = Vec::with_capacity(steps.len());
    for s in steps {
        let up = if s.up { KEYEVENTF_KEYUP } else { 0 };
        let input = match s.stroke {
            Stroke::Backspace => key_input(VK_BACK, 0x0E, up, extra),
            Stroke::ForwardDelete => key_input(VK_DELETE, 0x53, KEYEVENTF_EXTENDEDKEY | up, extra),
            Stroke::Unicode(unit) => key_input(0, unit, KEYEVENTF_UNICODE | up, extra),
            Stroke::Vk { vk, scan, extended } => {
                let ext = if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
                key_input(vk, scan, ext | up, extra)
            }
        };
        inputs.push(input);
    }
    // SAFETY: `inputs` là mảng INPUT hợp lệ, sống tới hết lời gọi; sau đó ghi đè 0 để chữ vừa
    // chèn không nằm lại trong bộ nhớ đã giải phóng.
    unsafe {
        let sent = SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        );
        std::ptr::write_bytes(inputs.as_mut_ptr(), 0, inputs.len());
        sent
    }
}

/// Gửi một phím (nhấn rồi nhả hoặc chỉ một nét) không mang dấu XONE — dùng cho bộ phát phím thử.
pub fn send_vk(vk: u16, up: bool, extra: usize) -> u32 {
    let flags = if up { KEYEVENTF_KEYUP } else { 0 };
    let input = [key_input(vk, 0, flags, extra)];
    // SAFETY: mảng một phần tử hợp lệ.
    unsafe { SendInput(1, input.as_ptr(), size_of::<INPUT>() as i32) }
}

/// Tay cầm cửa sổ. Bọc riêng để hàm công khai không nhận con trỏ thô: tay cầm chỉ được
/// chuyển cho Win32, không bao giờ bị giải tham chiếu.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Window(HWND);

impl Window {
    pub fn from_raw(hwnd: HWND) -> Self {
        Self(hwnd)
    }

    pub fn raw(self) -> HWND {
        self.0
    }

    pub fn is_null(self) -> bool {
        self.0.is_null()
    }
}

/// Bố cục bàn phím (HKL) của một luồng.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Layout(HKL);

impl Layout {
    pub fn raw(self) -> HKL {
        self.0
    }
}

pub fn foreground_window() -> Window {
    // SAFETY: không tham số.
    Window(unsafe { GetForegroundWindow() })
}

/// Bố cục bàn phím của luồng sở hữu cửa sổ đang dùng.
pub fn foreground_layout() -> Layout {
    // SAFETY: các hàm chấp nhận HWND rỗng và con trỏ pid rỗng.
    unsafe {
        let hwnd = GetForegroundWindow();
        let tid = GetWindowThreadProcessId(hwnd, null_mut());
        Layout(GetKeyboardLayout(tid))
    }
}

pub enum TextResult {
    /// Một hoặc hai đơn vị UTF-16 đã giải thành ký tự đầu tiên; `more` là còn ký tự sau đó.
    Char { ch: char, more: bool },
    /// Phím chết (dấu chờ ghép).
    Dead,
    /// Phím không sinh ký tự.
    None,
}

/// Đổi mã phím thành ký tự theo `layout` mà không đổi trạng thái phím chết.
pub fn to_unicode(vk: u16, scan: u32, mods: &ModState, layout: Layout) -> TextResult {
    let state = mods.key_state_for_text();
    let mut buf = [0u16; 8];
    // SAFETY: bộ đệm và bảng trạng thái là mảng cục bộ đúng kích thước.
    let n = unsafe {
        ToUnicodeEx(
            vk as u32,
            scan,
            state.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as i32,
            TOUNICODE_NO_STATE_CHANGE,
            layout.0,
        )
    };
    if n < 0 {
        return TextResult::Dead;
    }
    if n == 0 {
        return TextResult::None;
    }
    let len = (n as usize).min(buf.len());
    let mut it = std::char::decode_utf16(buf[..len].iter().copied());
    let result = match it.next() {
        Some(Ok(ch)) if !ch.is_control() => TextResult::Char {
            ch,
            more: it.next().is_some(),
        },
        _ => TextResult::None,
    };
    buf.fill(0);
    result
}

/// Tiêu điểm bàn phím đang ở GIAO DIỆN trình duyệt nhân Chromium (ô địa chỉ, ô tìm trong
/// trang…), không phải nội dung trang. Chromium vẽ nội dung trang trong cửa sổ con
/// `Chrome_RenderWidgetHostHWND`; giao diện trình duyệt nhận phím ở cửa sổ cấp cao
/// `Chrome_WidgetWin_1`. Ứng dụng Electron (VS Code, Slack…) cũng nhận phím ở cửa sổ con nội dung
/// nên không bị tính. Đo được dưới vài µs, gọi được trong callback.
pub fn focus_in_chromium_browser_ui() -> bool {
    // SAFETY: cấu trúc cục bộ đặt đúng `cbSize`; tay cầm chỉ chuyển cho Win32.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let tid = GetWindowThreadProcessId(fg, null_mut());
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(tid, &mut info) == 0 || info.hwndFocus.is_null() {
            return false;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(info.hwndFocus, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return false;
        }
        let class = String::from_utf16_lossy(&buf[..n as usize]);
        class == "Chrome_WidgetWin_1"
    }
}

/// Tên tệp chạy (chữ thường) của tiến trình sở hữu `window`, ví dụ `notepad.exe`.
pub fn process_name_of(window: Window) -> String {
    let mut pid = 0u32;
    // SAFETY: `pid` là biến cục bộ.
    unsafe { GetWindowThreadProcessId(window.0, &mut pid) };
    if pid == 0 {
        return String::new();
    }
    // SAFETY: tay cầm được đóng trước khi trả về.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().unwrap_or("").to_lowercase()
    }
}
