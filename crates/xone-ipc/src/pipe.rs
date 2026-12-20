//! Kênh điều khiển qua named pipe trên Windows, cùng giao thức với module `unix` (ADR-0003).
//!
//! - Tên pipe: `\\.\pipe\xone-type-<SID người dùng>` (do `default_socket_path` trả về).
//! - DACL chỉ cấp quyền cho SID của người dùng hiện tại; `PIPE_REJECT_REMOTE_CLIENTS`; bản đầu
//!   tạo bằng `FILE_FLAG_FIRST_PIPE_INSTANCE` nên tiến trình khác không chiếm trước được tên.
//! - Server kiểm người kết nối bằng `ImpersonateNamedPipeClient` (khách mở pipe ở mức
//!   `SECURITY_IDENTIFICATION`, server chỉ đọc được danh tính, không hành động thay khách).
//! - Khách kiểm CHỦ SỞ HỮU của pipe là chính người dùng hiện tại trước khi gửi.
//! - Mọi thao tác đọc/ghi dùng I/O chồng (overlapped) để đặt được thời gian chờ.

use std::ffi::c_void;
use std::io::{self, BufReader, Read, Write};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, DuplicateHandle, GetLastError, LocalFree, DUPLICATE_SAME_ACCESS,
    ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, RevertToSelf, TokenUser, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED,
    FILE_GENERIC_READ, FILE_GENERIC_WRITE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
    SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, ImpersonateNamedPipeClient, WaitNamedPipeW,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken,
    WaitForSingleObject, INFINITE,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::{
    read_bounded_line, write_json_line, AgentStatus, IpcError, IpcMessage, IpcRequest, IPC_VERSION,
    MAX_LINE_BYTES,
};

/// Luồng kết nối: Unix là `UnixStream`, Windows là `PipeStream`.
pub type Stream = PipeStream;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_error() -> io::Error {
    io::Error::last_os_error()
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            // SAFETY: tay cầm do hàm Win32 trả về và chỉ đóng một lần.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// SID người dùng của một access token, dạng nhị phân (để so bằng `EqualSid`).
fn token_user_sid(token: HANDLE) -> io::Result<Vec<u8>> {
    let mut len = 0u32;
    // SAFETY: lần gọi đầu chỉ hỏi kích thước.
    unsafe { GetTokenInformation(token, TokenUser, null_mut(), 0, &mut len) };
    if len == 0 {
        return Err(last_error());
    }
    let mut buf = vec![0u8; len as usize];
    // SAFETY: bộ đệm đủ `len` byte.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr() as *mut c_void,
            len,
            &mut len,
        )
    };
    if ok == 0 {
        return Err(last_error());
    }
    // SAFETY: bộ đệm chứa TOKEN_USER; SID nằm ngay trong bộ đệm này.
    let sid = unsafe { (*(buf.as_ptr() as *const TOKEN_USER)).User.Sid };
    let sid_len = unsafe { windows_sys::Win32::Security::GetLengthSid(sid) } as usize;
    // SAFETY: `sid` trỏ vào `buf`, dài `sid_len`.
    Ok(unsafe { std::slice::from_raw_parts(sid as *const u8, sid_len) }.to_vec())
}

/// SID của người dùng chạy tiến trình này.
pub fn current_user_sid() -> io::Result<Vec<u8>> {
    let mut token: HANDLE = null_mut();
    // SAFETY: tay cầm tiến trình giả, token được đóng khi ra khỏi hàm.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(last_error());
    }
    let token = OwnedHandle(token);
    token_user_sid(token.0)
}

fn sid_to_string(sid: &[u8]) -> io::Result<String> {
    let mut out: *mut u16 = null_mut();
    // SAFETY: `sid` là SID hợp lệ; chuỗi trả về được giải phóng bằng LocalFree.
    if unsafe { ConvertSidToStringSidW(sid.as_ptr() as PSID, &mut out) } == 0 {
        return Err(last_error());
    }
    let mut len = 0;
    // SAFETY: chuỗi kết thúc bằng 0.
    while unsafe { *out.add(len) } != 0 {
        len += 1;
    }
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(out, len) });
    unsafe { LocalFree(out as *mut c_void) };
    Ok(s)
}

/// Tên pipe điều khiển của người dùng hiện tại.
pub fn default_pipe_name() -> io::Result<String> {
    let sid = sid_to_string(&current_user_sid()?)?;
    Ok(format!(r"\\.\pipe\xone-type-{sid}"))
}

fn sid_equal(a: &[u8], b: &[u8]) -> bool {
    // SAFETY: cả hai là SID nhị phân hợp lệ.
    a.len() == b.len() && unsafe { EqualSid(a.as_ptr() as PSID, b.as_ptr() as PSID) } != 0
}

/// Sự kiện dùng cho một thao tác chồng.
fn new_event() -> io::Result<OwnedHandle> {
    // SAFETY: sự kiện tự đặt lại thủ công, không tên.
    let h = unsafe { CreateEventW(null(), 1, 0, null()) };
    if h.is_null() {
        Err(last_error())
    } else {
        Ok(OwnedHandle(h))
    }
}

/// Chờ thao tác chồng xong; hết giờ thì huỷ và báo `TimedOut`.
fn finish_overlapped(
    handle: HANDLE,
    ov: &mut OVERLAPPED,
    started: bool,
    timeout: Option<Duration>,
) -> io::Result<u32> {
    let mut n = 0u32;
    if started {
        // Đã xong ngay.
        // SAFETY: `ov` thuộc thao tác vừa gọi trên `handle`.
        if unsafe { GetOverlappedResult(handle, ov, &mut n, 0) } == 0 {
            return Err(last_error());
        }
        return Ok(n);
    }
    let err = unsafe { GetLastError() };
    if err != ERROR_IO_PENDING {
        return Err(io::Error::from_raw_os_error(err as i32));
    }
    let ms = timeout.map_or(INFINITE, |d| d.as_millis().min(u32::MAX as u128 - 1) as u32);
    // SAFETY: sự kiện của `ov` còn sống.
    let w = unsafe { WaitForSingleObject(ov.hEvent, ms) };
    if w == WAIT_TIMEOUT {
        // SAFETY: huỷ đúng thao tác này rồi chờ nó kết thúc trước khi `ov` bị giải phóng.
        unsafe {
            CancelIoEx(handle, ov);
            GetOverlappedResult(handle, ov, &mut n, 1);
        }
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "Quá thời gian chờ IPC",
        ));
    }
    if w != WAIT_OBJECT_0 {
        return Err(last_error());
    }
    // SAFETY: thao tác đã xong.
    if unsafe { GetOverlappedResult(handle, ov, &mut n, 0) } == 0 {
        return Err(last_error());
    }
    Ok(n)
}

/// Một đầu kết nối pipe (server hoặc khách). Đọc/ghi được từ hai luồng khác nhau qua `try_clone`.
pub struct PipeStream {
    handle: OwnedHandle,
    /// Thời gian chờ đọc/ghi tính bằng ms; 0 = chờ mãi. Atomic để đặt được qua `&self` như
    /// `UnixStream`.
    read_timeout_ms: AtomicU64,
    write_timeout_ms: AtomicU64,
}

fn to_ms(t: Option<Duration>) -> u64 {
    t.map_or(0, |d| (d.as_millis() as u64).max(1))
}

fn from_ms(ms: u64) -> Option<Duration> {
    (ms > 0).then(|| Duration::from_millis(ms))
}

// SAFETY: tay cầm Win32 dùng được từ luồng khác; mỗi thao tác có OVERLAPPED riêng.
unsafe impl Send for PipeStream {}
unsafe impl Sync for PipeStream {}

impl PipeStream {
    pub fn try_clone(&self) -> io::Result<Self> {
        let mut dup: HANDLE = null_mut();
        // SAFETY: nhân bản tay cầm trong cùng tiến trình.
        let ok = unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                self.handle.0,
                GetCurrentProcess(),
                &mut dup,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        };
        if ok == 0 {
            return Err(last_error());
        }
        Ok(Self::new(
            OwnedHandle(dup),
            from_ms(self.read_timeout_ms.load(Ordering::Relaxed)),
            from_ms(self.write_timeout_ms.load(Ordering::Relaxed)),
        ))
    }

    fn new(handle: OwnedHandle, read: Option<Duration>, write: Option<Duration>) -> Self {
        Self {
            handle,
            read_timeout_ms: AtomicU64::new(to_ms(read)),
            write_timeout_ms: AtomicU64::new(to_ms(write)),
        }
    }

    pub fn set_read_timeout(&self, t: Option<Duration>) -> io::Result<()> {
        self.read_timeout_ms.store(to_ms(t), Ordering::Relaxed);
        Ok(())
    }

    pub fn set_write_timeout(&self, t: Option<Duration>) -> io::Result<()> {
        self.write_timeout_ms.store(to_ms(t), Ordering::Relaxed);
        Ok(())
    }
}

impl Read for PipeStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let ev = new_event()?;
        // SAFETY: OVERLAPPED zero-init với sự kiện riêng.
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = ev.0;
        let len = buf.len().min(u32::MAX as usize) as u32;
        // SAFETY: bộ đệm và `ov` sống tới khi thao tác kết thúc (finish_overlapped chờ hết).
        let started =
            unsafe { ReadFile(self.handle.0, buf.as_mut_ptr(), len, null_mut(), &mut ov) } != 0;
        match finish_overlapped(
            self.handle.0,
            &mut ov,
            started,
            from_ms(self.read_timeout_ms.load(Ordering::Relaxed)),
        ) {
            Ok(n) => Ok(n as usize),
            Err(e)
                if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32)
                    || e.raw_os_error() == Some(ERROR_PIPE_NOT_CONNECTED as i32) =>
            {
                Ok(0)
            }
            Err(e) if e.raw_os_error() == Some(ERROR_MORE_DATA as i32) => Ok(len as usize),
            Err(e) => Err(e),
        }
    }
}

impl Write for PipeStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let ev = new_event()?;
        // SAFETY: OVERLAPPED zero-init với sự kiện riêng.
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = ev.0;
        let len = buf.len().min(u32::MAX as usize) as u32;
        // SAFETY: bộ đệm và `ov` sống tới khi thao tác kết thúc.
        let started =
            unsafe { WriteFile(self.handle.0, buf.as_ptr(), len, null_mut(), &mut ov) } != 0;
        finish_overlapped(
            self.handle.0,
            &mut ov,
            started,
            from_ms(self.write_timeout_ms.load(Ordering::Relaxed)),
        )
        .map(|n| n as usize)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Bộ mô tả bảo mật: chỉ SID người dùng hiện tại có toàn quyền; không kế thừa.
struct OwnerOnlySecurity {
    sd: PSECURITY_DESCRIPTOR,
}

impl OwnerOnlySecurity {
    fn new() -> io::Result<Self> {
        let sid = sid_to_string(&current_user_sid()?)?;
        let sddl = wide(&format!("O:{sid}D:P(A;;GA;;;{sid})"));
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: chuỗi SDDL kết thúc bằng 0; `sd` được giải phóng bằng LocalFree.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(last_error());
        }
        Ok(Self { sd })
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.sd,
            bInheritHandle: 0,
        }
    }
}

impl Drop for OwnerOnlySecurity {
    fn drop(&mut self) {
        // SAFETY: cấp phát bởi ConvertStringSecurityDescriptorToSecurityDescriptorW.
        unsafe { LocalFree(self.sd) };
    }
}

fn create_instance(name: &[u16], first: bool, sec: &OwnerOnlySecurity) -> io::Result<OwnedHandle> {
    let sa = sec.attributes();
    let open_mode = PIPE_ACCESS_DUPLEX
        | FILE_FLAG_OVERLAPPED
        | if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
    // SAFETY: tên kết thúc bằng 0; `sa` sống tới hết lời gọi.
    let h = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            open_mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            MAX_LINE_BYTES as u32,
            MAX_LINE_BYTES as u32,
            0,
            &sa,
        )
    };
    if h == INVALID_HANDLE_VALUE {
        let err = unsafe { GetLastError() };
        if first && err == ERROR_ACCESS_DENIED {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                "Agent IPC đang chạy trên pipe này",
            ));
        }
        return Err(io::Error::from_raw_os_error(err as i32));
    }
    Ok(OwnedHandle(h))
}

/// Server pipe: mỗi `accept` trả một kết nối rồi dựng sẵn bản pipe kế tiếp.
pub struct PipeListener {
    name: Vec<u16>,
    sec: OwnerOnlySecurity,
    next: Mutex<Option<OwnedHandle>>,
}

// SAFETY: bộ mô tả bảo mật chỉ đọc sau khi tạo; bản pipe kế tiếp nằm sau Mutex.
unsafe impl Send for PipeListener {}
unsafe impl Sync for PipeListener {}

impl PipeListener {
    pub fn accept(&self) -> io::Result<PipeStream> {
        let mut guard = self.next.lock().unwrap_or_else(|p| p.into_inner());
        let inst = match guard.take() {
            Some(h) => h,
            None => create_instance(&self.name, false, &self.sec)?,
        };
        let ev = new_event()?;
        // SAFETY: OVERLAPPED zero-init với sự kiện riêng.
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = ev.0;
        // SAFETY: `ov` sống tới khi kết nối xong (chờ không giới hạn).
        let started = unsafe { ConnectNamedPipe(inst.0, &mut ov) } != 0;
        if !started && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
            finish_overlapped(inst.0, &mut ov, false, None)?;
        }
        *guard = create_instance(&self.name, false, &self.sec).ok();
        Ok(PipeStream::new(inst, None, None))
    }

    pub fn incoming(&self) -> impl Iterator<Item = io::Result<PipeStream>> + '_ {
        std::iter::repeat_with(move || self.accept())
    }
}

/// Tạo server pipe. Lỗi `AddrInUse` nếu đã có agent khác của người dùng này đang chạy.
pub fn bind_socket(path: &Path) -> Result<PipeListener, IpcError> {
    let name = wide(path.to_str().ok_or(IpcError::InvalidPath)?);
    let sec = OwnerOnlySecurity::new()?;
    let first = create_instance(&name, true, &sec)?;
    Ok(PipeListener {
        name,
        sec,
        next: Mutex::new(Some(first)),
    })
}

/// Server: người kết nối phải là chính người dùng hiện tại (tương đương kiểm uid trên Unix).
pub fn verify_same_uid(stream: &PipeStream) -> Result<(), IpcError> {
    // SAFETY: mạo danh ở mức Identification chỉ để đọc SID, rồi trở về ngay.
    unsafe {
        if ImpersonateNamedPipeClient(stream.handle.0) == 0 {
            return Err(IpcError::UnauthorizedPeer);
        }
        let mut token: HANDLE = null_mut();
        let opened = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) != 0;
        RevertToSelf();
        if !opened {
            return Err(IpcError::UnauthorizedPeer);
        }
        let token = OwnedHandle(token);
        let peer = token_user_sid(token.0).map_err(|_| IpcError::UnauthorizedPeer)?;
        let me = current_user_sid()?;
        if sid_equal(&peer, &me) {
            Ok(())
        } else {
            Err(IpcError::UnauthorizedPeer)
        }
    }
}

/// Khách: chủ sở hữu pipe phải là chính người dùng hiện tại.
fn verify_pipe_owner(handle: HANDLE) -> Result<(), IpcError> {
    let mut owner: PSID = null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: `owner` trỏ vào `sd`, được giải phóng bằng LocalFree.
    let rc = unsafe {
        GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut sd,
        )
    };
    if rc != 0 {
        return Err(IpcError::UnauthorizedPeer);
    }
    let me = current_user_sid();
    let same = match &me {
        Ok(me) => {
            let len = unsafe { windows_sys::Win32::Security::GetLengthSid(owner) } as usize;
            let owner_bytes = unsafe { std::slice::from_raw_parts(owner as *const u8, len) };
            sid_equal(owner_bytes, me)
        }
        Err(_) => false,
    };
    unsafe { LocalFree(sd) };
    if same {
        Ok(())
    } else {
        Err(IpcError::UnauthorizedPeer)
    }
}

pub fn connect_verified(path: &Path, timeout: Duration) -> Result<PipeStream, IpcError> {
    let name = wide(path.to_str().ok_or(IpcError::InvalidPath)?);
    let deadline = std::time::Instant::now() + timeout;
    let handle = loop {
        // SAFETY: tên kết thúc bằng 0. Mức SECURITY_IDENTIFICATION: server chỉ đọc được danh tính.
        let h = unsafe {
            CreateFileW(
                name.as_ptr(),
                FILE_GENERIC_READ | FILE_GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                null_mut(),
            )
        };
        if h != INVALID_HANDLE_VALUE {
            break OwnedHandle(h);
        }
        let err = unsafe { GetLastError() };
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if err != ERROR_PIPE_BUSY || left.is_zero() {
            return Err(IpcError::Io(io::Error::from_raw_os_error(err as i32)));
        }
        // SAFETY: tên kết thúc bằng 0.
        unsafe { WaitNamedPipeW(name.as_ptr(), left.as_millis().max(1) as u32) };
    };
    verify_pipe_owner(handle.0)?;
    Ok(PipeStream::new(handle, Some(timeout), Some(timeout)))
}

pub fn send_request(path: &Path, req: &IpcRequest) -> Result<IpcMessage, IpcError> {
    let stream = connect_verified(path, Duration::from_secs(2))?;
    let mut writer = stream.try_clone()?;
    write_json_line(&mut writer, req)?;
    let mut reader = BufReader::new(stream);
    let line = read_bounded_line(&mut reader)?;
    let msg: IpcMessage = serde_json::from_str(&line)?;
    Ok(msg)
}

crate::client_helpers!();
