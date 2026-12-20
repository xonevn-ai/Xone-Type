//! Kênh điều khiển JSON từng dòng qua Unix domain socket hoặc named pipe trên Windows (ADR-0003).
//!
//! - Chỉ hỗ trợ các lệnh điều khiển: `hello`, `reload_config`, `get_status`, `set_enabled`, `set_raw_entry`, `status_changed`.
//! - Kiểm tra `uid` của tiến trình kết nối (`getpeereid` / `SO_PEERCRED`), giới hạn độ dài dòng `MAX_LINE_BYTES`.
//! - Không bao giờ mang phím, từ đang gõ hay nội dung gõ tắt.

use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const IPC_VERSION: u32 = 1;
pub const MAX_LINE_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcRequest {
    Hello {
        v: u32,
    },
    ReloadConfig {
        v: u32,
    },
    GetStatus {
        v: u32,
    },
    SetEnabled {
        v: u32,
        enabled: bool,
    },
    /// Tạm ngừng bỏ dấu khi một ô trong cửa sổ Cài đặt cần nhận đúng phím thô.
    SetRawEntry {
        v: u32,
        active: bool,
    },
    /// Đánh dấu ô Gõ thử đang mở để bảng emoji biết có thể chèn trực tiếp vào đó.
    SetTrypadActive {
        v: u32,
        active: bool,
    },
    /// Mở bảng chọn emoji và ký hiệu.
    OpenPicker {
        v: u32,
        from_trypad: bool,
    },
    /// Yêu cầu agent chèn một biểu tượng hợp lệ từ danh mục `xone-symbols` (không nhận chuỗi tuỳ ý).
    InsertSymbol {
        v: u32,
        symbol_id: String,
        skin_tone: u8,
    },
    /// Yêu cầu agent dán một sticker XONE hợp lệ theo ID (agent tự đọc tệp trong gói `.app`).
    InsertSticker {
        v: u32,
        sticker_id: String,
        animated: bool,
    },
    /// Báo bảng chọn đã đóng bằng Esc để trả tiêu điểm về ứng dụng cũ.
    DismissPicker {
        v: u32,
    },
}

impl IpcRequest {
    pub fn version(&self) -> u32 {
        match self {
            Self::Hello { v }
            | Self::ReloadConfig { v }
            | Self::GetStatus { v }
            | Self::SetEnabled { v, .. }
            | Self::SetRawEntry { v, .. }
            | Self::SetTrypadActive { v, .. }
            | Self::OpenPicker { v, .. }
            | Self::InsertSymbol { v, .. }
            | Self::InsertSticker { v, .. }
            | Self::DismissPicker { v } => *v,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AgentStatus {
    pub enabled: bool,
    pub accessibility_trusted: bool,
    pub secure_input: bool,
    pub external_ime: bool,
    pub disabled_by_timeout: bool,
    pub config_warning: Option<String>,
    /// Tăng mỗi lần cấu hình đổi, để cửa sổ Cài đặt biết cần đọc lại file.
    #[serde(default)]
    pub config_revision: u64,
    /// `true` khi macOS yêu cầu duyệt XONE Type trong mục Đăng nhập.
    #[serde(default)]
    pub autostart_pending_approval: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IpcMessage {
    Ok { v: u32 },
    HelloAck { v: u32, protocol: u32 },
    Status { v: u32, status: AgentStatus },
    StatusChanged { v: u32, status: AgentStatus },
    OpenPicker { v: u32, has_target: bool },
    Error { v: u32, message: String },
}

#[derive(Debug)]
pub enum IpcError {
    Io(std::io::Error),
    Json(serde_json::Error),
    LineTooLong,
    UnauthorizedPeer,
    UnsupportedVersion(u32),
    InvalidPath,
    Closed,
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "Lỗi kết nối IPC: {e}"),
            Self::Json(e) => write!(f, "Thông điệp IPC không hợp lệ: {e}"),
            Self::LineTooLong => write!(f, "Thông điệp IPC vượt quá {MAX_LINE_BYTES} byte"),
            Self::UnauthorizedPeer => write!(f, "Từ chối kết nối IPC khác người dùng"),
            Self::UnsupportedVersion(v) => write!(f, "Phiên bản IPC không hỗ trợ: {v}"),
            Self::InvalidPath => write!(f, "Đường dẫn socket IPC không hợp lệ"),
            Self::Closed => write!(f, "Kết nối IPC đã đóng"),
        }
    }
}

impl std::error::Error for IpcError {}

impl From<std::io::Error> for IpcError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for IpcError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

/// Điểm kết nối của người dùng hiện tại: Unix socket trong thư mục cấu hình, hoặc tên named pipe
/// `\\.\pipe\xone-type-<SID>` trên Windows.
#[cfg(windows)]
pub fn default_socket_path() -> Result<PathBuf, IpcError> {
    Ok(PathBuf::from(pipe::default_pipe_name()?))
}

#[cfg(not(windows))]
pub fn default_socket_path() -> Result<PathBuf, IpcError> {
    let cfg_path = xone_config::default_config_path().map_err(|_| IpcError::InvalidPath)?;
    let parent = cfg_path.parent().ok_or(IpcError::InvalidPath)?;
    Ok(parent.join("control.sock"))
}

/// Giải một dòng lệnh từ khách. Lỗi JSON hoặc sai phiên bản trả về `IpcMessage::Error` sẵn để
/// gửi lại; agent dùng hàm này cho mọi nền tảng.
pub fn decode_request(line: &str) -> Result<IpcRequest, IpcMessage> {
    let req: IpcRequest = serde_json::from_str(line).map_err(|e| IpcMessage::Error {
        v: IPC_VERSION,
        message: format!("Lệnh IPC không hợp lệ: {e}"),
    })?;
    if req.version() != IPC_VERSION {
        return Err(IpcMessage::Error {
            v: IPC_VERSION,
            message: format!("Phiên bản IPC không hỗ trợ: {}", req.version()),
        });
    }
    Ok(req)
}

pub fn read_bounded_line<R: Read>(reader: &mut BufReader<R>) -> Result<String, IpcError> {
    let mut buf = Vec::with_capacity(256);
    let n = {
        let mut limited = reader.take((MAX_LINE_BYTES + 1) as u64);
        limited.read_until(b'\n', &mut buf)?
    };
    if n == 0 {
        return Err(IpcError::Closed);
    }
    if buf.len() > MAX_LINE_BYTES {
        return Err(IpcError::LineTooLong);
    }
    let s = String::from_utf8(buf)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    Ok(s.trim_end_matches(['\r', '\n']).to_string())
}

pub fn write_json_line<W: Write, T: Serialize>(writer: &mut W, msg: &T) -> Result<(), IpcError> {
    let mut line = serde_json::to_string(msg)?;
    if line.len() >= MAX_LINE_BYTES {
        return Err(IpcError::LineTooLong);
    }
    line.push('\n');
    writer.write_all(line.as_bytes())?;
    writer.flush()?;
    Ok(())
}

/// Các hàm phía khách viết MỘT lần cho mọi nền tảng: mỗi module truyền (`unix`, `pipe`) chỉ cần
/// có `send_request(path, req)` trong phạm vi.
#[macro_export]
#[doc(hidden)]
macro_rules! client_helpers {
    () => {
        pub fn send_hello(path: &Path) -> Result<u32, IpcError> {
            match send_request(path, &IpcRequest::Hello { v: IPC_VERSION })? {
                IpcMessage::HelloAck { v, protocol } => {
                    if v != IPC_VERSION {
                        Err(IpcError::UnsupportedVersion(v))
                    } else {
                        Ok(protocol)
                    }
                }
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }

        pub fn get_status(path: &Path) -> Result<AgentStatus, IpcError> {
            match send_request(path, &IpcRequest::GetStatus { v: IPC_VERSION })? {
                IpcMessage::Status { status, .. } => Ok(status),
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }

        pub fn reload_config(path: &Path) -> Result<AgentStatus, IpcError> {
            match send_request(path, &IpcRequest::ReloadConfig { v: IPC_VERSION })? {
                IpcMessage::Status { status, .. } => Ok(status),
                IpcMessage::Ok { .. } => get_status(path),
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }

        pub fn set_enabled(path: &Path, enabled: bool) -> Result<AgentStatus, IpcError> {
            match send_request(
                path,
                &IpcRequest::SetEnabled {
                    v: IPC_VERSION,
                    enabled,
                },
            )? {
                IpcMessage::Status { status, .. } => Ok(status),
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }

        pub fn set_raw_entry(path: &Path, active: bool) -> Result<(), IpcError> {
            match send_request(
                path,
                &IpcRequest::SetRawEntry {
                    v: IPC_VERSION,
                    active,
                },
            )? {
                IpcMessage::Ok { .. } => Ok(()),
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }

        pub fn set_trypad_active(path: &Path, active: bool) -> Result<(), IpcError> {
            match send_request(
                path,
                &IpcRequest::SetTrypadActive {
                    v: IPC_VERSION,
                    active,
                },
            )? {
                IpcMessage::Ok { .. } => Ok(()),
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }

        pub fn open_picker(path: &Path, from_trypad: bool) -> Result<(), IpcError> {
            match send_request(
                path,
                &IpcRequest::OpenPicker {
                    v: IPC_VERSION,
                    from_trypad,
                },
            )? {
                IpcMessage::Ok { .. } => Ok(()),
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }

        pub fn insert_symbol(path: &Path, symbol_id: &str, skin_tone: u8) -> Result<(), IpcError> {
            match send_request(
                path,
                &IpcRequest::InsertSymbol {
                    v: IPC_VERSION,
                    symbol_id: symbol_id.to_string(),
                    skin_tone,
                },
            )? {
                IpcMessage::Ok { .. } => Ok(()),
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }

        pub fn insert_sticker(
            path: &Path,
            sticker_id: &str,
            animated: bool,
        ) -> Result<(), IpcError> {
            match send_request(
                path,
                &IpcRequest::InsertSticker {
                    v: IPC_VERSION,
                    sticker_id: sticker_id.to_string(),
                    animated,
                },
            )? {
                IpcMessage::Ok { .. } => Ok(()),
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }

        pub fn dismiss_picker(path: &Path) -> Result<(), IpcError> {
            match send_request(path, &IpcRequest::DismissPicker { v: IPC_VERSION })? {
                IpcMessage::Ok { .. } => Ok(()),
                IpcMessage::Error { message, .. } => {
                    Err(IpcError::Io(std::io::Error::other(message)))
                }
                _ => Err(IpcError::UnsupportedVersion(0)),
            }
        }
    };
}

#[cfg(unix)]
pub mod unix {
    use std::fs;
    use std::io::BufReader;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::io::AsRawFd;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::time::Duration;

    use super::{
        read_bounded_line, write_json_line, AgentStatus, IpcError, IpcMessage, IpcRequest,
        IPC_VERSION,
    };

    /// Luồng kết nối: Unix là `UnixStream`, Windows là `PipeStream`.
    pub type Stream = UnixStream;

    pub fn verify_same_uid(stream: &UnixStream) -> Result<(), IpcError> {
        let fd = stream.as_raw_fd();
        let my_uid = unsafe { libc::geteuid() };

        #[cfg(target_os = "macos")]
        {
            let mut peer_uid: libc::uid_t = 0;
            let mut peer_gid: libc::gid_t = 0;
            let rc = unsafe { libc::getpeereid(fd, &mut peer_uid, &mut peer_gid) };
            if rc != 0 {
                return Err(IpcError::Io(std::io::Error::last_os_error()));
            }
            if peer_uid != my_uid {
                return Err(IpcError::UnauthorizedPeer);
            }
            Ok(())
        }

        #[cfg(target_os = "linux")]
        {
            let mut cred = libc::ucred {
                pid: 0,
                uid: 0,
                gid: 0,
            };
            let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
            let rc = unsafe {
                libc::getsockopt(
                    fd,
                    libc::SOL_SOCKET,
                    libc::SO_PEERCRED,
                    (&mut cred as *mut libc::ucred).cast(),
                    &mut len,
                )
            };
            if rc != 0 {
                return Err(IpcError::Io(std::io::Error::last_os_error()));
            }
            if cred.uid != my_uid {
                return Err(IpcError::UnauthorizedPeer);
            }
            Ok(())
        }

        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let _ = (fd, my_uid);
            Ok(())
        }
    }

    pub fn bind_socket(path: &Path) -> Result<UnixListener, IpcError> {
        let parent = path.parent().ok_or(IpcError::InvalidPath)?;
        fs::create_dir_all(parent)?;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;

        if path.exists() {
            match UnixStream::connect(path) {
                Ok(_) => {
                    return Err(IpcError::Io(std::io::Error::new(
                        std::io::ErrorKind::AddrInUse,
                        "Agent IPC đang chạy trên socket này",
                    )));
                }
                Err(_) => {
                    let _ = fs::remove_file(path);
                }
            }
        }

        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        Ok(listener)
    }

    pub fn connect_verified(path: &Path, timeout: Duration) -> Result<UnixStream, IpcError> {
        let stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        verify_same_uid(&stream)?;
        Ok(stream)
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
}

#[cfg(windows)]
pub mod pipe;

#[cfg(windows)]
pub use pipe as local;
/// Module truyền của nền tảng đang chạy, cùng một bộ hàm.
#[cfg(unix)]
pub use unix as local;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn protocol_lists_all_message_variants_without_keystroke_or_snippet_fields() {
        let requests = [
            IpcRequest::Hello { v: IPC_VERSION },
            IpcRequest::ReloadConfig { v: IPC_VERSION },
            IpcRequest::GetStatus { v: IPC_VERSION },
            IpcRequest::SetEnabled {
                v: IPC_VERSION,
                enabled: true,
            },
            IpcRequest::SetRawEntry {
                v: IPC_VERSION,
                active: true,
            },
            IpcRequest::SetTrypadActive {
                v: IPC_VERSION,
                active: true,
            },
            IpcRequest::OpenPicker {
                v: IPC_VERSION,
                from_trypad: false,
            },
            IpcRequest::InsertSymbol {
                v: IPC_VERSION,
                symbol_id: "u_2764_fe0f".into(),
                skin_tone: 0,
            },
            IpcRequest::InsertSticker {
                v: IPC_VERSION,
                sticker_id: "be-phim-cam-on".into(),
                animated: true,
            },
            IpcRequest::DismissPicker { v: IPC_VERSION },
        ];

        let mut request_cmds = Vec::new();
        for req in &requests {
            let val = serde_json::to_value(req).unwrap();
            let obj = val.as_object().unwrap();
            assert_eq!(obj.get("v").and_then(|v| v.as_u64()), Some(1));
            let cmd = obj.get("cmd").and_then(|v| v.as_str()).unwrap();
            request_cmds.push(cmd.to_string());
            for forbidden in [
                "key",
                "word",
                "trigger",
                "expansion",
                "snippets",
                "buffer",
                "text",
                "glyph",
                "insert",
                "path",
                "clipboard",
            ] {
                assert!(
                    !obj.contains_key(forbidden),
                    "không được chứa trường {forbidden}"
                );
            }
        }
        assert_eq!(
            request_cmds,
            vec![
                "hello",
                "reload_config",
                "get_status",
                "set_enabled",
                "set_raw_entry",
                "set_trypad_active",
                "open_picker",
                "insert_symbol",
                "insert_sticker",
                "dismiss_picker",
            ]
        );

        let status = AgentStatus {
            enabled: true,
            accessibility_trusted: true,
            secure_input: false,
            external_ime: false,
            disabled_by_timeout: false,
            config_warning: None,
            config_revision: 0,
            autostart_pending_approval: false,
        };
        let responses = [
            IpcMessage::Ok { v: IPC_VERSION },
            IpcMessage::HelloAck {
                v: IPC_VERSION,
                protocol: IPC_VERSION,
            },
            IpcMessage::Status {
                v: IPC_VERSION,
                status: status.clone(),
            },
            IpcMessage::StatusChanged {
                v: IPC_VERSION,
                status,
            },
            IpcMessage::OpenPicker {
                v: IPC_VERSION,
                has_target: true,
            },
            IpcMessage::Error {
                v: IPC_VERSION,
                message: "lỗi".into(),
            },
        ];

        let mut kinds = Vec::new();
        for msg in &responses {
            let val = serde_json::to_value(msg).unwrap();
            let obj = val.as_object().unwrap();
            assert_eq!(obj.get("v").and_then(|v| v.as_u64()), Some(1));
            let kind = obj.get("kind").and_then(|v| v.as_str()).unwrap();
            kinds.push(kind.to_string());
        }
        assert_eq!(
            kinds,
            vec![
                "ok",
                "hello_ack",
                "status",
                "status_changed",
                "open_picker",
                "error"
            ]
        );
    }

    #[test]
    fn decode_request_rejects_bad_json_and_wrong_version() {
        assert!(matches!(
            decode_request(r#"{"cmd":"get_status","v":1}"#),
            Ok(IpcRequest::GetStatus { .. })
        ));
        assert!(matches!(
            decode_request(r#"{"cmd":"get_status","v":99}"#),
            Err(IpcMessage::Error { .. })
        ));
        assert!(matches!(
            decode_request("không phải json"),
            Err(IpcMessage::Error { .. })
        ));
    }

    /// Server thử cho các test pipe: trả lời như agent (đọc dòng, `decode_request`).
    #[cfg(windows)]
    fn serve_one(stream: local::Stream) {
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        loop {
            let line = match read_bounded_line(&mut reader) {
                Ok(l) => l,
                Err(IpcError::LineTooLong) => {
                    let _ = write_json_line(
                        &mut writer,
                        &IpcMessage::Error {
                            v: IPC_VERSION,
                            message: "dòng quá dài".into(),
                        },
                    );
                    return;
                }
                Err(_) => return,
            };
            let resp = match decode_request(&line) {
                Err(e) => e,
                Ok(IpcRequest::Hello { .. }) => IpcMessage::HelloAck {
                    v: IPC_VERSION,
                    protocol: IPC_VERSION,
                },
                Ok(IpcRequest::SetEnabled { enabled, .. }) => IpcMessage::Status {
                    v: IPC_VERSION,
                    status: AgentStatus {
                        enabled,
                        ..AgentStatus::default()
                    },
                },
                Ok(_) => IpcMessage::Status {
                    v: IPC_VERSION,
                    status: AgentStatus {
                        enabled: true,
                        ..AgentStatus::default()
                    },
                },
            };
            if write_json_line(&mut writer, &resp).is_err() {
                return;
            }
        }
    }

    #[cfg(windows)]
    fn test_pipe_path(tag: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(format!(
            r"\\.\pipe\xone-type-test-{}-{tag}",
            std::process::id()
        ))
    }

    #[cfg(windows)]
    fn spawn_server(path: &std::path::Path) -> local::PipeListener {
        local::bind_socket(path).unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn pipe_roundtrip_version_and_too_long() {
        use std::io::Write;
        use std::sync::Arc;
        use std::thread;
        use std::time::Duration;

        let path = test_pipe_path("roundtrip");
        let listener = Arc::new(spawn_server(&path));
        let l = Arc::clone(&listener);
        thread::spawn(move || {
            for s in l.incoming() {
                let s = s.unwrap();
                local::verify_same_uid(&s).unwrap();
                thread::spawn(move || serve_one(s));
            }
        });

        assert_eq!(local::send_hello(&path).unwrap(), IPC_VERSION);
        assert!(local::get_status(&path).unwrap().enabled);
        assert!(!local::set_enabled(&path, false).unwrap().enabled);

        // Sai phiên bản: server trả Error, không làm gì.
        let mut s = local::connect_verified(&path, Duration::from_secs(2)).unwrap();
        s.write_all(b"{\"cmd\":\"get_status\",\"v\":7}\n").unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let msg: IpcMessage = serde_json::from_str(&read_bounded_line(&mut r).unwrap()).unwrap();
        assert!(matches!(msg, IpcMessage::Error { .. }));

        // Dòng quá dài: phía gửi tự chặn, và server cũng từ chối nếu nhận phải.
        let huge = IpcRequest::InsertSticker {
            v: IPC_VERSION,
            sticker_id: "x".repeat(MAX_LINE_BYTES),
            animated: false,
        };
        assert!(matches!(
            write_json_line(&mut s, &huge),
            Err(IpcError::LineTooLong)
        ));
        let mut raw = vec![b'a'; MAX_LINE_BYTES + 100];
        raw.push(b'\n');
        s.write_all(&raw).unwrap();
        let msg: IpcMessage = serde_json::from_str(&read_bounded_line(&mut r).unwrap()).unwrap();
        assert!(matches!(msg, IpcMessage::Error { .. }));
    }

    #[cfg(windows)]
    #[test]
    fn pipe_two_clients_at_once() {
        use std::sync::Arc;
        use std::thread;

        let path = test_pipe_path("two");
        let listener = Arc::new(spawn_server(&path));
        let l = Arc::clone(&listener);
        thread::spawn(move || {
            for s in l.incoming() {
                let s = s.unwrap();
                thread::spawn(move || serve_one(s));
            }
        });
        let clients: Vec<_> = (0..2)
            .map(|_| {
                let p = path.clone();
                thread::spawn(move || {
                    for _ in 0..25 {
                        assert!(local::get_status(&p).unwrap().enabled);
                    }
                })
            })
            .collect();
        for c in clients {
            c.join().unwrap();
        }
    }

    #[cfg(windows)]
    #[test]
    fn second_server_cannot_take_the_pipe_name() {
        let path = test_pipe_path("first");
        let _first = spawn_server(&path);
        assert!(local::bind_socket(&path).is_err());
    }

    #[test]
    fn rejects_oversized_line() {
        let too_long = format!("{}\n", "a".repeat(MAX_LINE_BYTES + 10));
        let mut reader = BufReader::new(Cursor::new(too_long.into_bytes()));
        assert!(matches!(
            read_bounded_line(&mut reader),
            Err(IpcError::LineTooLong)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn unix_socket_roundtrip_and_uid_check() {
        use std::os::unix::fs::PermissionsExt;
        use std::thread;
        use std::time::Duration;

        let dir = tempfile::tempdir().unwrap();
        let sock_path = dir.path().join("priv").join("control.sock");
        let listener = unix::bind_socket(&sock_path).unwrap();

        let mode = std::fs::metadata(&sock_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);

        let srv = thread::spawn(move || {
            for stream_res in listener.incoming().take(3) {
                let stream = stream_res.unwrap();
                unix::verify_same_uid(&stream).unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut writer = stream;
                let line = read_bounded_line(&mut reader).unwrap();
                let req: IpcRequest = serde_json::from_str(&line).unwrap();
                let resp = match req {
                    IpcRequest::Hello { .. } => IpcMessage::HelloAck {
                        v: IPC_VERSION,
                        protocol: IPC_VERSION,
                    },
                    IpcRequest::GetStatus { .. } => IpcMessage::Status {
                        v: IPC_VERSION,
                        status: AgentStatus {
                            enabled: true,
                            accessibility_trusted: true,
                            secure_input: false,
                            external_ime: false,
                            disabled_by_timeout: false,
                            config_warning: None,
                            config_revision: 0,
                            autostart_pending_approval: false,
                        },
                    },
                    IpcRequest::SetEnabled { enabled, .. } => IpcMessage::Status {
                        v: IPC_VERSION,
                        status: AgentStatus {
                            enabled,
                            accessibility_trusted: true,
                            secure_input: false,
                            external_ime: false,
                            disabled_by_timeout: false,
                            config_warning: None,
                            config_revision: 0,
                            autostart_pending_approval: false,
                        },
                    },
                    IpcRequest::ReloadConfig { .. }
                    | IpcRequest::SetRawEntry { .. }
                    | IpcRequest::SetTrypadActive { .. }
                    | IpcRequest::OpenPicker { .. }
                    | IpcRequest::InsertSymbol { .. }
                    | IpcRequest::InsertSticker { .. }
                    | IpcRequest::DismissPicker { .. } => IpcMessage::Ok { v: IPC_VERSION },
                };
                write_json_line(&mut writer, &resp).unwrap();
            }
        });

        assert_eq!(unix::send_hello(&sock_path).unwrap(), IPC_VERSION);
        assert!(unix::get_status(&sock_path).unwrap().enabled);
        assert!(!unix::set_enabled(&sock_path, false).unwrap().enabled);
        srv.join().unwrap();
        let _ = Duration::from_millis(1);
    }
}
