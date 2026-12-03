// Byte-level trimming for Scintilla's minimal replacement operation.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::slice;

#[repr(C)]
struct Trim {
    prefix: usize,
    suffix: usize,
}

unsafe fn view<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, length) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_trim_replacement(
    left: *const u8,
    left_len: usize,
    right: *const u8,
    right_len: usize,
    replacement: *const u8,
    replacement_len: usize,
    mut start: isize,
    mut end: isize,
) -> Trim {
    let (left, right, replacement) = unsafe {
        (
            view(left, left_len),
            view(right, right_len),
            view(replacement, replacement_len),
        )
    };
    let at = |position: isize| {
        let Ok(position) = usize::try_from(position) else {
            return 0;
        };
        if position < left.len() {
            left[position]
        } else {
            right.get(position - left.len()).copied().unwrap_or(0)
        }
    };
    let mut prefix = 0;
    let mut remaining = replacement.len();
    while prefix < remaining && start != end && replacement[prefix] == at(start) {
        prefix += 1;
        start = start.wrapping_add(1);
    }
    while prefix < remaining
        && start != end
        && replacement[remaining - 1] == at(end.wrapping_sub(1))
    {
        remaining -= 1;
        end = end.wrapping_sub(1);
    }
    Trim {
        prefix,
        suffix: replacement.len() - remaining,
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_case_trim(
    original: *const u8,
    original_len: usize,
    mapped: *const u8,
    mapped_len: usize,
) -> Trim {
    unsafe {
        notex_document_trim_replacement(
            original,
            original_len,
            std::ptr::null(),
            0,
            mapped,
            mapped_len,
            0,
            original_len as isize,
        )
    }
}
