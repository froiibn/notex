// Measure the widest LF-delimited Scintilla annotation row through native fonts.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{
    ffi::{c_int, c_void},
    slice,
};

type Measure = unsafe extern "C" fn(*mut c_void, usize, usize, *mut c_int) -> bool;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_annotation_widest_row(
    text: *const u8,
    length: usize,
    context: *mut c_void,
    measure: Measure,
) -> c_int {
    if length == 0 {
        return 0;
    }
    let text = unsafe { slice::from_raw_parts(text, length) };
    let mut widest = 0;
    let mut start = 0;
    for row in text.split_inclusive(|&byte| byte == b'\n') {
        let length = row.len() - usize::from(row.last() == Some(&b'\n'));
        let mut width = 0;
        if !unsafe { measure(context, start, length, &mut width) } {
            break;
        }
        widest = widest.max(width);
        start += row.len();
    }
    widest
}
