//! Editor caller-buffer/result and scalar code-page/margin/cursor policies.
use std::ffi::{CStr, c_void};
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_string_result(output: isize, value: *const u8) -> isize {
    let length = if value.is_null() {
        0
    } else {
        unsafe { CStr::from_ptr(value.cast()) }.to_bytes().len()
    };
    if output != 0 {
        if value.is_null() {
            unsafe { (output as *mut u8).write(0) };
        } else {
            unsafe { std::ptr::copy_nonoverlapping(value, output as *mut u8, length + 1) };
        }
    }
    length as isize
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_bytes_result(
    output: isize,
    value: *const u8,
    length: usize,
) -> isize {
    if output != 0 && length > 0 {
        if value.is_null() {
            unsafe { (output as *mut u8).write(0) };
        } else {
            unsafe { std::ptr::copy_nonoverlapping(value, output as *mut u8, length) };
        }
    }
    if value.is_null() { 0 } else { length as isize }
}
type ReadPage = unsafe extern "C" fn(*const c_void, i32) -> i32;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_optional_page(
    owner: *const c_void,
    read: ReadPage,
    unicode: bool,
) -> i32 {
    if unsafe { read(owner, 0) } == 0 {
        return 0;
    }
    let page = unsafe { read(owner, 1) };
    if unicode {
        i32::from(page == 65001)
    } else {
        page
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_editor_valid_margin(index: usize, count: usize) -> bool {
    index < count
}
#[unsafe(no_mangle)]
extern "C" fn notex_editor_display_cursor(mode: i32, cursor: i32) -> i32 {
    if mode == -1 { cursor } else { mode }
}
