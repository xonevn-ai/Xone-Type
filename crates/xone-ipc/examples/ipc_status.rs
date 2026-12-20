//! Hỏi agent XONE Type đang chạy qua kênh điều khiển (Unix socket / named pipe) và in trạng thái.
//! `cargo run -p xone-ipc --example ipc_status`

fn main() {
    let path = match xone_ipc::default_socket_path() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Không xác định được kênh điều khiển: {e}");
            std::process::exit(2);
        }
    };
    println!("kênh: {}", path.display());
    match xone_ipc::local::send_hello(&path) {
        Ok(v) => println!("hello: giao thức {v}"),
        Err(e) => {
            eprintln!("Agent chưa chạy hoặc từ chối kết nối: {e}");
            std::process::exit(1);
        }
    }
    match xone_ipc::local::get_status(&path) {
        Ok(s) => println!(
            "trạng thái: bật={} ô_mật_khẩu={} bộ_gõ_khác={} cấu_hình_rev={}",
            s.enabled, s.secure_input, s.external_ime, s.config_revision
        ),
        Err(e) => eprintln!("get_status lỗi: {e}"),
    }
}
