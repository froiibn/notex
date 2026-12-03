//! Shared Lexilla metadata and incremental-fold policy, behind its C++ ABI.
use std::ffi::{CStr, CString, c_char};

#[repr(C)]
pub struct LexicalClass {
    value: i32,
    name: *const c_char,
    tags: *const c_char,
    description: *const c_char,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexer_style_text(
    classes: *const LexicalClass,
    count: usize,
    style: i32,
    field: u32,
) -> *const c_char {
    // Style APIs address the metadata array by index, not LexicalClass::value.
    let Ok(index) = usize::try_from(style) else {
        return c"".as_ptr();
    };
    if classes.is_null() || index >= count {
        return c"".as_ptr();
    }
    let class = unsafe { &*classes.add(index) };
    match field {
        0 => class.name,
        1 => class.tags,
        2 => class.description,
        _ => c"".as_ptr(),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexer_word_count(words: *const *const c_char) -> i32 {
    if words.is_null() {
        return -1;
    }
    let mut length = 0usize;
    while !(unsafe { *words.add(length) }).is_null() {
        length += 1;
    }
    length as i32
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexer_word_description(
    words: *const *const c_char,
    index: i32,
) -> *const c_char {
    let count = unsafe { notex_lexer_word_count(words) };
    if index < 0 || index >= count {
        c"".as_ptr()
    } else {
        unsafe { *words.add(index as usize) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexer_join_words(words: *const *const c_char) -> *mut c_char {
    let mut joined = Vec::new();
    for index in 0..unsafe { notex_lexer_word_count(words) }.max(0) {
        // LexerSimple inserts a separator only after nonempty accumulated text.
        if !joined.is_empty() {
            joined.push(b'\n');
        }
        joined.extend_from_slice(unsafe { CStr::from_ptr(*words.add(index as usize)) }.to_bytes());
    }
    CString::new(joined)
        .expect("C string descriptions cannot contain NUL")
        .into_raw()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexer_drop_words(words: *mut c_char) {
    if !words.is_null() {
        drop(unsafe { CString::from_raw(words) });
    }
}

#[repr(C)]
pub struct FoldRange {
    start: usize,
    length: isize,
    style: i32,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_lexer_fold_range(
    start: usize,
    length: isize,
    style: i32,
    line: isize,
    previous_start: usize,
    previous_style: i32,
    output: *mut FoldRange,
) {
    if let Some(output) = unsafe { output.as_mut() } {
        *output = if line > 0 {
            FoldRange {
                start: previous_start,
                length: (length as usize).wrapping_add(start.wrapping_sub(previous_start)) as isize,
                style: if previous_start == 0 {
                    0
                } else {
                    previous_style
                },
            }
        } else {
            FoldRange {
                start,
                length,
                style,
            }
        };
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_lexer_word_index(index: i32, count: i32) -> bool {
    index >= 0 && index < count
}
