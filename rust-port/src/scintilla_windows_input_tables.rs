//! Windows character-set/message/IME attribute mapping and locale query guard.
use std::ffi::c_void;
#[unsafe(no_mangle)]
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
#[unsafe(no_mangle)]
extern "C" fn notex_windows_edit_message(message: u32) -> i32 {
    match message {
        1074 => 2173,
        198 => 2174,
        205 => 2175,
        1103 => 2150,
        1081 => 2151,
        206 => 2152,
        186 => 2154,
        1086 => 2161,
        1099 => 2162,
        1087 => 2163,
        187 => 2167,
        182 => 2168,
        194 => 2170,
        183 => 2169,
        207 => 2171,
        771 => 2180,
        769 => 2178,
        768 => 2177,
        12 => 2181,
        770 => 2179,
        772 => 2176,
        _ => message as i32,
    }
}
#[unsafe(no_mangle)]
pub(crate) extern "C" fn notex_windows_visual_character(character: u16) -> bool {
    character >= 32 && character != 127
}
#[unsafe(no_mangle)]
pub(crate) extern "C" fn notex_windows_korean_ime(page: i32) -> bool {
    page == 949 || page == 1361
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_ime_indicators(
    input: *const u8,
    length: usize,
    output: *mut i32,
    input_indicator: i32,
    target: i32,
    converted: i32,
    unknown: i32,
) {
    for i in 0..length {
        let style = match unsafe { *input.add(i) } {
            0 => input_indicator,
            1 | 3 => target,
            2 => converted,
            _ => unknown,
        };
        unsafe { *output.add(i) = style };
    }
}
type Native = unsafe extern "C" fn(*mut c_void, i32, *mut i32) -> bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_input_code_page(owner: *mut c_void, native: Native) -> i32 {
    let mut page = 0;
    if !unsafe { native(owner, 0, &mut page) } {
        return 0;
    }
    if unsafe { native(owner, 1, &mut page) } {
        page
    } else {
        0
    }
}
