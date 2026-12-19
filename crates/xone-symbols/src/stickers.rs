//! Danh mục 28 sticker XONE (Bé Phím & Mèo Mướp Xô).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickerEntry {
    pub id: &'static str,
    pub group_id: &'static str,
    pub name_vi: &'static str,
    pub pack_name_vi: &'static str,
    pub search_vi: &'static str,
    pub search_ascii: &'static str,
}

macro_rules! sticker {
    ($id:literal, $name_vi:literal, $pack:literal, $vi:literal, $ascii:literal) => {
        StickerEntry {
            id: $id,
            group_id: "xone",
            name_vi: $name_vi,
            pack_name_vi: $pack,
            search_vi: $vi,
            search_ascii: $ascii,
        }
    };
}

pub static STICKERS: &[StickerEntry] = &[
    // 14 sticker Bé Phím
    sticker!(
        "be-phim-cam-on",
        "Bé Phím · Cảm ơn",
        "Bé Phím",
        "bé phím cảm ơn biết ơn đa tạ",
        "be phim cam on thank thanks tks xone"
    ),
    sticker!(
        "be-phim-chao",
        "Bé Phím · Chào",
        "Bé Phím",
        "bé phím chào xin chào làm quen",
        "be phim chao xin chao hi hello xone"
    ),
    sticker!(
        "be-phim-chuc-mung-nam-moi",
        "Bé Phím · Chúc mừng năm mới",
        "Bé Phím",
        "bé phím chúc mừng năm mới tết lì xì xuân",
        "be phim chuc mung nam moi tet li xi xuan happy new year xone"
    ),
    sticker!(
        "be-phim-cuoi-lan",
        "Bé Phím · Cười lăn",
        "Bé Phím",
        "bé phím cười lăn cười bò vui vẻ hài hước",
        "be phim cuoi lan cuoi bo haha lol vui xone"
    ),
    sticker!(
        "be-phim-deadline",
        "Bé Phím · Deadline",
        "Bé Phím",
        "bé phím deadline hạn chót chạy việc gấp",
        "be phim deadline han chot chay viec gap rush work xone"
    ),
    sticker!(
        "be-phim-gian-doi",
        "Bé Phím · Giận dỗi",
        "Bé Phím",
        "bé phím giận dỗi hờn bực mình",
        "be phim gian doi hon doi buc angry pout xone"
    ),
    sticker!(
        "be-phim-het-tien",
        "Bé Phím · Hết tiền",
        "Bé Phím",
        "bé phím hết tiền viêm màng túi nghèo rỗng ví",
        "be phim het tien ngheo rong vi broke empty wallet xone"
    ),
    sticker!(
        "be-phim-hop",
        "Bé Phím · Họp",
        "Bé Phím",
        "bé phím họp họp hành trao đổi công việc",
        "be phim hop hanh meeting call work xone"
    ),
    sticker!(
        "be-phim-khoc-rong",
        "Bé Phím · Khóc ròng",
        "Bé Phím",
        "bé phím khóc ròng buồn tủi nước mắt",
        "be phim khoc rong buon nhat nuoc mat cry sob xone"
    ),
    sticker!(
        "be-phim-luong-ve",
        "Bé Phím · Lương về",
        "Bé Phím",
        "bé phím lương về nhận lương giàu sang tiền ting ting",
        "be phim luong ve nhan luong tien payday money rich ting ting xone"
    ),
    sticker!(
        "be-phim-ok",
        "Bé Phím · Ok nhé",
        "Bé Phím",
        "bé phím ok nhé đồng ý chốt duyệt chuẩn",
        "be phim ok nhe dong y chot duyet okay yes approve xone"
    ),
    sticker!(
        "be-phim-soc",
        "Bé Phím · Sốc",
        "Bé Phím",
        "bé phím sốc ngạc nhiên bất ngờ trời ơi",
        "be phim soc ngac nhien bat ngo omg wow shock xone"
    ),
    sticker!(
        "be-phim-tac-duong",
        "Bé Phím · Tắc đường",
        "Bé Phím",
        "bé phím tắc đường kẹt xe đến muộn đi làm",
        "be phim tac duong ket xe den muon traffic late xone"
    ),
    sticker!(
        "be-phim-tha-tim",
        "Bé Phím · Thả tim",
        "Bé Phím",
        "bé phím thả tim yêu thương quý mến trái tim",
        "be phim tha tim yeu thuong trai tim love heart xone"
    ),
    // 14 sticker Mèo Mướp Xô
    sticker!(
        "meo-xo-ca-phe",
        "Mèo Mướp Xô · Cà phê",
        "Mèo Mướp Xô",
        "mèo mướp xô cà phê tỉnh táo sáng sớm",
        "meo muop xo ca phe cafe coffee tinh tao xone"
    ),
    sticker!(
        "meo-xo-co-len",
        "Mèo Mướp Xô · Cố lên",
        "Mèo Mướp Xô",
        "mèo mướp xô cố lên cố gắng quyết tâm động viên",
        "meo muop xo co len co gang quyet tam fighting cheer xone"
    ),
    sticker!(
        "meo-xo-com-tam",
        "Mèo Mướp Xô · Cơm tấm",
        "Mèo Mướp Xô",
        "mèo mướp xô cơm tấm ăn trưa sườn bì chả",
        "meo muop xo com tam an trua lunch food xone"
    ),
    sticker!(
        "meo-xo-cuoi-lan",
        "Mèo Mướp Xô · Cười lăn",
        "Mèo Mướp Xô",
        "mèo mướp xô cười lăn cười sặc vui nhộn",
        "meo muop xo cuoi lan haha lol cat laugh xone"
    ),
    sticker!(
        "meo-xo-doi",
        "Mèo Mướp Xô · Đói",
        "Mèo Mướp Xô",
        "mèo mướp xô đói đói bụng thèm ăn",
        "meo muop xo doi bung them an hungry eat xone"
    ),
    sticker!(
        "meo-xo-gian-doi",
        "Mèo Mướp Xô · Giận dỗi",
        "Mèo Mướp Xô",
        "mèo mướp xô giận dỗi hờn dỗi quay mặt",
        "meo muop xo gian doi hon angry pout xone"
    ),
    sticker!(
        "meo-xo-hong-chuyen",
        "Mèo Mướp Xô · Hóng chuyện",
        "Mèo Mướp Xô",
        "mèo mướp xô hóng chuyện hóng trà đá nhiều chuyện",
        "meo muop xo hong chuyen tra da drama gossip xone"
    ),
    sticker!(
        "meo-xo-khoc-rong",
        "Mèo Mướp Xô · Khóc ròng",
        "Mèo Mướp Xô",
        "mèo mướp xô khóc ròng khóc lóc tủi thân",
        "meo muop xo khoc rong buon tui than cry sad xone"
    ),
    sticker!(
        "meo-xo-mua",
        "Mèo Mướp Xô · Mưa",
        "Mèo Mướp Xô",
        "mèo mướp xô mưa trời mưa ướt át",
        "meo muop xo mua troi mua rain weather xone"
    ),
    sticker!(
        "meo-xo-ngu",
        "Mèo Mướp Xô · Ngủ",
        "Mèo Mướp Xô",
        "mèo mướp xô ngủ buồn ngủ đi ngủ khò khò",
        "meo muop xo ngu buon ngu di ngu sleep nap zzz xone"
    ),
    sticker!(
        "meo-xo-pho",
        "Mèo Mướp Xô · Phở",
        "Mèo Mướp Xô",
        "mèo mướp xô phở bát phở ăn sáng món ngon",
        "meo muop xo pho bat pho an sang noodle soup food xone"
    ),
    sticker!(
        "meo-xo-tha-tim",
        "Mèo Mướp Xô · Thả tim",
        "Mèo Mướp Xô",
        "mèo mướp xô thả tim yêu quá trái tim",
        "meo muop xo tha tim yeu trai tim love heart xone"
    ),
    sticker!(
        "meo-xo-tra-sua",
        "Mèo Mướp Xô · Trà sữa",
        "Mèo Mướp Xô",
        "mèo mướp xô trà sữa trân châu đồ uống",
        "meo muop xo tra sua tran chau boba milk tea drink xone"
    ),
    sticker!(
        "meo-xo-xin-loi",
        "Mèo Mướp Xô · Xin lỗi",
        "Mèo Mướp Xô",
        "mèo mướp xô xin lỗi lỗi lầm thông cảm",
        "meo muop xo xin loi sorry forgive apologize xone"
    ),
];

pub fn all_stickers() -> &'static [StickerEntry] {
    STICKERS
}

pub fn find_sticker_by_id(sticker_id: &str) -> Option<&'static StickerEntry> {
    STICKERS.iter().find(|item| item.id == sticker_id)
}

/// Kiểm tra chặt mã sticker theo danh mục tĩnh: từ chối chuỗi rỗng, dấu tách đường dẫn (`/`, `\`), `..` và mã lạ.
pub fn validate_sticker_id(sticker_id: &str) -> Option<&'static StickerEntry> {
    if sticker_id.is_empty()
        || sticker_id.contains('/')
        || sticker_id.contains('\\')
        || sticker_id.contains("..")
        || sticker_id.contains('\0')
    {
        return None;
    }
    find_sticker_by_id(sticker_id)
}

pub fn search_stickers(query: &str, limit: usize) -> Vec<&'static StickerEntry> {
    let trimmed = query.trim();
    let trimmed = trimmed.strip_prefix(':').unwrap_or(trimmed).trim();

    if trimmed.is_empty() {
        return STICKERS.iter().take(limit).collect();
    }

    let q_lower = trimmed.to_lowercase();
    let q_ascii = q_lower.is_ascii();

    let mut ranked: Vec<(u8, usize, &'static StickerEntry)> = Vec::new();
    for (idx, item) in STICKERS.iter().enumerate() {
        let rank = if item.id == q_lower {
            Some(0)
        } else if q_ascii {
            if item.id.starts_with(&q_lower) || item.search_ascii.starts_with(&q_lower) {
                Some(1)
            } else if item.search_ascii.contains(&q_lower) || item.id.contains(&q_lower) {
                Some(2)
            } else {
                None
            }
        } else if item.name_vi.to_lowercase().contains(&q_lower) {
            Some(1)
        } else if item.search_vi.contains(&q_lower) {
            Some(2)
        } else {
            None
        };

        if let Some(r) = rank {
            ranked.push((r, idx, item));
        }
    }

    ranked.sort_by_key(|(rank, idx, _)| (*rank, *idx));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, _, item)| item)
        .collect()
}
