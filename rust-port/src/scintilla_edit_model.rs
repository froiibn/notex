//! EditModel decisions over the original C++ object and public history storage.
use std::ffi::{c_char, c_void};

#[unsafe(no_mangle)]
extern "C" fn notex_edit_model_plan(operation: u32, first: isize, second: isize) -> isize {
    match operation {
        0 => isize::from(first >= 0 && first.checked_add(1) == Some(second)),
        1 => isize::from(first == 0),
        2 => isize::from(first != 0),
        3 => isize::from(first == 65001),
        4 => isize::from(first == 2),
        5 => isize::from(first != 0),
        6 => isize::from(first == 0),
        7 => first.wrapping_add(1),
        8 => isize::from(first & second != 0),
        9 => isize::from(first == 0 && second != 0),
        10 => isize::from(first != 0),
        11 => isize::from(first == 0),
        _ => 0,
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_model_has_text(text: *const c_char) -> bool {
    !text.is_null() && unsafe { *text != 0 }
}
#[unsafe(no_mangle)]
extern "C" fn notex_edit_model_choose_text(
    text: *const c_char,
    default: *const c_char,
) -> *const c_char {
    if text.is_null() { default } else { text }
}
type Truncate = unsafe extern "C" fn(*mut c_void, u32, i32);
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_model_truncate(
    context: *mut c_void,
    index: i32,
    truncate: Truncate,
) {
    // Keep the original order and exact-key semantics of the public native maps.
    for history in [0, 1] {
        unsafe { truncate(context, history, index) };
    }
}
