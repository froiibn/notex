//! Windows editor keyboard, drag/drop and horizontal-range policies.
pub(crate) extern "C" fn notex_windows_translate_key(key: usize) -> i32 {
    match key {
        0x28 => 300,
        0x26 => 301,
        0x25 => 302,
        0x27 => 303,
        0x24 => 304,
        0x23 => 305,
        0x21 => 306,
        0x22 => 307,
        0x2e => 308,
        0x2d => 309,
        0x1b => 7,
        0x08 => 8,
        0x09 => 9,
        0x0d => 13,
        0x6b => 310,
        0x6d => 311,
        0x6f => 312,
        0x5b => 313,
        0x5c => 314,
        0x5d => 315,
        0xbf => 47,
        0xc0 => 96,
        0xdb => 91,
        0xdc => 92,
        0xdd => 93,
        _ => key as i32,
    }
}
pub(crate) extern "C" fn notex_windows_numeric_keypad(key: usize, parameter: isize) -> bool {
    parameter & 0x1000000 == 0
        && matches!(
            key,
            0x2d | 0x23 | 0x28 | 0x22 | 0x25 | 0x0c | 0x27 | 0x24 | 0x26 | 0x21
        )
}
pub(crate) extern "C" fn notex_windows_drop_effect(internal: bool, keys: u32) -> u32 {
    if keys & 8 != 0 {
        1
    } else if internal || keys & 32 != 0 {
        2
    } else {
        1
    }
}
