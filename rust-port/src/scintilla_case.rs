// Scintilla's vendored Unicode case data is generated at build time.
// Copyright 2013 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{
    ffi::{CStr, c_char, c_int},
    ptr,
};

use crate::scintilla_unicode::{INVALID, classify, decode, lead_width};

include!(concat!(env!("OUT_DIR"), "/case_conversions.rs"));

fn table(conversion: c_int) -> &'static [(u32, &'static CStr)] {
    match conversion {
        0 => FOLD,
        1 => UPPER,
        2 => LOWER,
        _ => &[],
    }
}

pub(crate) fn find(entries: &[(u32, &'static CStr)], value: u32) -> Option<&'static CStr> {
    let index = entries
        .binary_search_by_key(&value, |&(source, _)| source)
        .ok()?;
    Some(entries[index].1)
}

#[unsafe(no_mangle)]
extern "C" fn notex_scintilla_case_convert(value: c_int, conversion: c_int) -> *const c_char {
    find(table(conversion), value as u32).map_or(ptr::null(), CStr::as_ptr)
}

/// Safe form of `notex_scintilla_case_convert_string` for Rust callers: converts `text`
/// into `dest` (conversion 0 fold, 1 upper, 2 lower) and returns the converted length,
/// or 0 when `dest` cannot hold it.
pub(crate) fn convert_string(dest: &mut [u8], text: &[u8], conversion: c_int) -> usize {
    if dest.is_empty() {
        return 0;
    }
    // SAFETY: both slices are valid for their lengths and the converter writes at most
    // `dest.len()` bytes and reads at most `text.len()` bytes.
    unsafe {
        notex_scintilla_case_convert_string(dest.as_mut_ptr(), dest.len(), text.as_ptr(), text.len(), conversion)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scintilla_case_convert_string(
    dest: *mut u8,
    capacity: usize,
    text: *const u8,
    length: usize,
    conversion: c_int,
) -> usize {
    if dest.is_null() {
        return 0;
    }
    let entries = table(conversion);
    let mut pos = 0;
    let mut written = 0;
    while pos < length {
        let lead = unsafe { *text.add(pos) };
        if lead.is_ascii() {
            let byte = match conversion {
                0 | 2 => lead.to_ascii_lowercase(),
                1 => lead.to_ascii_uppercase(),
                _ => lead,
            };
            unsafe { *dest.add(written) = byte };
            written += 1;
            if written >= capacity {
                return 0;
            }
            pos += 1;
            continue;
        }

        let mut buffer = [0; 4];
        let candidate = lead_width(lead).min(length - pos);
        unsafe { ptr::copy_nonoverlapping(text.add(pos), buffer.as_mut_ptr(), candidate) };
        let unit = &buffer[..candidate];
        let (width, converted) = if classify(unit) & INVALID != 0 {
            (1, None)
        } else {
            (candidate, find(entries, decode(unit)))
        };
        let count = converted.map_or(width, |value| value.to_bytes().len());
        for index in 0..count {
            let byte = converted.map_or_else(
                || unsafe { *text.add(pos + index) },
                |value| value.to_bytes()[index],
            );
            unsafe { *dest.add(written) = byte };
            written += 1;
            // Scintilla reports overflow even when the last byte just fills the buffer.
            if written >= capacity {
                return 0;
            }
        }
        pos += width;
    }
    written
}
