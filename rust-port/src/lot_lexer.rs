//! MPT LOT log lexer based on the vendored Lexilla implementation.
//! Original copyright 2003 by Marius Gheorghe. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range},
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const HEADER: i32 = 1;
const BREAK: i32 = 2;
const SET: i32 = 3;
const PASS: i32 = 4;
const FAIL: i32 = 5;
const ABORT: i32 = 6;
const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
const FOLD_MASK: i32 = 0x0fff;

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointer is an `Accessor`.
unsafe fn notex_lot_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { &mut *accessor.cast::<Accessor>() }.safe_get_char_at(position, b' ')
}

unsafe fn notex_lot_style(accessor: *mut c_void, end: isize, style: i32) {
    unsafe { &mut *accessor.cast::<Accessor>() }.colour_to(end as usize, style);
}

unsafe fn notex_lot_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { &*accessor.cast::<Accessor>() }.style_at(position) as i8)
}

unsafe fn notex_lot_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { &*accessor.cast::<Accessor>() }.get_line(position)
}

unsafe fn notex_lot_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { &*accessor.cast::<Accessor>() }.level_at(line)
}

unsafe fn notex_lot_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { &mut *accessor.cast::<Accessor>() }.set_level(line, level);
}

fn space(byte: u8) -> bool {
    matches!(byte, b' ' | 9..=13)
}

fn line_style(line: &[u8]) -> i32 {
    let Some(first) = line.iter().position(|&byte| !space(byte)) else {
        return DEFAULT;
    };
    match line[first] {
        b'*' => FAIL,
        b'+' | b'|' => HEADER,
        b':' => SET,
        b'-' => BREAK,
        _ => {
            for (word, style) in [
                (b"PASSED".as_slice(), PASS),
                (b"FAILED", FAIL),
                (b"ABORTED", ABORT),
            ] {
                if line.windows(word.len()).any(|window| window == word) {
                    return style;
                }
            }
            if first == 0 { DEFAULT } else { PASS }
        }
    }
}

/// # Safety
/// The native accessor remains live through the styling pass.
unsafe fn notex_lot_lex(accessor: *mut c_void, mut position: isize, end: isize) {
    let mut line = Vec::with_capacity(256);
    while position < end {
        let byte = unsafe { notex_lot_byte(accessor, position) };
        line.push(byte);
        if byte == b'\r' && unsafe { notex_lot_byte(accessor, position + 1) } == b'\n' {
            line.push(b'\n');
            position += 1;
            unsafe { notex_lot_style(accessor, position, line_style(&line)) };
            line.clear();
        }
        position += 1;
    }
    if !line.is_empty() {
        unsafe { notex_lot_style(accessor, position - 1, line_style(&line)) };
    }
}

/// # Safety
/// The native accessor remains live through the folding pass.
unsafe fn notex_lot_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    compact: bool,
) {
    let mut line = unsafe { notex_lot_line(accessor, start) };
    let mut style = if start > 1 {
        unsafe { notex_lot_style_at(accessor, start - 2) }
    } else {
        DEFAULT
    };
    let mut next_style = unsafe { notex_lot_style_at(accessor, start) };
    let mut level = FOLD_BASE;
    let mut visible = false;
    for position in start..end {
        let byte = unsafe { notex_lot_byte(accessor, position) };
        if byte == b'\r' && unsafe { notex_lot_byte(accessor, position + 1) } == b'\n' {
            let previous = style;
            style = next_style;
            next_style = unsafe { notex_lot_style_at(accessor, position + 2) };
            level = FOLD_BASE;
            if style != FAIL {
                if line == 0 || previous == FAIL {
                    level |= FOLD_HEADER;
                } else {
                    level += 1;
                }
                if !visible && compact {
                    level |= FOLD_WHITE;
                }
            }
            if level != unsafe { notex_lot_level(accessor, line) } {
                unsafe { notex_lot_set_level(accessor, line, level) };
            }
            line += 1;
            visible = false;
        }
        visible |= !space(byte);
    }
    let flags = unsafe { notex_lot_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_lot_set_level(accessor, line, level | flags) };
}

fn lex_lot(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    accessor.start_at(start);
    accessor.start_segment(start);
    let first = start as isize;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_lot_lex(accessor.cast(), first, first + length) };
}

fn fold_lot(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let compact = accessor.get_property_int(b"fold.compact", 0) != 0;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_lot_fold(accessor.cast(), first, first + length, compact) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 47, // SCLEX_LOT
    name: c"lot",
    create: Create::Functions {
        lexer: lex_lot,
        folder: Some(fold_lot),
        classes: &[],
    },
    word_list_descriptions: Some(&[]),
};
