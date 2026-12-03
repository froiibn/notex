// Byte-oriented Scintilla character classes and ASCII folding.
// Copyright 1998-2013 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_char, c_int};

const BYTE_VALUES: usize = 256;
const SPACE: u8 = 0;
const NEWLINE: u8 = 1;
const WORD: u8 = 2;
const PUNCTUATION: u8 = 3;

pub(crate) const fn default_byte_class(ch: u8, include_word: bool) -> u8 {
    match ch {
        b'\r' | b'\n' => NEWLINE,
        0..=b' ' | 0x7f => SPACE,
        b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'_' | 0x80..=0xff if include_word => WORD,
        _ => PUNCTUATION,
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_default_byte_classes(
    classes: *mut [u8; BYTE_VALUES],
    include_word: bool,
) {
    for (value, class) in unsafe { &mut *classes }.iter_mut().enumerate() {
        *class = default_byte_class(value as u8, include_word);
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_set_byte_classes(
    classes: *mut [u8; BYTE_VALUES],
    chars: *const u8,
    class: u8,
) {
    if !chars.is_null() {
        let mut cursor = chars;
        while unsafe { *cursor } != 0 {
            let index = usize::from(unsafe { *cursor });
            unsafe { (*classes)[index] = class };
            cursor = unsafe { cursor.add(1) };
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_get_byte_classes(
    classes: *const [u8; BYTE_VALUES],
    class: u8,
    dest: *mut u8,
) -> c_int {
    let mut count = 0;
    for (value, &candidate) in unsafe { &*classes }.iter().enumerate().rev() {
        if candidate == class {
            if !dest.is_null() {
                unsafe { dest.add(count).write(value as u8) };
            }
            count += 1;
        }
    }
    count as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_default_byte_folds(mapping: *mut [u8; BYTE_VALUES]) {
    for (value, translated) in unsafe { &mut *mapping }.iter_mut().enumerate() {
        *translated = (value as u8).to_ascii_lowercase();
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_set_byte_fold(
    mapping: *mut [u8; BYTE_VALUES],
    value: u8,
    translated: u8,
) {
    unsafe { (*mapping)[usize::from(value)] = translated };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_fold_bytes(
    mapping: *const [u8; BYTE_VALUES],
    dest: *mut u8,
    capacity: usize,
    source: *const u8,
    length: usize,
) -> usize {
    if length > capacity {
        return 0;
    }
    for index in 0..length {
        // Read each byte immediately before writing it, as the native table
        // fold also accepts input and output at the same address.
        let original = unsafe { source.add(index).read() };
        let translated = unsafe { (*mapping)[usize::from(original)] };
        unsafe { dest.add(index).write(translated) };
    }
    length
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_compare_ascii(
    left: *const c_char,
    right: *const c_char,
    length: usize,
) -> c_int {
    for index in 0..length {
        let a = unsafe { left.add(index).read() };
        let b = unsafe { right.add(index).read() };
        if a == 0 || b == 0 {
            return c_int::from(a) - c_int::from(b);
        }
        let upper_a = (a as u8).to_ascii_uppercase() as c_char;
        let upper_b = (b as u8).to_ascii_uppercase() as c_char;
        if upper_a != upper_b {
            return c_int::from(upper_a) - c_int::from(upper_b);
        }
    }
    0
}
