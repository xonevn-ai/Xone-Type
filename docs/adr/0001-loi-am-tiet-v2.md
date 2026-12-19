# ADR-0001: Lõi v2 — bảng luật âm tiết, kết quả là lệnh sửa

**Trạng thái:** Chấp nhận · **Ngày:** 2026-12-19 · **Người quyết:** chủ dự án

## Bối cảnh

Lõi v0.1 (commit `b4c51a3`) qua 9/9 test, nhưng chạy thử ngoài bộ test cho thấy:

| Vấn đề | Đo được |
|:---|:---|
| Không kiểm âm tiết | `pizza`→`pia`, `camera`→`cẩme`, `java`→`jâv`, `params`→`pấm` |
| Danh sách chặn làm mất từ Việt | không gõ được `rút` (`rust`), `lít` (`list`), `trút` (`trust`) |
| `w` sau phụ âm không thành `ư` | `tw`, `sw`, `nhw` giữ nguyên |
| Sai cụm `uơ/ươ` | `dduwocj`→`đựoc`, `thuowr`→`thưở`, `quow`→`qươ` |
| Kiểu cũ không dời dấu khi có âm cuối | `hoafn`→`hòan`, `toasn`→`tóan` |
| Hoàn nguyên sai | `AAA`→`Aa`, `DDD`→`Dd`, `uoww`→`ưow`; VNI `a88`→`a`, `d99`→`dd` |
| Backspace làm lệch bộ đệm | còn `tiến` trên màn hình, phím thô là `tieeng` |
| Bộ đệm không xoá khi `enabled = false` | giữ nguyên cả câu đã gõ, trái `SECURITY.md` |
| `ProcessResult` không đủ cho tầng OS | không có số ký tự cần xoá; khi ngắt từ chỉ trả `" "` |

Tốc độ không phải vấn đề: khoảng 0,5 µs/phím (bản release, máy Mac phát triển).

Trong 461 từ của danh sách chặn, Telex làm biến dạng 261 từ. Chỉ **14** từ trong đó ra một âm tiết Việt hợp lệ: `core host list major queue reset rust test theme there these this tree trust`. 247 từ còn lại nhận ra được bằng luật âm tiết, không cần từ điển.

## Quyết định

### 1. Trạng thái và luồng xử lý

```text
phím → strokes (phím thô) → compose(strokes, config) → chuỗi mới
                                    so với chuỗi đang hiển thị → Edit
```

- `compose` là hàm thuần, chạy lại từ đầu mỗi phím. Một từ dài tối đa 32 phím; quá thì giữ phím thô đến hết từ.
- Engine giữ `strokes` và `displayed`. Không có trạng thái biến đổi nào khác.

```rust
pub enum Key { Char(char), Backspace, Boundary(char), Restore }

pub struct Edit<'a> {
    pub delete: u8,       // số ký tự NFC cần xoá lùi
    pub insert: &'a str,  // luôn là NFC
    pub consume: bool,    // false: để OS xử lý phím gốc như bình thường
}
```

Phím chỉ nối thêm đúng ký tự của nó thì trả `consume = false`. Phần lớn phím đi qua mà không phải chèn gì.

### 2. Kiểm âm tiết bằng bảng hằng

Tách từ thành `âm đầu + vần + thanh`. Bảng gồm khoảng 27 âm đầu và 160 vần. Luật kèm theo: `k/gh/ngh` chỉ đi với `e ê i y`; vần kết thúc bằng `c ch p t` chỉ nhận sắc hoặc nặng.

| Kết quả | Ý nghĩa | Xử lý |
|:---|:---|:---|
| Hợp lệ | là âm tiết Việt | hiện bản có dấu |
| Còn khả năng | thêm dấu phụ hoặc chữ thì hợp lệ (`tieng`, `ngh`) | hiện bản có dấu |
| Không hợp lệ | không cách nào thành âm tiết Việt | trả về phím thô |

Khi ngắt từ, trạng thái "còn khả năng" mà đã bị biến đổi cũng trả về phím thô.

**Ngoại lệ phải có:** vần `ăk` và âm đầu `kr` cho địa danh (`Đắk Lắk`, `Krông`); `đ` đi với phụ âm, không nguyên âm, cho chữ viết tắt (`đc`, `đk`, `ĐHQG`).

### 3. Luật gõ

- **Vị trí dấu thanh** tính lại mỗi lần `compose`, nên gõ dấu ở đâu trong từ cũng được và tự dời khi có âm cuối.
- **`uo` + `w`:** vần mở ra `uơ` (`thuở`, `huơ`, `quơ`); có âm cuối hoặc bán nguyên âm ra `ươ`. `ưo` + âm cuối tự thành `ươ` (`dduwocj`→`được`).
- **`w` sau phụ âm đầu** ra `ư`.
- **Gõ lặp** trả đúng phím gốc, đúng hoa/thường, rồi khoá biến đổi đến hết từ.
- **`z` và `0`** chỉ bị nuốt khi từ đang có thanh để xoá.
- **Tốc ký cuối từ `g/h/k`** đổi âm cuối trước khi tra bảng. Mặc định tắt. `k`→`ch` nhường cho `ăk`.
- **Backspace** xoá đúng ký tự cuối trên màn hình và bỏ các phím tạo ra nó. Phím thanh được giữ nếu từ vẫn còn nguyên âm. Dấu chỉ được đặt lại ở phím kế tiếp.

### 4. Từ điển chỉ xử lý phần mơ hồ

Từ mơ hồ nằm trong một file dữ liệu (`data/english_wins.txt`), mỗi từ có bên mặc định thắng. Danh sách gồm cả từ tiếng Anh có chữ đôi bị luật gõ lặp làm hỏng (`error`→`eror`, `buffer`, `issue`, `message`, `office`, `password`, `session`, `suffix`, `www`), và `params` (ra `pấm`, là âm tiết hợp lệ). Đề xuất ban đầu:

- **Tiếng Việt thắng:** `list rust this trust`
- **Tiếng Anh thắng:** `buffer core error host issue major message office params password queue reset session suffix test theme there these tree www`

Người dùng đổi được từng từ. Quyết định ở lúc ngắt từ, không ở giữa từ. Nguồn 10.000 từ tiếng Anh dùng trong CI để tìm thêm từ mơ hồ; chỉ phần mơ hồ được nhúng.

### 5. Riêng tư

- `enabled = false`: không lưu phím nào.
- Xoá bằng `zeroize` khi reset. Kiểu chứa phím thô không có `Debug`.

### 6. Ra khỏi lõi

`ShortcutProfile`, `OsPlatform` và nhớ trạng thái theo ứng dụng chuyển sang `xone-session`. Macro ở lại lõi; biến `@date`, `@time` do tầng ngoài cấp giá trị.

Chuyển đổi vùng chọn là các hàm thuần riêng: đổi hoa/thường, bỏ dấu, chuẩn hoá NFC. **Không làm "thêm dấu" tự động** ở v1: đó là bài toán mô hình ngôn ngữ, không phải luật.

## Phương án đã xét

| Phương án | Được | Mất |
|:---|:---|:---|
| Vá lõi hiện tại | ít việc lúc đầu | vẫn là chuỗi `if` sửa trên chữ đã có dấu; backspace và dời dấu tiếp tục lệch |
| FST hoặc trie 7.000 âm tiết + 10.000 từ | tra nhanh | khó giải thích vì sao một từ bị từ chối, khó xử lý trạng thái "còn khả năng"; tốc độ dư thừa |
| **Bảng luật + dựng lại từ phím thô** | dễ kiểm, một nguồn trạng thái | phải viết lại lõi; địa danh và từ mượn cần ngoại lệ |

## Điều kiện nghiệm thu

1. Mọi ca trong bảng Bối cảnh ra kết quả đúng.
2. Mọi âm tiết trong danh sách đối chiếu gõ ra đúng, với cả kiểu gõ dấu sát nguyên âm và dấu cuối từ, ở Telex và VNI, kiểu dấu mới và cũ. Danh sách phải có giấy phép cho phép dùng lại.
3. Trong danh sách tiếng Anh, chỉ từ có tên trong file mơ hồ được phép ra khác phím thô.
4. Fuzz: không panic; áp `Edit` liên tiếp lên màn hình giả luôn khớp `displayed`; đầu ra luôn là NFC.
5. Tắt bộ gõ thì bộ đệm luôn rỗng.

## Hệ quả

- API đổi không tương thích. Chưa có ai dùng nên đây là lúc rẻ nhất.
- `process_str` phải chạy trên chính `Key`/`Edit`, không có đường xử lý riêng như hiện nay.
