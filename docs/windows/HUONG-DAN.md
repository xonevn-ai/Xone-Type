# XONE Type cho Windows: hướng dẫn dùng bản thử 0.1.0

Bộ gõ tiếng Việt mã nguồn mở (MIT). Bản thử này chạy ngay, không cần cài đặt, và **chưa ký số**.

## Yêu cầu

- Windows 10 22H2 hoặc Windows 11, bản 64-bit.
- Cửa sổ Cài đặt cần WebView2. Windows 11 có sẵn. Máy thiếu WebView2 thì cửa sổ Cài đặt không mở được, nhưng **gõ tiếng Việt vẫn chạy**.

## Cài và chạy

1. Giải nén tệp `.zip` vào một thư mục cố định, ví dụ `C:\Users\<tên>\Apps\XONE Type`.
2. Mở `xone-agent.exe`.
3. Lần đầu, Windows có thể hiện **"Windows protected your PC"** (SmartScreen), vì bản thử chưa có chữ ký số. Bấm **More info**, rồi **Run anyway**.
   - Đối chiếu mã SHA-256 của tệp zip với tệp `.sha256` đi kèm trên trang phát hành trước khi chạy.
   - Đừng tắt SmartScreen hay phần mềm diệt virus để chạy XONE Type.
4. Biểu tượng ở khay hệ thống (bấm mũi tên **^** cạnh đồng hồ nếu không thấy):
   - **V**: đang gõ tiếng Việt.
   - **E**: đang gõ tiếng Anh.
   - **!**: đang tạm dừng (ví dụ Windows đang bật bộ gõ khác).

## Dùng

- **Ctrl+Shift** (nhấn rồi thả, không kèm phím khác): đổi Việt/Anh.
- Bấm vào biểu tượng ở khay để chọn Telex/VNI, kiểu dấu (hoà / hòa), mở **Cài đặt…** hoặc **Thoát**.
- Cấu hình nằm ở `%APPDATA%\XONE Type\config.toml`.
- **Khởi động cùng Windows:** mặc định tắt; bật trong Cài đặt.

## Giới hạn đã biết

| Trường hợp | Hiện tượng |
|:---|:---|
| Cửa sổ chạy quyền Administrator | Windows không cho bộ gõ chạy quyền thường chèn chữ vào đó. XONE Type đứng yên, không treo, không nuốt phím. Muốn gõ tiếng Việt ở đó thì dùng bộ gõ của Windows. |
| Windows PowerShell 5.1 (PSReadLine 2.0) | Chữ có dấu bị rơi. Command Prompt gõ bình thường. |
| Đang chọn bàn phím Vietnamese hoặc Trung/Nhật/Hàn của Windows | XONE Type tự tạm dừng (biểu tượng **!**). Chọn **ENG** để dùng XONE Type. |
| Ô mật khẩu | XONE Type cho phím đi thẳng, không bỏ dấu. |
| Remote Desktop | Windows có thể đồng bộ ngôn ngữ nhập từ máy bạn đang ngồi sang máy từ xa; nếu máy từ xa chuyển sang Vietnamese thì XONE Type tự tạm dừng. |

Bản thử **chưa có**: bảng emoji và sticker, bộ cài `.msi`.

## Gỡ

1. Nếu đã bật **Khởi động cùng Windows**, tắt nó trong Cài đặt.
2. Bấm biểu tượng ở khay, chọn **Thoát XONE Type**.
3. Xoá thư mục đã giải nén. Muốn xoá cả cấu hình thì xoá thêm `%APPDATA%\XONE Type`.

## Báo lỗi

Mở issue tại <https://github.com/xonevn-ai/Xone-Type/issues>. Ghi rõ: phiên bản Windows, ứng dụng đang gõ, bạn gõ phím gì và chữ hiện ra là gì. Đừng dán mật khẩu hay nội dung riêng tư.
