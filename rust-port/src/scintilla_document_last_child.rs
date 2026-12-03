// Fold descendants and progressive styling requests for Scintilla.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

const WHITE: c_int = 0x1000;
const NUMBER: c_int = 0x0fff;

type FoldLevel = unsafe extern "C" fn(*mut c_void, isize) -> c_int;
type Style = unsafe extern "C" fn(*mut c_void, isize, isize) -> c_int;

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_last_child(
    context: *mut c_void,
    level: FoldLevel,
    style: Style,
    parent: isize,
    level_start: c_int,
    max_line: isize,
    last_line: isize,
) -> isize {
    let level = |line| unsafe { level(context, line) };
    let last_line = if last_line == -1 {
        max_line
    } else {
        max_line.min(last_line)
    };
    let level_start = level_start & NUMBER;
    let mut child = parent;
    let mut style_lines = 1;
    while child < max_line {
        match unsafe { style(context, child, style_lines) } {
            1 => style_lines += (style_lines / 5).max(1),
            -1 => return parent,
            _ => (),
        }
        let next_level = level(child + 1);
        if next_level & WHITE == 0 && level_start >= (next_level & NUMBER) {
            break;
        }
        if child >= last_line && level(child) & WHITE == 0 {
            break;
        }
        child += 1;
    }
    if child > parent && level_start > (level(child + 1) & NUMBER) && level(child) & WHITE != 0 {
        child -= 1;
    }
    child
}
