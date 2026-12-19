# Đóng Góp Cho XONE Type (Contributing Guide)

Cảm ơn bạn đã quan tâm và đồng hành cùng **XONE Type** — dự án mã nguồn mở phát triển bởi [**XONE Media**](https://xone.vn)!

## Quy trình đóng góp

1. **Fork** repository này về tài khoản GitHub của bạn.
2. Tạo nhánh mới theo quy ước:
   - `feat/ten-tinh-nang` (tính năng mới)
   - `fix/mo-ta-loi` (sửa lỗi)
   - `docs/noi-dung` (cập nhật tài liệu)
3. Chạy kiểm tra bắt buộc trước khi gửi Pull Request:
   ```bash
   cargo test --workspace
   cargo fmt --all -- --check
   ```
4. Tạo **Pull Request** mô tả rõ vấn đề, cách kiểm thử và ảnh chụp màn hình (nếu thay đổi UI).

## Ghi công & Giấy phép

Mọi đóng góp được hợp nhất vào repository sẽ được phân phối theo giấy phép **MIT License** và giữ nguyên thông báo bản quyền của **XONE Media (`xone.vn`)** cùng danh sách cộng tác viên trên GitHub.
