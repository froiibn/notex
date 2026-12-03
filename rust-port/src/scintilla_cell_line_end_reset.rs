// Line-start events for rebuilding Scintilla's native line indexes.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{ffi::c_void, slice};

#[repr(C)]
#[derive(Clone, Copy)]
struct LineEnd {
    position: isize,
    patch: bool,
}

type Replay = unsafe extern "C" fn(*mut c_void, *const LineEnd, usize) -> bool;

unsafe fn view<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(pointer, length) }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_rebuild_line_ends(
    left: *const u8,
    left_len: usize,
    right: *const u8,
    right_len: usize,
    unicode: bool,
    context: *mut c_void,
    replay: Replay,
) {
    let (left, right) = unsafe { (view(left, left_len), view(right, right_len)) };
    let mut events = [LineEnd {
        position: 0,
        patch: false,
    }; 256];
    let mut used = 0;
    let mut before_previous = 0;
    let mut previous = 0;
    for (position, &current) in left.iter().chain(right.iter()).enumerate() {
        if matches!(current, b'\r' | b'\n')
            || (unicode
                && matches!(
                    (before_previous, previous, current),
                    (0xe2, 0x80, 0xa8 | 0xa9) | (_, 0xc2, 0x85)
                ))
        {
            events[used] = LineEnd {
                position: (position + 1) as isize,
                patch: previous == b'\r' && current == b'\n',
            };
            used += 1;
            if used == events.len() {
                if !unsafe { replay(context, events.as_ptr(), used) } {
                    return;
                }
                used = 0;
            }
        }
        before_previous = previous;
        previous = current;
    }
    if used != 0 {
        unsafe { replay(context, events.as_ptr(), used) };
    }
}
