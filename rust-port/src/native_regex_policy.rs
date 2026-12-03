//! Document iterator and search selection policy behind the native regex ABI.
//! Boost's parser/matcher and replacement formatter are still native callers.
use std::ffi::c_void;

pub type ReadByte = unsafe extern "C" fn(*mut c_void, isize) -> u8;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Utf16Cursor {
    pub position: isize,
    pub end: isize,
    pub characters: [u16; 2],
    pub index: i32,
    pub utf8_length: i32,
    pub utf16_length: i32,
}

unsafe fn read(cursor: &mut Utf16Cursor, context: *mut c_void, byte: ReadByte) {
    let mut current = unsafe { byte(context, cursor.position) };
    if current & 0x80 == 0 {
        cursor.utf8_length = 1;
        cursor.utf16_length = 1;
        cursor.index = 0;
        cursor.characters[0] = u16::from(current);
        return;
    }
    let mut mask = 0x40;
    let mut remaining = 1;
    loop {
        mask >>= 1;
        remaining += 1;
        if current & mask == 0 {
            break;
        }
    }
    // The original indexes a seven-entry mask table. BE/BF/FE/FF at a lead
    // position index outside it; consume one replacement unit safely.
    let masks = [0x7f, 0x3f, 0x1f, 0x0f, 0x07, 0x03, 0x01];
    if remaining >= masks.len() {
        cursor.characters[0] = 0xfffd;
        cursor.utf8_length = 1;
        cursor.utf16_length = 1;
        return;
    }
    let mut result = u32::from(current & masks[remaining]);
    let mut position = cursor.position;
    cursor.utf8_length = 1;
    loop {
        remaining -= 1;
        if remaining == 0 || position >= cursor.end {
            break;
        }
        position += 1;
        current = unsafe { byte(context, position) };
        if current & 0xc0 != 0x80 {
            break;
        }
        result = (result << 6) | u32::from(current & 0x3f);
        cursor.utf8_length += 1;
    }
    if result >= 0x10000 {
        result -= 0x10000;
        cursor.utf16_length = 2;
        cursor.characters[0] = (0xd800 + (result >> 10)) as u16;
        cursor.characters[1] = (0xdc00 + (result & 0x3ff)) as u16;
    } else {
        cursor.utf16_length = 1;
        cursor.characters[0] = result as u16;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_utf16_cursor(
    cursor: *mut Utf16Cursor,
    operation: u32,
    context: *mut c_void,
    byte: ReadByte,
) {
    let Some(cursor) = (unsafe { cursor.as_mut() }) else {
        return;
    };
    match operation {
        0 => {
            cursor.position = cursor.position.min(cursor.end);
            unsafe { read(cursor, context, byte) };
        }
        1 => {
            if cursor.utf16_length == 2 && cursor.index == 0 {
                cursor.index = 1;
            } else {
                cursor.position = (cursor.position + cursor.utf8_length as isize).min(cursor.end);
                cursor.index = 0;
                unsafe { read(cursor, context, byte) };
            }
        }
        2 => {
            if cursor.utf16_length == 2 && cursor.index == 1 {
                cursor.index = 0;
            } else {
                cursor.position -= 1;
                while unsafe { byte(context, cursor.position) } & 0xc0 == 0x80
                    && cursor.position > 0
                {
                    cursor.position -= 1;
                }
                unsafe { read(cursor, context, byte) };
                if cursor.utf16_length == 2 {
                    cursor.index = 1;
                }
            }
        }
        3 => unsafe { read(cursor, context, byte) },
        _ => {}
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn notex_regex_direction(start: isize, end: isize, previous: i32) -> i32 {
    if start > end || (start == end && previous < 0) {
        -1
    } else {
        1
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn notex_regex_empty_policy(
    flags: u32,
    continuation: bool,
    last_empty: bool,
) -> u32 {
    let style = flags & 0xe0000000;
    let allowed = style != 0;
    let at_start = allowed
        && (flags & 0x80000000 != 0 || !continuation || (style == 0x40000000 && !last_empty));
    u32::from(allowed) | (u32::from(at_start) << 1)
}

#[repr(C)]
pub struct Continuation {
    pub position: isize,
    pub end: isize,
    pub continuation_end: isize,
    pub modified: bool,
}

#[unsafe(no_mangle)]
pub extern "C" fn notex_regex_is_continuation(
    same_document: bool,
    modified: bool,
    start: isize,
    position: isize,
    continuation_end: isize,
    direction: i32,
) -> bool {
    same_document
        && !modified
        && if direction > 0 {
            start == continuation_end
        } else {
            start == position
        }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_modified(
    state: *mut Continuation,
    same_document: bool,
    flags: u32,
    position: isize,
    length: isize,
) {
    let Some(state) = (unsafe { state.as_mut() }) else {
        return;
    };
    if !same_document {
        return;
    }
    if flags & (0x20 | 0x40) != 0 {
        state.modified = true;
    } else if flags & 2 != 0 {
        if position == state.position && length == state.end - state.position {
            state.continuation_end = state.position;
        } else {
            state.modified = true;
        }
    } else if flags & 1 != 0 {
        if position == state.position && state.position == state.continuation_end {
            state.continuation_end += length;
        } else {
            state.modified = true;
        }
    }
}

pub type NextPosition = unsafe extern "C" fn(*mut c_void, isize) -> isize;
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_next_character(
    position: isize,
    skip_crlf: bool,
    context: *mut c_void,
    byte: ReadByte,
    next: NextPosition,
) -> isize {
    if skip_crlf
        && unsafe { byte(context, position) } == 13
        && unsafe { byte(context, position + 1) } == 10
    {
        position + 2
    } else {
        unsafe { next(context, position) }.max(position + 1)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_line_boundary(
    position: isize,
    length: isize,
    end: bool,
    context: *mut c_void,
    byte: ReadByte,
) -> bool {
    if end {
        position == length
            || unsafe { byte(context, position) } == 13
            || (unsafe { byte(context, position) } == 10
                && (position == 0 || unsafe { byte(context, position - 1) } != 13))
    } else {
        position == 0
            || unsafe { byte(context, position - 1) } == 10
            || (unsafe { byte(context, position - 1) } == 13
                && unsafe { byte(context, position) } != 10)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MatchRange {
    pub start: isize,
    pub end: isize,
}

// Operations: 0=engine search, 1=byte, 2=next document character, 3=save native
// best-match snapshot. Callback returns -1 on a contained C++ exception, 0 on
// search miss and 1 on success. No C++ exception may cross this Rust frame.
pub type Query = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut MatchRange) -> i32;

unsafe fn next(
    position: isize,
    skip_crlf: bool,
    context: *mut c_void,
    query: Query,
) -> Result<isize, ()> {
    let mut output = MatchRange::default();
    if skip_crlf {
        if unsafe { query(context, 1, position, 0, &mut output) } < 0 {
            return Err(());
        }
        if output.start == 13 {
            if unsafe { query(context, 1, position + 1, 0, &mut output) } < 0 {
                return Err(());
            }
            if output.start == 10 {
                return Ok(position + 2);
            }
        }
    }
    if unsafe { query(context, 2, position, 0, &mut output) } < 0 {
        return Err(());
    }
    Ok(output.start.max(position + 1))
}

unsafe fn forward(
    start: isize,
    end: isize,
    allowed: bool,
    at_start: bool,
    skip_crlf: bool,
    context: *mut c_void,
    query: Query,
) -> Result<Option<MatchRange>, ()> {
    let mut position = start;
    while position <= end {
        let mut found = MatchRange::default();
        match unsafe { query(context, 0, position, end, &mut found) } {
            -1 => return Err(()),
            0 => return Ok(None),
            _ => {}
        }
        if found.end != found.start || (allowed && (at_start || found.start > start)) {
            return Ok(Some(found));
        }
        position = unsafe { next(found.start, skip_crlf, context, query)? };
    }
    Ok(None)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_regex_select(
    start: isize,
    end: isize,
    backward: bool,
    allowed: bool,
    at_start: bool,
    skip_crlf: bool,
    context: *mut c_void,
    query: Query,
    output: *mut MatchRange,
) -> i32 {
    let selected = if backward {
        let mut position = start;
        let mut best = None;
        loop {
            let found = match unsafe {
                forward(position, end, allowed, allowed, skip_crlf, context, query)
            } {
                Ok(Some(found)) => found,
                Ok(None) => break Ok(best),
                Err(()) => break Err(()),
            };
            let best_end = best.map_or(-1, |range: MatchRange| range.end);
            if found.end > best_end && (found.end < end || found.start != found.end || at_start) {
                let mut ignored = MatchRange::default();
                if unsafe { query(context, 3, found.start, found.end, &mut ignored) } < 0 {
                    break Err(());
                }
                best = Some(found);
            }
            position = match unsafe { next(found.start, skip_crlf, context, query) } {
                Ok(position) => position,
                Err(()) => break Err(()),
            };
        }
    } else {
        unsafe { forward(start, end, allowed, at_start, skip_crlf, context, query) }
    };
    match selected {
        Ok(Some(range)) => {
            if let Some(output) = unsafe { output.as_mut() } {
                *output = range;
            }
            1
        }
        Ok(None) => 0,
        Err(()) => -1,
    }
}
