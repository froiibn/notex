// Plan line-index updates for text inserted into Scintilla's native buffer.
// Copyright 1998-2001 by Neil Hodgson. See ../../scintilla/License.txt.

use std::{
    ffi::{c_int, c_void},
    slice,
};

const BULK: c_int = 0;
const INSERT: c_int = 1;
const PATCH: c_int = 2;
const REMOVE: c_int = 3;

const LF: u8 = 1;
const CR: u8 = 2;
const SEPARATOR: u8 = 3;
const NEXT_LINE: u8 = 4;

const fn line_types(unicode: bool) -> [u8; 256] {
    let mut types = [0; 256];
    types[b'\n' as usize] = LF;
    types[b'\r' as usize] = CR;
    if unicode {
        types[0xa8] = SEPARATOR;
        types[0xa9] = SEPARATOR;
        types[0x85] = NEXT_LINE;
    }
    types
}

const DEFAULT_TYPES: [u8; 256] = line_types(false);
const UNICODE_TYPES: [u8; 256] = line_types(true);

type Replay = unsafe extern "C" fn(*mut c_void, c_int, *const isize, usize) -> bool;

fn separator(before: u8, previous: u8, current: u8) -> bool {
    matches!((before, previous, current), (0xe2, 0x80, 0xa8 | 0xa9))
}

fn next_line(previous: u8, current: u8) -> bool {
    previous == 0xc2 && current == 0x85
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_cell_plan_insert_lines(
    pointer: *const u8,
    length: usize,
    position: isize,
    mut before_previous: u8,
    mut previous: u8,
    after: u8,
    after_second: u8,
    unicode: bool,
    context: *mut c_void,
    replay: Replay,
) {
    if length == 0 {
        return;
    }
    let bytes = unsafe { slice::from_raw_parts(pointer, length) };
    let emit = |operation, positions: &[isize]| unsafe {
        replay(context, operation, positions.as_ptr(), positions.len())
    };
    let types = if unicode {
        &UNICODE_TYPES
    } else {
        &DEFAULT_TYPES
    };
    let mut positions = [0; 128];
    let mut used = 0;
    let end = bytes.len() - 1;
    let mut cursor = 0;

    if previous == b'\r' && bytes[0] == b'\n' {
        cursor += 1;
        if !emit(PATCH, &[position + 1]) {
            return;
        }
    }

    while cursor < end {
        let mut current = bytes[cursor];
        cursor += 1;
        let mut kind = types[usize::from(current)];
        while kind == 0 && cursor < end {
            before_previous = previous;
            previous = current;
            current = bytes[cursor];
            cursor += 1;
            kind = types[usize::from(current)];
        }
        let line_end = match kind {
            CR => {
                cursor += usize::from(bytes[cursor] == b'\n');
                true
            }
            LF => true,
            SEPARATOR => separator(before_previous, previous, current),
            NEXT_LINE => next_line(previous, current),
            _ => false,
        };
        if line_end {
            positions[used] = position + cursor as isize;
            used += 1;
            if used == positions.len() {
                if !emit(BULK, &positions) {
                    return;
                }
                used = 0;
            }
        }
        before_previous = previous;
        previous = current;
    }
    if used != 0 && !emit(BULK, &positions[..used]) {
        return;
    }

    let last = bytes[end];
    let end_position = position + length as isize;
    if cursor == end
        && (matches!(last, b'\r' | b'\n')
            || (unicode
                && (separator(before_previous, previous, last) || next_line(previous, last))))
        && !emit(INSERT, &[end_position])
    {
        return;
    }

    if after == b'\n' {
        if last == b'\r' {
            emit(REMOVE, &[]);
        }
    } else if unicode && !after.is_ascii() {
        before_previous = previous;
        previous = last;
        for (offset, current) in [after, after_second].into_iter().enumerate() {
            if (separator(before_previous, previous, current)
                || (offset == 0 && next_line(previous, current)))
                && !emit(INSERT, &[end_position + offset as isize + 1])
            {
                return;
            }
            before_previous = previous;
            previous = current;
        }
    }
}
