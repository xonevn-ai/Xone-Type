//! Nhận biết ô mật khẩu bằng UI Automation trên MỘT luồng riêng (B5).
//!
//! - Luồng hook nhận `EVENT_OBJECT_FOCUS`/`EVENT_SYSTEM_FOREGROUND` (WinEvent, ngoài tiến trình) và
//!   chỉ đẩy một tín hiệu vào kênh. Callback bàn phím KHÔNG gọi UIA.
//! - Luồng `xone-uia` gom các tín hiệu dồn dập, hỏi `IUIAutomation::GetFocusedElement` →
//!   `CurrentIsPassword`, rồi báo kết quả. Lời gọi UIA có thể chậm khi ứng dụng đích treo; vì
//!   nằm ở luồng riêng nên không ảnh hưởng gõ phím.
//! - Ghi chú: khi có ứng dụng hỏi UIA, trình duyệt nhân Chromium bật cây trợ năng cho trang, tốn
//!   thêm tài nguyên ở phía trình duyệt.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};

/// Gom các tín hiệu tới trong khoảng này thành một lần hỏi.
const DEBOUNCE: Duration = Duration::from_millis(30);

pub enum Signal {
    FocusChanged,
    Stop,
}

/// Chạy vòng lặp của luồng `xone-uia`. `report(true)` khi ô đang có tiêu điểm là ô mật khẩu.
/// Chỉ báo khi kết quả đổi.
pub fn run(rx: Receiver<Signal>, report: impl Fn(bool)) {
    // SAFETY: khởi tạo COM cho luồng này; gỡ sau khi mọi đối tượng COM đã được giải phóng.
    let com_ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    {
        // SAFETY: COM đã khởi tạo trên luồng này.
        let uia: Option<IUIAutomation> =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
        watch(&rx, uia.as_ref(), &report);
        // `uia` được giải phóng ở đây, trước CoUninitialize.
    }
    if com_ok {
        // SAFETY: cân với CoInitializeEx thành công ở đầu luồng.
        unsafe { CoUninitialize() };
    }
}

fn watch(rx: &Receiver<Signal>, uia: Option<&IUIAutomation>, report: &impl Fn(bool)) {
    let mut last = false;
    loop {
        match rx.recv() {
            Ok(Signal::FocusChanged) => {}
            Ok(Signal::Stop) | Err(_) => return,
        }
        // Gom tín hiệu dồn dập (ví dụ trình duyệt bắn nhiều sự kiện khi đổi tab).
        loop {
            match rx.recv_timeout(DEBOUNCE) {
                Ok(Signal::FocusChanged) => continue,
                Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
        let is_password = uia.is_some_and(focused_is_password);
        if is_password != last {
            last = is_password;
            report(is_password);
        }
    }
}

fn focused_is_password(uia: &IUIAutomation) -> bool {
    // SAFETY: gọi phương thức COM trên đối tượng hợp lệ của luồng này.
    unsafe {
        uia.GetFocusedElement()
            .and_then(|el| el.CurrentIsPassword())
            .map(|b| b.as_bool())
            .unwrap_or(false)
    }
}
