// Line pair ordering and edit positions for Scintilla's line reversal.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_void;

#[derive(Default)]
#[repr(C)]
struct Pair {
    start_first: isize,
    start_second: isize,
    length_first: isize,
    length_second: isize,
}

type ReadPair = unsafe extern "C" fn(*mut c_void, isize, isize, *mut Pair) -> bool;
type Delete = unsafe extern "C" fn(*mut c_void, isize, isize) -> bool;
type Insert = unsafe extern "C" fn(*mut c_void, isize, bool) -> bool;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_reverse_lines(
    context: *mut c_void,
    start: isize,
    end: isize,
    read_pair: ReadPair,
    delete: Delete,
    insert: Insert,
) {
    if end <= start {
        return;
    }
    let pairs = (end - start + 1) / 2;
    let mut pair = Pair::default();
    for index in (0..pairs).rev() {
        let continue_edits = unsafe {
            read_pair(context, start + index, end - index, &mut pair)
                && delete(context, pair.start_second, pair.length_second)
                && delete(context, pair.start_first, pair.length_first)
                && insert(context, pair.start_second - pair.length_first, true)
                && insert(context, pair.start_first, false)
        };
        if !continue_edits {
            break;
        }
    }
}

type TransposeInsert = unsafe extern "C" fn(*mut c_void, isize, bool) -> isize;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_transpose_lines(
    context: *mut c_void,
    previous: isize,
    current: isize,
    previous_length: isize,
    current_length: isize,
    delete: Delete,
    insert: TransposeInsert,
) -> isize {
    if !unsafe { delete(context, current, current_length) }
        || !unsafe { delete(context, previous, previous_length) }
    {
        return current;
    }
    let inserted = unsafe { insert(context, previous, true) };
    if inserted < 0 {
        return current;
    }
    let position = current - previous_length + inserted;
    unsafe { insert(context, position, false) };
    position
}
