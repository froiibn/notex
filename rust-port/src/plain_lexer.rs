//! Style and fold logic for the vendored Null and Indent lexers.
//! Original Null lexer Copyright 1998-2001 by Neil Hodgson. See lexilla/License.txt.

use std::ffi::c_void;

const BASE: i32 = 0x400;
const WHITE: i32 = 0x1000;
const HEADER: i32 = 0x2000;

unsafe extern "C-unwind" {
    fn notex_plain_end(document: *mut c_void, position: usize);
    fn notex_indent_line(document: *mut c_void, position: usize) -> isize;
    fn notex_indent_start(document: *mut c_void, line: isize) -> usize;
    fn notex_indent_byte(document: *mut c_void, position: usize) -> u8;
    fn notex_indent_level(document: *mut c_void, line: isize, level: i32);
}

/// # Safety
/// `document` must be live and the byte range must be inside the document.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_plain_lex(document: *mut c_void, start: usize, length: usize) {
    if length != 0 {
        // Both original lexers advance styling by marking only the final byte.
        unsafe { notex_plain_end(document, start + length - 1) };
    }
}

struct Line {
    next_byte: usize,
    level: i32,
    visible: bool,
}

fn line_indent(document: *mut c_void, line: isize, end: usize) -> Line {
    let mut position = unsafe { notex_indent_start(document, line) };
    let mut limit = unsafe { notex_indent_start(document, line + 1) }.min(end);
    while limit > position
        && matches!(
            unsafe { notex_indent_byte(document, limit - 1) },
            b'\r' | b'\n'
        )
    {
        limit -= 1;
    }
    let mut level = BASE;
    while position < limit {
        let byte = unsafe { notex_indent_byte(document, position) };
        position += 1;
        if !matches!(byte, b' ' | b'\t'..=b'\r') {
            return Line {
                next_byte: position,
                level,
                visible: true,
            };
        }
        level = level.saturating_add(1);
    }
    Line {
        next_byte: position,
        level,
        visible: false,
    }
}

/// # Safety
/// `document` must be live and the byte range must be inside the document.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_indent_fold(document: *mut c_void, start: usize, length: usize) {
    let end = start + length;
    let mut line = unsafe { notex_indent_line(document, start) };
    let mut current = line_indent(document, line, end);
    while current.next_byte < end {
        let next = line_indent(document, line + 1, end);
        let level = if !current.visible {
            current.level | WHITE
        } else if next.level > current.level {
            current.level | HEADER
        } else {
            current.level
        };
        unsafe { notex_indent_level(document, line, level) };
        line += 1;
        current = next;
    }
}
