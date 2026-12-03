// Wrapped-subline insertion offsets for Scintilla's split-lines command.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

type WrapStart = unsafe extern "C" fn(*mut c_void, c_int, *mut isize) -> bool;
type Insert = unsafe extern "C" fn(*mut c_void, isize) -> isize;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_split_line(
    context: *mut c_void,
    line_start: isize,
    wrap_start: WrapStart,
    insert: Insert,
) {
    let mut inserted = 0;
    let mut subline = 1;
    let mut offset = 0;
    while unsafe { wrap_start(context, subline, &mut offset) } {
        let length = unsafe { insert(context, line_start + inserted + offset) };
        if length < 0 {
            break;
        }
        inserted += length;
        subline += 1;
    }
}
