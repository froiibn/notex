//! Windows character-set/message/IME attribute mapping and locale query guard.
pub(crate) extern "C" fn notex_windows_code_page(character_set: i32, document: u32) -> u32 {
    if document == 65001 {
        return document;
    }
    match character_set {
        0 => 1252,
        1 => document,
        186 => 1257,
        136 => 950,
        238 => 1250,
        134 => 936,
        161 => 1253,
        129 => 949,
        77 => 10000,
        255 => 437,
        204 => 1251,
        128 => 932,
        162 => 1254,
        130 => 1361,
        177 => 1255,
        178 => 1256,
        163 => 1258,
        222 => 874,
        1000 => 28605,
        _ => document,
    }
}
pub(crate) extern "C" fn notex_windows_visual_character(character: u16) -> bool {
    character >= 32 && character != 127
}
pub(crate) extern "C" fn notex_windows_korean_ime(page: i32) -> bool {
    page == 949 || page == 1361
}
