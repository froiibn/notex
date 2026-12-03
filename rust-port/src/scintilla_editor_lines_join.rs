// Join-lines traversal with native Scintilla edits.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::c_void;

#[repr(C)]
struct JoinRange {
    position: isize,
    end: isize,
}

#[repr(C)]
struct Ending {
    width: isize,
    previous: u8,
}

type ReadRange = unsafe extern "C" fn(*mut c_void, isize) -> JoinRange;
type ReadEnding = unsafe extern "C" fn(*mut c_void, isize) -> Ending;
type Edit = unsafe extern "C" fn(*mut c_void, isize, isize, bool) -> bool;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_editor_join_lines(
    context: *mut c_void,
    line: isize,
    range: ReadRange,
    ending: ReadEnding,
    edit: Edit,
) {
    loop {
        let range = unsafe { range(context, line) };
        if range.position >= range.end {
            break;
        }
        let ending = unsafe { ending(context, range.position) };
        if !unsafe {
            edit(
                context,
                range.position,
                ending.width,
                ending.previous != b' ',
            )
        } {
            break;
        }
    }
}
