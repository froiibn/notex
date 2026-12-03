// Scintilla's forward exact literal search across the document text gap.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{
    ffi::{c_int, c_void},
    slice,
};

type WordCheck = unsafe extern "C" fn(*mut c_void, isize) -> c_int;

unsafe extern "C" {
    fn memchr(data: *const u8, value: c_int, length: usize) -> *const u8;
}

unsafe fn view<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, length) }
    }
}

fn find_byte(bytes: &[u8], needle: u8) -> Option<usize> {
    if bytes.is_empty() {
        return None;
    }
    let result = unsafe { memchr(bytes.as_ptr(), c_int::from(needle), bytes.len()) };
    if result.is_null() {
        None
    } else {
        // memchr returns a pointer into the supplied slice.
        Some(unsafe { result.offset_from(bytes.as_ptr()) } as usize)
    }
}

fn find_first(left: &[u8], right: &[u8], start: usize, limit: usize, needle: u8) -> Option<usize> {
    let end_left = limit.min(left.len());
    if start < end_left
        && let Some(found) = find_byte(&left[start..end_left], needle)
    {
        return Some(start + found);
    }
    let start_right = start.saturating_sub(left.len());
    let end_right = limit.saturating_sub(left.len());
    find_byte(right.get(start_right..end_right)?, needle)
        .map(|found| left.len() + start_right + found)
}

fn matches_suffix(left: &[u8], right: &[u8], start: usize, suffix: &[u8]) -> bool {
    if suffix.is_empty() {
        return true;
    }
    let left_tail = left.get(start..).unwrap_or_default();
    let left_len = left_tail.len().min(suffix.len());
    if left_tail[..left_len] != suffix[..left_len] {
        return false;
    }
    let right_start = (start + left_len).saturating_sub(left.len());
    let suffix = &suffix[left_len..];
    let right = right.get(right_start..).unwrap_or_default();
    let right_len = right.len().min(suffix.len());
    right[..right_len] == suffix[..right_len] && suffix[right_len..].iter().all(|&byte| byte == 0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_find_exact_forward(
    left: *const u8,
    left_len: usize,
    right: *const u8,
    right_len: usize,
    mut start: usize,
    limit: usize,
    pattern: *const u8,
    pattern_len: usize,
    context: *mut c_void,
    accepts: Option<WordCheck>,
) -> isize {
    let (left, right, pattern) = unsafe {
        (
            view(left, left_len),
            view(right, right_len),
            view(pattern, pattern_len),
        )
    };
    let Some((&needle, suffix)) = pattern.split_first() else {
        return start as isize;
    };
    let Some(last_start) = limit.checked_sub(pattern.len()) else {
        return -1;
    };
    while start <= last_start {
        let Some(candidate) = find_first(left, right, start, limit, needle) else {
            break;
        };
        if matches_suffix(left, right, candidate + 1, suffix) {
            let position = candidate as isize;
            match accepts.map_or(1, |accept| unsafe { accept(context, position) }) {
                1 => return position,
                -1 => return -1,
                _ => (),
            }
        }
        start = candidate + 1;
    }
    -1
}
