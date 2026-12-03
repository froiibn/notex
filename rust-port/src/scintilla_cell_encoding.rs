// UTF-8 line-end and index-width scans for Scintilla's native text buffer.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

use crate::scintilla_unicode::{WIDTH_MASK, classify};
use std::slice;

#[inline]
fn separator(first: u8, second: u8, third: u8) -> bool {
    first == 0xe2 && second == 0x80 && matches!(third, 0xa8 | 0xa9)
}

#[inline]
fn next_line(first: u8, second: u8) -> bool {
    first == 0xc2 && second == 0x85
}

#[unsafe(no_mangle)]
extern "C" fn notex_cell_utf8_line_end_overlap(
    first: u8,
    second: u8,
    third: u8,
    fourth: u8,
) -> bool {
    separator(first, second, third) || separator(second, third, fourth) || next_line(second, third)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_contains_line_end(
    input: *const u8,
    length: usize,
    unicode: bool,
) -> bool {
    if length == 0 {
        return false;
    }
    let input = unsafe { slice::from_raw_parts(input, length) };
    let mut previous = 0;
    let mut before_previous = 0;
    for &current in input {
        if matches!(current, b'\r' | b'\n')
            || (unicode
                && (separator(before_previous, previous, current) || next_line(previous, current)))
        {
            return true;
        }
        before_previous = previous;
        previous = current;
    }
    false
}

#[repr(C)]
struct Widths {
    base: isize,
    supplementary: isize,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_utf8_index_widths(input: *const u8, length: usize) -> Widths {
    let mut widths = Widths {
        base: 0,
        supplementary: 0,
    };
    if length == 0 {
        return widths;
    }
    let mut input = unsafe { slice::from_raw_parts(input, length) };
    while let Some(&lead) = input.first() {
        // A well-formed encoded noncharacter still occupies its classified width in this index.
        let width = if lead.is_ascii() {
            1
        } else {
            (classify(input) & WIDTH_MASK) as usize
        };
        if width == 4 {
            widths.supplementary += 1;
        } else {
            widths.base += 1;
        }
        input = &input[width..];
    }
    widths
}

#[unsafe(no_mangle)]
extern "C" fn notex_cell_line_end_position(
    start: isize,
    following_start: isize,
    unicode: bool,
    first: u8,
    previous: u8,
    last: u8,
) -> isize {
    if unicode {
        if separator(first, previous, last) {
            return following_start - 3;
        }
        if next_line(previous, last) {
            return following_start - 2;
        }
    }
    let position = following_start - 1;
    position - isize::from(position > start && previous == b'\r')
}
