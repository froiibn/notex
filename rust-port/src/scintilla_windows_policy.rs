//! Windows editor keyboard, drag/drop and horizontal-range policies.
use std::ffi::c_void;
#[unsafe(no_mangle)]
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
#[unsafe(no_mangle)]
pub(crate) extern "C" fn notex_windows_numeric_keypad(key: usize, parameter: isize) -> bool {
    parameter & 0x1000000 == 0
        && matches!(
            key,
            0x2d | 0x23 | 0x28 | 0x22 | 0x25 | 0x0c | 0x27 | 0x24 | 0x26 | 0x21
        )
}
#[unsafe(no_mangle)]
pub(crate) extern "C" fn notex_windows_drop_effect(internal: bool, keys: u32) -> u32 {
    if keys & 8 != 0 {
        1
    } else if internal || keys & 32 != 0 {
        2
    } else {
        1
    }
}
#[repr(C)]
struct Range {
    page: i32,
    document: i32,
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_horizontal_range(
    width: f64,
    scroll: i32,
    visible: bool,
    wrapping: bool,
) -> Range {
    let mut page = width as i32;
    let document = scroll.max(page.wrapping_sub(1)).max(0);
    if !visible || wrapping {
        page = document.wrapping_add(1);
    }
    Range { page, document }
}
#[unsafe(no_mangle)]
extern "C" fn notex_windows_horizontal_clamp(position: i32, page: i32, document: i32) -> i32 {
    position
        .max(0)
        .min(document.wrapping_sub(page).wrapping_add(1))
}
type Metric = unsafe extern "C" fn(*const c_void, bool) -> i32;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_drag_threshold(
    owner: *const c_void,
    metric: Metric,
    start_x: f64,
    start_y: f64,
    now_x: f64,
    now_y: f64,
) -> bool {
    let x = (start_x - now_x).abs().trunc();
    let y = (start_y - now_y).abs().trunc();
    x > unsafe { metric(owner, true) } as f64 || y > unsafe { metric(owner, false) } as f64
}
