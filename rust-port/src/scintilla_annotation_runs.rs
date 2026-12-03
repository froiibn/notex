// Group annotation bytes with the same style for Scintilla's native painter.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{ffi::c_void, slice};

#[repr(C)]
#[derive(Clone, Copy)]
struct Run {
    start: usize,
    length: usize,
    style: u8,
}

type Replay = unsafe extern "C" fn(*mut c_void, *const Run, usize) -> bool;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_annotation_style_runs(
    styles: *const u8,
    length: usize,
    context: *mut c_void,
    replay: Replay,
) {
    if length == 0 {
        return;
    }
    let styles = unsafe { slice::from_raw_parts(styles, length) };
    let mut runs = [Run {
        start: 0,
        length: 0,
        style: 0,
    }; 64];
    let mut used = 0;
    let mut start = 0;
    while start < length {
        let style = styles[start];
        let end = styles[start + 1..]
            .iter()
            .position(|&other| other != style)
            .map_or(length, |offset| start + 1 + offset);
        runs[used] = Run {
            start,
            length: end - start,
            style,
        };
        used += 1;
        if used == runs.len() {
            if !unsafe { replay(context, runs.as_ptr(), used) } {
                return;
            }
            used = 0;
        }
        start = end;
    }
    if used != 0 {
        unsafe { replay(context, runs.as_ptr(), used) };
    }
}
