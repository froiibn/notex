// Count line removals within a Scintilla deletion across the native text gap.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

use std::slice;

unsafe fn view<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, length) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_count_deleted_lines(
    left: *const u8,
    left_len: usize,
    right: *const u8,
    right_len: usize,
    start: usize,
    length: usize,
    mut ignore_first_lf: bool,
    unicode: bool,
) -> usize {
    let (left, right) = unsafe { (view(left, left_len), view(right, right_len)) };
    let left = &left[start.min(left_len)..];
    let right = &right[start.saturating_sub(left_len).min(right_len)..];
    let length = length.min(left.len() + right.len());
    let mut bytes = left.iter().chain(right).copied();
    let mut current = bytes.next().unwrap_or(0);
    let mut next = bytes.next().unwrap_or(0);
    let mut removed = 0;
    for _ in 0..length {
        let after = bytes.next().unwrap_or(0);
        match current {
            b'\r' if next != b'\n' => removed += 1,
            b'\n' if ignore_first_lf => ignore_first_lf = false,
            b'\n' => removed += 1,
            _ if unicode
                && matches!(
                    (current, next, after),
                    (0xe2, 0x80, 0xa8 | 0xa9) | (0xc2, 0x85, _)
                ) =>
            {
                removed += 1;
            }
            _ => (),
        }
        current = next;
        next = after;
    }
    removed
}
