//! Lexilla document-range, indentation and cursor algorithms. Native callbacks
//! catch C++ exceptions and report failure; no C++ unwind crosses a Rust frame.
use std::{
    cell::Cell,
    ffi::{CStr, c_char, c_void},
};

type Query = unsafe extern "C" fn(*mut c_void, u32, isize, isize, *mut isize, *mut isize) -> bool;
struct Reader {
    context: *mut c_void,
    query: Query,
}
impl Reader {
    fn get(&self, operation: u32, position: isize, extra: isize) -> Option<isize> {
        let mut value = 0;
        unsafe {
            (self.query)(
                self.context,
                operation,
                position,
                extra,
                &mut value,
                std::ptr::null_mut(),
            )
        }
        .then_some(value)
    }
    fn byte(&self, position: isize, default: u8) -> Option<u8> {
        self.get(0, position, isize::from(default))
            .map(|value| value as u8)
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_accessor_window(
    position: isize,
    length: isize,
    start: *mut isize,
    end: *mut isize,
) {
    let mut first = position.saturating_sub(500);
    if first.saturating_add(4000) > length {
        first = length.saturating_sub(4000);
    }
    first = first.max(0);
    unsafe {
        *start = first;
        *end = first.saturating_add(4000).min(length);
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_accessor_encoding(page: i32) -> i32 {
    match page {
        65001 => 1,
        932 | 936 | 949 | 950 | 1361 => 2,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_accessor_match(
    context: *mut c_void,
    query: Query,
    position: isize,
    text: *const u8,
    length: usize,
    lower: bool,
) -> bool {
    let reader = Reader { context, query };
    for index in 0..length {
        let Some(mut ch) = reader.byte(position.wrapping_add(index as isize), b' ') else {
            return false;
        };
        if lower {
            ch = ch.to_ascii_lowercase();
        }
        if ch != unsafe { *text.add(index) } {
            return false;
        }
    }
    true
}

#[unsafe(no_mangle)]
extern "C" fn notex_accessor_range_length(start: usize, end: usize, document: usize) -> usize {
    end.min(document).saturating_sub(start)
}

// Zero the whole caller buffer, copy from the native cache when possible, or
// return a length for a subsequent native IDocument::GetCharRange call.
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_accessor_range(
    start: usize,
    end: usize,
    document: usize,
    output: *mut u8,
    capacity: usize,
    cache: *const u8,
    cache_start: isize,
    cache_end: isize,
) -> usize {
    if capacity == 0 || output.is_null() {
        return usize::MAX;
    }
    unsafe {
        std::ptr::write_bytes(output, 0, capacity);
    }
    let end = end.min(start.saturating_add(capacity - 1)).min(document);
    let count = end.saturating_sub(start);
    if end < start {
        return usize::MAX;
    }
    if cache_start >= 0 && start >= cache_start as usize && end <= cache_end as usize {
        unsafe {
            std::ptr::copy_nonoverlapping(cache.add(start - cache_start as usize), output, count);
        }
        usize::MAX
    } else {
        count
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_accessor_lower(output: *mut u8, capacity: usize) {
    for index in 0..capacity {
        let ch = unsafe { output.add(index) };
        if unsafe { *ch } == 0 {
            break;
        }
        unsafe {
            *ch = (*ch).to_ascii_lowercase();
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_accessor_colour_length(segment: usize, position: usize) -> usize {
    position.wrapping_add(1).saturating_sub(segment)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_accessor_colour(
    buffer: *mut u8,
    valid: *mut isize,
    segment: *mut usize,
    count: usize,
    style: i32,
) -> bool {
    unsafe {
        *segment = (*segment).wrapping_add(count);
    }
    let used = unsafe { *valid } as usize;
    if count < 4000usize.saturating_sub(used) {
        unsafe {
            std::ptr::write_bytes(buffer.add(used), style as u8, count);
            *valid += count as isize;
        }
        false
    } else {
        true
    }
}

#[unsafe(no_mangle)]
extern "C" fn notex_accessor_fold_flags(line: i32, next: i32, white: bool, permitted: bool) -> i32 {
    (if white { 0x1000 } else { 0 }) | (if line < next && permitted { 0x2000 } else { 0 })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_accessor_indent(
    context: *mut c_void,
    query: Query,
    line: isize,
    length: isize,
    flags: *mut i32,
    comment: bool,
) -> i32 {
    let reader = Reader { context, query };
    let Some(first) = reader.get(2, line, 0) else {
        return 0;
    };
    let mut position = first;
    let Some(mut ch) = reader.get(6, position, 0) else {
        return 0;
    };
    let mut prefix = line > 0;
    let mut previous = if prefix {
        match reader.get(2, line - 1, 0) {
            Some(pos) => pos,
            None => return 0,
        }
    } else {
        0
    };
    let mut spaces = 0;
    let mut indent = 0i32;
    while (ch == 32 || ch == 9) && position < length {
        if prefix {
            let Some(prior) = reader.get(6, previous, 0) else {
                return 0;
            };
            previous += 1;
            if prior == 32 || prior == 9 {
                if prior != ch {
                    spaces |= 8;
                }
            } else {
                prefix = false;
            }
        }
        if ch == 32 {
            spaces |= 1;
            indent = indent.wrapping_add(1);
        } else {
            spaces |= 2;
            if spaces & 1 != 0 {
                spaces |= 4;
            }
            indent = (indent / 8 + 1).wrapping_mul(8);
        }
        position += 1;
        let Some(next) = reader.get(6, position, 0) else {
            return 0;
        };
        ch = next;
    }
    if !flags.is_null() {
        unsafe {
            *flags = spaces;
        }
    }
    indent = indent.wrapping_add(0x400);
    // The original queries LineStart again after publishing the flags. Preserve
    // that observable callback/exception order rather than reusing `first`.
    let Some(final_start) = reader.get(2, line, 0) else {
        return 0;
    };
    let white = final_start == length
        || matches!(ch, 32 | 9 | 10 | 13)
        || (comment && reader.get(7, position, length - position).unwrap_or(0) != 0);
    indent | if white { 0x1000 } else { 0 }
}

// Mirrors only StyleContext's public primitive suffix. Native compile-time
// offset/size checks enforce this ABI on supported 64-bit Windows compilers.
#[repr(C)]
pub struct Cursor {
    position: Cell<usize>,
    line: Cell<isize>,
    line_end: Cell<isize>,
    next_line: Cell<isize>,
    at_start: Cell<bool>,
    at_end: Cell<bool>,
    state: Cell<i32>,
    previous: Cell<i32>,
    ch: Cell<i32>,
    width: Cell<isize>,
    next: Cell<i32>,
    next_width: Cell<isize>,
}
// Native callbacks may observe these live fields. Cell preserves the scalar
// representation without holding an exclusive Rust borrow across those calls.
const _: () = assert!(std::mem::size_of::<Cursor>() == 72);
#[repr(C)]
pub struct Relative {
    position: usize,
    last: usize,
    offset: isize,
}

#[unsafe(no_mangle)]
extern "C" fn notex_context_end(start: usize, length: usize, document: usize) -> usize {
    let end = start.wrapping_add(length);
    if end < document {
        end
    } else {
        document.wrapping_add(1)
    }
}
#[unsafe(no_mangle)]
extern "C" fn notex_context_mask(style: i32, mask: i32) -> i32 {
    style & mask
}
#[unsafe(no_mangle)]
extern "C" fn notex_context_colour_position(position: usize, document: usize) -> usize {
    position.wrapping_sub(if position > document { 2 } else { 1 })
}

fn next(state: &Cursor, reader: &Reader, multibyte: bool, last_line: isize) -> bool {
    let position = state
        .position
        .get()
        .wrapping_add(state.width.get() as usize) as isize;
    if multibyte {
        let mut value = 0;
        if !unsafe {
            (reader.query)(
                reader.context,
                4,
                position,
                0,
                &mut value,
                state.next_width.as_ptr(),
            )
        } {
            return false;
        }
        state.next.set(value as i32);
    } else {
        let Some(value) = reader.byte(position, 0) else {
            return false;
        };
        state.next.set(i32::from(value));
    }
    state.at_end.set(
        state.position.get() as isize
            >= if state.line.get() < last_line {
                state.next_line.get() - 1
            } else {
                state.next_line.get()
            },
    );
    true
}

fn forward(state: &Cursor, reader: &Reader, multibyte: bool, last_line: isize, end: usize) -> bool {
    if state.position.get() < end {
        state.at_start.set(state.at_end.get());
        if state.at_start.get() {
            state.line.set(state.line.get() + 1);
            let Some(value) = reader.get(3, state.line.get(), 0) else {
                return false;
            };
            state.line_end.set(value);
            let Some(value) = reader.get(2, state.line.get() + 1, 0) else {
                return false;
            };
            state.next_line.set(value);
        }
        state.previous.set(state.ch.get());
        state.position.set(
            state
                .position
                .get()
                .wrapping_add(state.width.get() as usize),
        );
        state.ch.set(state.next.get());
        state.width.set(state.next_width.get());
        next(state, reader, multibyte, last_line)
    } else {
        state.at_start.set(false);
        state.previous.set(32);
        state.ch.set(32);
        state.next.set(32);
        state.at_end.set(true);
        true
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_context_next(
    state: *mut Cursor,
    context: *mut c_void,
    query: Query,
    multibyte: bool,
    last_line: isize,
) {
    next(
        unsafe { &*state },
        &Reader { context, query },
        multibyte,
        last_line,
    );
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_context_forward(
    state: *mut Cursor,
    context: *mut c_void,
    query: Query,
    multibyte: bool,
    last_line: isize,
    end: usize,
    count: isize,
    bytes: bool,
) {
    let state = unsafe { &*state };
    let reader = Reader { context, query };
    if bytes {
        let target = state.position.get().wrapping_add(count as usize);
        while target > state.position.get() {
            let before = state.position.get();
            if !forward(state, &reader, multibyte, last_line, end) || before == state.position.get()
            {
                break;
            }
        }
    } else {
        for _ in 0..count.max(0) {
            if !forward(state, &reader, multibyte, last_line, end) {
                break;
            }
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_context_relative(
    state: *const Cursor,
    cache: *mut Relative,
    context: *mut c_void,
    query: Query,
    multibyte: bool,
    offset: isize,
) -> i32 {
    let state = unsafe { &*state };
    if offset == 0 {
        return state.ch.get();
    }
    let reader = Reader { context, query };
    if !multibyte {
        return reader
            .byte(
                state.position.get().wrapping_add(offset as usize) as isize,
                0,
            )
            .unwrap_or(0) as i32;
    }
    let cache = unsafe { &mut *cache };
    if cache.last != state.position.get()
        || (offset > 0 && (cache.offset < 0 || offset < cache.offset))
        || (offset < 0 && (cache.offset > 0 || offset > cache.offset))
    {
        cache.position = state.position.get();
        cache.offset = 0;
    }
    let Some(position) = reader.get(
        5,
        cache.position as isize,
        offset.wrapping_sub(cache.offset),
    ) else {
        return 0;
    };
    let Some(ch) = reader.get(4, position, 0) else {
        return 0;
    };
    cache.position = position as usize;
    cache.last = state.position.get();
    cache.offset = offset;
    ch as i32
}

fn lower(ch: i32) -> i32 {
    if (65..=90).contains(&ch) { ch + 32 } else { ch }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_context_match(
    state: *const Cursor,
    context: *mut c_void,
    query: Query,
    pattern: *const c_char,
    mode: u32,
) -> bool {
    if pattern.is_null() {
        return false;
    }
    let pattern = unsafe { CStr::from_ptr(pattern) }.to_bytes();
    if pattern.is_empty() {
        return false;
    }
    let state = unsafe { &*state };
    let reader = Reader { context, query };
    for (index, expected) in pattern.iter().copied().enumerate() {
        if index < 2 {
            let actual = if index == 0 {
                state.ch.get()
            } else {
                state.next.get()
            };
            let actual = if mode != 0 { lower(actual) } else { actual };
            let expected = if mode == 2 {
                expected.to_ascii_lowercase()
            } else {
                expected
            };
            if actual != i32::from(expected) {
                return false;
            }
        } else {
            let Some(actual) = reader.byte(
                state.position.get().wrapping_add(index) as isize,
                if mode == 2 { 32 } else { 0 },
            ) else {
                return false;
            };
            let actual = if mode != 0 {
                actual.to_ascii_lowercase()
            } else {
                actual
            };
            let expected = if mode == 2 {
                expected.to_ascii_lowercase()
            } else {
                expected
            };
            if actual != expected {
                return false;
            }
        }
    }
    true
}
