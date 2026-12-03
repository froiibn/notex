// Scintilla clipboard and document conversion between CRLF, CR, and LF.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{ffi::c_int, ptr, slice};

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_transform_eol(
    input: *const u8,
    input_len: usize,
    mode: c_int,
    output: *mut u8,
) -> usize {
    if input_len == 0 {
        return 0;
    }
    let mut remaining = unsafe { slice::from_raw_parts(input, input_len) };
    let newline: &[u8] = match mode {
        0 => b"\r\n",
        1 => b"\r",
        _ => b"\n",
    };
    let mut written = 0;
    let mut append = |bytes: &[u8]| {
        if !output.is_null() {
            // The native caller supplies the exact length returned by the sizing pass.
            unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), output.add(written), bytes.len()) };
        }
        written += bytes.len();
    };
    while let Some(end) = remaining
        .iter()
        .position(|&byte| matches!(byte, 0 | b'\r' | b'\n'))
    {
        append(&remaining[..end]);
        let rest = &remaining[end..];
        if rest[0] == 0 {
            return written;
        }
        append(newline);
        remaining = &rest[if rest.starts_with(b"\r\n") { 2 } else { 1 }..];
    }
    append(remaining);
    written
}

#[repr(u8)]
enum EditKind {
    None,
    DeleteFirst,
    DeleteSecond,
    InsertCr,
    AppendLf,
    ReplaceCr,
    ReplaceLf,
}

#[repr(C)]
struct Edit {
    position: isize,
    kind: EditKind,
}

const NO_EDIT: Edit = Edit {
    position: 0,
    kind: EditKind::None,
};

unsafe fn part<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, length) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_next_eol_edit(
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
    position: usize,
    mode: c_int,
) -> Edit {
    if !(0..=2).contains(&mode) || position >= left_length + right_length {
        return NO_EDIT;
    }
    let left = unsafe { part(left, left_length) };
    let right = unsafe { part(right, right_length) };
    let left = &left[position.min(left_length)..];
    let right = &right[position.saturating_sub(left_length)..];
    let mut bytes = left.iter().chain(right).copied().enumerate().peekable();
    while let Some((offset, byte)) = bytes.next() {
        let kind = match byte {
            b'\r' if bytes.peek().is_some_and(|&(_, next)| next == b'\n') => match mode {
                1 => EditKind::DeleteSecond,
                2 => EditKind::DeleteFirst,
                _ => {
                    bytes.next();
                    continue;
                }
            },
            b'\r' if mode == 0 => EditKind::AppendLf,
            b'\r' if mode == 2 => EditKind::ReplaceLf,
            b'\n' if mode == 0 => EditKind::InsertCr,
            b'\n' if mode == 1 => EditKind::ReplaceCr,
            _ => continue,
        };
        return Edit {
            position: (position + offset) as isize,
            kind,
        };
    }
    NO_EDIT
}
