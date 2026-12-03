// Fold block highlight and repaint boundaries for Scintilla's fold margin.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};

const WHITE: c_int = 0x1000;
const HEADER: c_int = 0x2000;
const NUMBER: c_int = 0x0fff;
const BASE: c_int = 0x400;

type Level = unsafe extern "C" fn(*mut c_void, isize) -> c_int;
type Parent = unsafe extern "C" fn(*mut c_void, isize) -> isize;
type LastChild = unsafe extern "C" fn(*mut c_void, isize, isize, *mut isize) -> bool;

#[repr(C)]
struct Highlight {
    begin: isize,
    end: isize,
    before: isize,
    after: isize,
}

const CLEAR: Highlight = Highlight {
    begin: -1,
    end: -1,
    before: -1,
    after: -1,
};

fn number(level: c_int) -> c_int {
    level & NUMBER
}

fn white(level: c_int) -> bool {
    level & WHITE != 0
}

fn header(level: c_int) -> bool {
    level & HEADER != 0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_document_fold_highlight(
    context: *mut c_void,
    level: Level,
    parent: Parent,
    last_child: LastChild,
    line: isize,
    last_line: isize,
) -> Highlight {
    let level = |line| unsafe { level(context, line) };
    let parent = |line| unsafe { parent(context, line) };
    let last_line = line.max(last_line) + 1;
    let child = |line| {
        let mut end = 0;
        unsafe { last_child(context, line, last_line, &mut end) }.then_some(end)
    };

    let initial = level(line);
    let mut look = line;
    let mut current = initial;
    while look > 0
        && (white(current) || (header(current) && number(current) >= number(level(look + 1))))
    {
        look -= 1;
        current = level(look);
    }

    let mut begin = if header(current) { look } else { parent(look) };
    if begin == -1 {
        return CLEAR;
    }
    let Some(mut end) = child(begin) else {
        return CLEAR;
    };
    let mut before = -1;
    if end < line {
        look = begin - 1;
        current = level(look);
        while look >= 0 && number(current) >= BASE {
            if header(current) {
                let Some(other_end) = child(look) else {
                    return CLEAR;
                };
                if other_end == line {
                    begin = look;
                    end = line;
                    before = line - 1;
                }
            }
            if look > 0 && number(current) == BASE && number(level(look - 1)) > number(current) {
                break;
            }
            look -= 1;
            current = level(look);
        }
    }
    if before == -1 {
        look = line - 1;
        current = level(look);
        while look >= begin {
            if white(current) || number(current) > number(initial) {
                before = look;
                break;
            }
            look -= 1;
            current = level(look);
        }
        if before == -1 {
            before = begin - 1;
        }
    }

    look = line + 1;
    current = level(look);
    while look <= end {
        if header(current) && number(current) < number(level(look + 1)) {
            return Highlight {
                begin,
                end,
                before,
                after: look,
            };
        }
        look += 1;
        current = level(look);
    }
    Highlight {
        begin,
        end,
        before,
        after: end + 1,
    }
}
