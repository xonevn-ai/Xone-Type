# Lõi âm tiết v2 — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Thay lõi v0.1 bằng lõi kiểm âm tiết theo bảng luật, trả về lệnh sửa mà tầng OS dùng được ngay.

**Architecture:** Engine giữ phím thô (`strokes`) và chữ đang hiển thị (`displayed`). Mỗi phím, `compose` dựng lại từ đầu; engine so với `displayed` để ra `Edit`. Từ điển chỉ được hỏi lúc ngắt từ.

**Tech Stack:** Rust 2021 stable; `zeroize`, `unicode-normalization`; `proptest` (chỉ khi test); `serde` tuỳ chọn.

**Spec:** `docs/adr/0001-loi-am-tiet-v2.md`

## Global Constraints

- `xone-ime-core` không phụ thuộc crate nào khác trong workspace, không gọi API hệ điều hành.
- Một từ tối đa 32 phím.
- Mọi chữ đưa ra là Unicode NFC.
- `enabled = false`: không lưu phím nào. Xoá bộ đệm bằng `zeroize`. Kiểu chứa phím không có `Debug`.
- Không chép mã từ OpenKey, ibus-bamboo, fcitx5-lotus, VnKey (GPL-3.0).
- `compose < 10 µs`, bản release.
- Mỗi task kết thúc với `cargo test --workspace`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` đều sạch.
- Nhánh `feat/core-v2`, tách từ `docs/adr-kien-truc`. Không push.

## Review Focus

1. Gõ khi bật Caps Lock: `VIEETJ` → `VIỆT`, `DDHQG` → `ĐHQG` (Task 2).
2. Giữ phím lâu, từ quá 32 phím: không panic, phím đi thẳng đến hết từ (Task 4).
3. Backspace khi không còn gì trong bộ đệm: để OS tự xoá, không sinh lệnh (Task 4).
4. Đổi cấu hình hoặc tắt bộ gõ giữa từ: bộ đệm xoá sạch, chữ trên màn hình giữ nguyên (Task 4).
5. Ký tự ngoài ASCII (`é` từ bố cục khác, emoji): từ chuyển sang giữ nguyên phím thô (Task 2).

## Cấu trúc file trong `crates/xone-ime-core/`

| File | Việc |
|:---|:---|
| `src/lib.rs` | khai báo module, xuất API |
| `src/config.rs` | `EngineConfig`, `InputMethod`, `ToneStyle` (chuyển từ `lib.rs`) |
| `src/chars.rs` | chữ cái, dấu phụ, thanh, ghép thành ký tự NFC |
| `src/syllable.rs` | bảng âm đầu/vần, phân loại, đặt dấu |
| `src/compose.rs` | phím thô → chữ |
| `src/engine.rs` | `Key`, `Edit`, `Engine` |
| `src/lexicon.rs` + `data/english_wins.txt` | từ mà phím thô thắng |
| `src/macros.rs` | `MacroTable` (chuyển từ `lib.rs`) |
| `src/text.rs` | chuyển đổi văn bản |
| `tests/` | `compose.rs`, `engine.rs`, `corpus.rs`, `properties.rs`, `data/` |

---

### Task 1: Bảng âm tiết, phân loại, đặt dấu

**Files:** Create `src/config.rs`, `src/chars.rs`, `src/syllable.rs`; Modify `src/lib.rs`. Test nằm trong `syllable.rs`.

**Interfaces — Produces:**

```rust
// chars.rs
pub enum Mark { None, Breve, Circumflex, Horn, Stroke }
pub enum Tone { None, Acute, Grave, Hook, Tilde, DotBelow }
pub struct Letter { pub base: char /* chữ thường, chưa dấu */, pub mark: Mark, pub upper: bool }
impl Letter { pub fn to_char(self, tone: Tone) -> char }
pub fn parse_char(c: char) -> Option<(Letter, Tone)>;
// syllable.rs
pub enum Verdict { Valid, Plausible, Invalid }
pub fn classify(letters: &[Letter], tone: Tone) -> Verdict;
pub fn tone_index(letters: &[Letter], style: ToneStyle) -> Option<usize>;
pub fn render(letters: &[Letter], tone: Tone, style: ToneStyle) -> String;
```

**Dữ liệu cố định:**

```text
ÂM ĐẦU  (rỗng) b c ch d đ g gh gi h k kh kr l m n ng ngh nh p ph qu r s t th tr v x
VẦN     a ac ach ai am an ang anh ao ap at au ay ă ăc ăk ăm ăn ăng ăp ăt
        âc âm ân âng âp ât âu ây  e ec em en eng eo ep et  ê êch êm ên ênh êp êt êu
        i ia ich im in inh ip it iu iêc iêm iên iêng iêp iêt iêu
        o oc oi om on ong ooc oong op ot oa oac oach oai oam oan oang oanh oao oap oat oay
        oăc oăm oăn oăng oăt oe oen oeo oet
        ô ôc ôi ôm ôn ông ôp ôt  ơ ơi ơm ơn ơp ơt
        u ua uc ui um un ung up ut uân uâng uât uây uê uêch uênh uôc uôi uôm uôn uông uôt
        uơ uy uya uych uyên uyêt uyn uynh uyp uyt uyu
        ư ưa ưc ưi ưm ưng ưt ưu ươc ươi ươm ươn ương ươp ươt ươu  y yêm yên yêng yêt yêu
CHỈ SAU qu   ych ynh yp yt
```

`ă` đứng một mình là Plausible, không Valid.

**Luật phân loại:**
- Valid = có cách tách âm đầu + vần khớp bảng và đủ điều kiện: `k gh ngh` chỉ trước `e ê i y`; `c ng` không trước `e ê i y`; `g` không trước `e ê y`; `gi` không trước vần bắt đầu bằng `i`; `qu` không trước vần bắt đầu bằng `u`, `ư`; `yê…` chỉ sau âm đầu rỗng hoặc `qu`; vần kết thúc `c ch k p t` phải có sắc hoặc nặng.
- Plausible = chưa Valid nhưng thêm chữ, thêm dấu phụ hoặc thêm thanh thì Valid. Dấu phụ và thanh **đã có** phải tương thích; riêng `uơ`, `ưo`, `ươ` được coi là tiền tố của nhóm `ươ…`.
- `đ` đứng đầu, không nguyên âm, theo sau chỉ là phụ âm: Valid.
- Còn lại Invalid.

**Vị trí thanh:** chữ có dấu phụ, lấy chữ cuối cùng trong số đó (`ươ` → `ơ`). Không có dấu phụ: vần một nguyên âm → chính nó; có âm cuối → nguyên âm cuối; ba nguyên âm → giữa; `oa oe uy` mở → sau (Modern) hoặc trước (Traditional); còn lại → trước. `u` của `qu` và `i` của `gi` không tính khi sau nó còn nguyên âm.

- [ ] **Step 1: Viết test** `classify_table` và `tone_position`. Helper `c(s)` tách chuỗi bằng `parse_char` rồi gọi `classify`.

```rust
for s in ["nước","thuở","quơ","được","giếng","gì","quýt","khuỷu","đắk","krông","đc","yêu","ủa"] { assert_eq!(c(s), Verdict::Valid, "{s}"); }
for s in ["tieng","ngh","q","ưo","cac","ă","tiê"] { assert_eq!(c(s), Verdict::Plausible, "{s}"); }
for s in ["càc","cáe","ưh","pz","gê","kà","ễp","bânn"] { assert_eq!(c(s), Verdict::Invalid, "{s}"); }
// (chữ không thanh, thanh) → (Modern, Traditional)
("hoa",Grave)→("hoà","hòa"); ("hoan",Grave)→("hoàn","hoàn"); ("thuy",Acute)→("thuý","thúy");
("toan",Acute)→("toán","toán"); ("quy",Acute)→("quý","quý"); ("gia",Grave)→("già","già");
("mua",Grave)→("mùa","mùa"); ("ngoai",Grave)→("ngoài","ngoài"); ("thuơ",Hook)→("thuở","thuở")
```

- [ ] **Step 2:** `cargo test -p xone-ime-core syllable` → lỗi biên dịch vì chưa có hàm.
- [ ] **Step 3:** Viết ba file theo các luật trên.
- [ ] **Step 4:** Chạy lại → PASS; 9 test cũ vẫn PASS.
- [ ] **Step 5:** Commit `feat(core): bảng âm tiết, phân loại và đặt dấu`.

### Task 2: `compose` cho Telex

**Files:** Create `src/compose.rs`, `tests/compose.rs`.

**Interfaces — Consumes:** Task 1. **Produces:**

```rust
pub enum Outcome { Valid, Plausible, Literal, Reverted }
pub struct Composed { pub text: String, pub outcome: Outcome, pub letters: Vec<Letter>, pub tone: Tone }
pub fn compose(strokes: &[char], cfg: &EngineConfig) -> Composed;
```

**Thuật toán** — duyệt từng phím:
1. Đang khoá (`Reverted`): phím dấu phụ luôn nối nguyên phím; phím thanh vẫn có tác dụng (để xử lý từ mượn có `oo` như `sooocs`→`soóc`) nếu các chữ hiện có cộng thanh đó là **Valid** (không nhận Plausible), ngược lại nối nguyên phím.
2. Phím thanh, khi đã có nguyên âm: thanh đang có trùng phím này **và phím ngay trước cùng phím này** (không kể hoa/thường) → bỏ thanh, nối nguyên phím, khoá; nếu không liền nhau thì là chữ thường. `z` khi chưa có thanh → chữ thường. Còn lại đặt thử; nếu `classify` ra Invalid thì coi là chữ thường.
3. Phím dấu phụ (`a e o w`, và `d` khi chữ đầu là `d/đ`): cùng cách làm, lặp lại **khi hai phím liền nhau** thì bỏ dấu, nối nguyên phím, khoá; không liền nhau thì coi là chữ thường. Thử nguyên âm từ phải sang trái, lấy chữ đầu tiên không ra Invalid (`muaw`→`mưa`, `quaw`→`quă`). `w` trên `uo` gắn móc cả hai và lặp lại (liền nhau) thì bỏ cả hai; chỉ đặt lại `explicit_u_horn = false` khi `u` chưa có móc. `w` không có nguyên âm nào để gắn → thành `ư`; lặp lại (liền nhau) thì thành `w`.
4. Còn lại: nối chữ.

Trước khi phân loại, chuẩn hoá cụm `uo` có móc (không tính `u` của `qu`): có âm cuối hoặc `i/u` theo sau → `ươ`; vần mở → `uơ`, trừ khi người dùng tự gõ `w` riêng cho `u`.

Kết quả: đã khoá → Reverted; Invalid → Literal với `text` bằng phím thô; còn lại theo `classify`. Ký tự ngoài `A–Z a–z 0–9` → Literal.

- [ ] **Step 1: Viết test** (`t(s)` trả `compose(s).text`, cấu hình mặc định):

```rust
// tiếng Việt
"dduwocj"→"được" "thuowr"→"thuở" "quow"→"quơ" "thuowngf"→"thường" "tw"→"tư" "nhw"→"như" "wr"→"ử" "muaw"→"mưa" "luuw"→"lưu"
"tieesng"→"tiếng" "tiengse"→"tiếng" "hoafn"→"hoàn" "khuyur"→"khuỷu" "gif"→"gì" "ddawsk"→"đắk" "ddc"→"đc"
// giữ phím thô
"pizza" "camera" "java" "banana" "tesla" "expect" "window" "what" "case" "exit" → chính nó
// gõ lặp
"aaa"→"aa" "AAA"→"AA" "ddd"→"dd" "DDD"→"DD" "uoww"→"uow" "ass"→"as" "tesst"→"test"
// Review Focus 1 và 5
"VIEETJ"→"VIỆT" "DDHQG"→"ĐHQG" "caés"→"caés"
// Traditional
"hoafn"→"hoàn" "toasn"→"toán" "hoaf"→"hòa"
```

- [ ] **Step 2:** `cargo test -p xone-ime-core --test compose` → FAIL.
- [ ] **Step 3:** Viết `compose`.
- [ ] **Step 4:** Chạy lại → PASS.
- [ ] **Step 5:** Commit `feat(core): compose Telex từ phím thô`.

### Task 3: VNI và tốc ký

**Files:** Modify `src/compose.rs`, `src/config.rs`, `tests/compose.rs`.

**Interfaces — Produces:** `EngineConfig.quick_consonant_end: bool` (mặc định `false`).

- VNI dùng chung thuật toán: `1–5` thanh, `0` xoá thanh, `6` mũ, `7` móc, `8` trăng, `9` gạch đ. Phím số không áp được là chữ thường.
- Tốc ký đầu từ (cờ có sẵn): `f→ph j→gi w→qu`. Cuối từ: `g→ng h→nh k→ch` khi ngay trước là nguyên âm; bỏ qua `k` nếu vần là `ă`. Đổi trước khi phân loại.

- [ ] **Step 1: Viết test:**

```rust
// VNI
"Vie6t5"→"Việt" "nu7o7c1"→"nước" "d9a"→"đa" "a66"→"a6" "a88"→"a8" "o77"→"o7" "d99"→"d9" "a10"→"a"
"covid19"→"covid19" "windows11"→"windows11" "mp3"→"mp3" "co2"→"cò"
// Telex, bật tốc ký
"far"→"phả" "jaf"→"già" "tags"→"táng" "nhah"→"nhanh" "saks"→"sách" "ddawsk"→"đắk"
```

(`co2`→`cò` là giới hạn đã biết của VNI.)

- [ ] **Step 2:** Chạy → FAIL. **Step 3:** Viết. **Step 4:** Chạy → PASS.
- [ ] **Step 5:** Commit `feat(core): VNI và tốc ký phụ âm cuối`.

### Task 4: `Engine`, `Key`, `Edit`

**Files:** Create `src/engine.rs`, `tests/engine.rs`; Modify `Cargo.toml` (`zeroize`).

**Interfaces — Consumes:** `compose`. **Produces:**

```rust
pub enum Key { Char(char), Backspace, Boundary(char), Restore }
pub struct Edit<'a> { pub delete: u8, pub insert: &'a str, pub consume: bool }
pub struct Engine { /* không Debug */ }
impl Engine {
    pub fn new(cfg: EngineConfig) -> Self;
    pub fn press(&mut self, key: Key) -> Edit<'_>;
    pub fn reset(&mut self);
    pub fn set_config(&mut self, cfg: EngineConfig); // reset trước khi đổi
    pub fn displayed(&self) -> &str;
    pub fn is_idle(&self) -> bool;                   // không còn phím nào trong bộ đệm
}
/// Áp Edit lên màn hình giả; dùng cho test và playground.
pub fn type_keys(engine: &mut Engine, keys: &str) -> String; // '\u{8}' = Backspace, '\u{1b}' = Restore
```

**Hợp đồng với tầng OS:**
- `consume = true`: nuốt phím gốc, áp `Edit`.
- `consume = false`, `Edit` rỗng: để phím gốc đi qua.
- `consume = false`, `Edit` không rỗng (chỉ gặp ở `Boundary`): áp `Edit` **trước**, rồi mới phát phím gốc. `insert` không chứa ký tự ngắt.

**Backspace:** `consume = false`, `Edit` rỗng; OS tự xoá. Engine bỏ chữ cuối, rồi dựng lại `strokes` bằng cách mã hoá ngược các chữ còn lại cộng phím thanh nếu từ còn nguyên âm. Từ Literal: bỏ phím cuối. Từ Reverted: `strokes` thành đúng chữ còn hiển thị, giữ khoá.

**Restore:** nếu `displayed` khác phím thô thì thay bằng phím thô, khoá, `consume = true`; nếu không thì để `Esc` đi qua.

**Phím thứ 33:** xoá bộ đệm, mọi phím đi qua đến `Boundary`.

- [ ] **Step 1: Viết test:**

```rust
fn edit_is_minimal()      // "tieng" đều consume=false; 's' → delete 3, insert "éng"
fn type_sentence()        // "tooi ddang gox tieengs vieetj" → "tôi đang gõ tiếng việt"
fn backspace_keeps_tone() // "tieengs\u{8}" → "tiến"; "hoaf\u{8}" → "ho"; "hoaf\u{8}e" → "hoè"
fn backspace_horn_pair()  // "nuow\u{8}" → "nu" (màn hình là "nuơ"); gõ tiếp "i" → "nui"
fn backspace_when_idle()  // Edit rỗng, consume=false, is_idle()
fn restore()              // "vieetj\u{1b}" → "vieetj"; Restore khi "ban" → consume=false
fn long_word()            // 200 lần 'a' không panic; sau Boundary(' ') gõ "vieetj" → "việt"
fn disabled_keeps_nothing()     // enabled=false, gõ "ssh root matkhau" → is_idle() sau mọi phím
fn set_config_mid_word_resets() // "vie" rồi set_config → is_idle(), phím kế "e" → Edit rỗng, consume=false
```

- [ ] **Step 2:** `cargo test -p xone-ime-core --test engine` → FAIL.
- [ ] **Step 3:** Viết engine. `Edit` = phần khác nhau sau tiền tố chung dài nhất của `displayed` và chữ mới.
- [ ] **Step 4:** Chạy lại → PASS.
- [ ] **Step 5:** Commit `feat(core): engine trả lệnh sửa`.

### Task 5: Từ điển, ngắt từ, gõ tắt; bỏ lõi cũ

**Files:** Create `src/lexicon.rs`, `data/english_wins.txt`, `src/macros.rs`; Modify `src/engine.rs`, `src/lib.rs`, `tests/engine.rs`, `docs/adr/0001-loi-am-tiet-v2.md`.

**Interfaces — Produces:**

```rust
pub enum Winner { Vietnamese, English }
impl Engine {
    pub fn set_word_override(&mut self, raw: &str, winner: Winner);
    pub fn macros_mut(&mut self) -> &mut MacroTable;
}
```

**Luật lúc `Boundary`,** theo thứ tự: gõ tắt (tra chữ hiển thị, rồi phím thô) → quyết định chữ cuối → reset.

| Outcome | Chữ cuối |
|:---|:---|
| Valid, Reverted | phím thô nếu từ nằm trong `english_wins` hoặc được người dùng đặt `English`; còn lại giữ chữ hiển thị |
| Plausible | phím thô |
| Literal | phím thô |

`auto_restore_english = false`: giữ nguyên chữ hiển thị. Người dùng đặt `Vietnamese` thì thắng danh sách.

**Bổ sung ADR-0001 §4:** danh sách gồm cả từ tiếng Anh có chữ đôi bị luật gõ lặp làm hỏng (`error`→`eror`), và `params` (ra `pấm`, là âm tiết hợp lệ). `english_wins.txt` (chữ thường, một từ một dòng, đã sắp xếp) bắt đầu bằng:

```text
buffer core error host issue major message office params password queue reset
session suffix test theme there these tree www
```

- [ ] **Step 1: Viết test:**

```rust
"error "→"error " "params "→"params " "password "→"password " "test "→"test " "www."→"www."
"rust "→"rút " "list "→"lít " "this "→"thí " "tesst "→"test " "data "→"data " "nasa "→"nasa "
fn override_wins()   // set_word_override("rust", English): "rust " → "rust "
fn macro_expands()   // "vn"→"Việt Nam": "vn " → "Việt Nam "
fn macro_off()       // enable_macros=false: "vn " → "vn "
fn boundary_contract() // sau "test": Boundary(' ') → delete 2, insert "est", consume=false
```

- [ ] **Step 2:** Chạy → FAIL. **Step 3:** Viết.
- [ ] **Step 4:** Xoá `VietnameseEngine`, `ProcessResult`, `ENGLISH_*`, `ShortcutProfile`, `OsPlatform` khỏi `lib.rs`. Chuyển 8 test cũ sang `type_keys`, giữ nguyên giá trị mong đợi; bỏ `shortcut_profiles_per_os`.
- [ ] **Step 5:** Sửa ADR-0001 §4 theo phần bổ sung. Chạy toàn bộ → PASS.
- [ ] **Step 6:** Commit `feat(core)!: từ điển lúc ngắt từ, bỏ lõi v0.1`.

### Task 6: Corpus, kiểm tính chất, CI

**Files:** Create `tests/corpus.rs`, `tests/properties.rs`, `tests/data/{vi_syllables,en_words,vietnamese_wins}.txt`, `tests/data/SOURCES.md`, `scripts/build_corpus.py`, `deny.toml`; Modify `data/english_wins.txt`, `.github/workflows/ci.yml`.

**Nguồn dữ liệu:**
- `vi_syllables.txt`: âm tiết có trong câu tiếng Việt của Tatoeba (CC BY 2.0), xuất hiện từ 3 lần. Tên riêng nước ngoài loại bằng danh sách ghi rõ trong script.
- `en_words.txt`: SCOWL cỡ 35, chữ thường, chỉ `a–z`; lưu kèm thông báo bản quyền.
- Script tải về thư mục tạm, chạy tay. CI chỉ đọc file đã commit.

Không có danh sách 7.000 âm tiết nào tìm được kèm giấy phép phù hợp, nên phần phủ kín đến từ test sinh toàn bộ tổ hợp của bảng.

- [ ] **Step 1: Viết test:**

```rust
fn every_table_syllable_roundtrips() // mọi âm đầu × vần × thanh Valid (trừ gi+i…, qu+u…/ư…);
                                     // gõ vần oong, ooc bằng ooo; Telex và VNI;
                                     // Modern và Traditional; dấu sát nguyên âm và dấu cuối từ
fn real_syllables_roundtrip()        // mọi dòng vi_syllables.txt, cùng các cách gõ
fn english_words_survive()           // type_keys(w + " ") == w + " ", trừ từ trong vietnamese_wins.txt
fn vietnamese_wins_is_exact()        // mỗi từ trong vietnamese_wins.txt thật sự ra khác phím thô
// proptest, chuỗi Key ngẫu nhiên, cả hai kiểu gõ:
fn screen_matches_displayed()        // màn hình giả tính từ Edit luôn khớp displayed()
fn output_is_nfc()
fn disabled_is_always_idle()
```

`real_syllables_roundtrip` so ở từ đang gõ, trước `Boundary`, vì từ điển có thể cho tiếng Anh thắng.

- [ ] **Step 2:** Chạy `scripts/build_corpus.py`, rồi chạy test → FAIL ở từ tiếng Anh chưa phân loại.
- [ ] **Step 3:** Âm tiết thật bị từ chối: sửa bảng vần nếu là từ Việt, loại khỏi danh sách nếu không. Từ tiếng Anh: ra chữ không phải âm tiết Việt → `english_wins.txt`; ra âm tiết Việt → lập bảng `từ, chữ Việt, số lần chữ Việt xuất hiện trong Tatoeba`. **Dừng lại, gửi bảng cho chủ dự án chọn bên thắng.**
- [ ] **Step 4:** Ghi lựa chọn vào hai file. Chạy lại → PASS.
- [ ] **Step 5:** CI: thêm `clippy`, `cargo-deny` (chỉ cho phép giấy phép thoáng), build `wasm32-unknown-unknown`; `PROPTEST_CASES=256`, riêng lịch hằng đêm `100000`.
- [ ] **Step 6:** Commit `test(core): corpus, kiểm tính chất và CI`.

### Task 7: Chuyển đổi văn bản, số đo, tài liệu

**Files:** Create `src/text.rs`, `examples/latency.rs`; Modify `Cargo.toml` (`unicode-normalization`), `README.md`, `docs/ARCHITECTURE.md`, `docs/DEEP_RESEARCH_AND_SPEC.md`, `NOTICE`.

**Interfaces — Produces:** `pub fn to_upper(&str) -> String`, `to_lower`, `strip_diacritics`, `to_nfc` (cùng chữ ký). Ba hàm đầu cũng trả NFC.

- [ ] **Step 1: Viết test:** `to_upper("đường")=="ĐƯỜNG"`; `to_lower("VIỆT")=="việt"`; `strip_diacritics("Đường phố Huế")=="Duong pho Hue"`; `to_nfc("vie\u{302}\u{323}t")=="việt"`; emoji và xuống dòng giữ nguyên.
- [ ] **Step 2:** Chạy → FAIL. **Step 3:** Viết. **Step 4:** Chạy → PASS.
- [ ] **Step 5:** `examples/latency.rs` in trung vị và p99 theo nano giây mỗi phím trên một câu cố định. Chạy `cargo run --release --example latency`.
- [ ] **Step 6:** Sửa tài liệu theo mục cuối của ADR-0004; README ghi số vừa đo kèm máy và lệnh đo. `NOTICE`: đổi yêu cầu ghi nhận thành lời đề nghị.
- [ ] **Step 7:** Commit `feat(core): chuyển đổi văn bản; cập nhật tài liệu theo ADR`.

## Ngoài phạm vi

`@date`/`@time`, viết hoa thông minh cho gõ tắt, phím tắt, nhớ theo ứng dụng: thuộc `xone-session` và `xone-config`, mốc 2.
