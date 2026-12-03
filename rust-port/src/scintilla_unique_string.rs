//! String interning policy over native unique_ptr/vector ownership.
//! Original: scintilla/src/UniqueString.cxx, copyright 2017 Neil Hodgson.
use std::ffi::{CStr, c_char, c_void};

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_unique_string_size(text: *const c_char) -> usize {
    if text.is_null() {
        0
    } else {
        unsafe { CStr::from_ptr(text) }.to_bytes_with_nul().len()
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_unique_string_copy(text: *const c_char, output: *mut u8, length: usize) {
    if length != 0 {
        unsafe { std::ptr::copy_nonoverlapping(text.cast::<u8>(), output, length) };
    }
}

type ReadString = unsafe extern "C" fn(*const c_void, usize) -> *const c_char;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_unique_string_find(
    context: *const c_void,
    count: usize,
    text: *const c_char,
    read: ReadString,
) -> usize {
    if text.is_null() {
        return usize::MAX - 1;
    }
    let wanted = unsafe { CStr::from_ptr(text) }.to_bytes();
    for index in 0..count {
        let value = unsafe { read(context, index) };
        if !value.is_null() && unsafe { CStr::from_ptr(value) }.to_bytes() == wanted {
            return index;
        }
    }
    usize::MAX
}
