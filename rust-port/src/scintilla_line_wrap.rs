// Native Scintilla wrapped-line break policy over measured byte positions.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

use std::ffi::{c_int, c_void};
use std::slice;

const WRAP_CHAR: c_int = 2;
const WRAP_WHITESPACE: c_int = 3;

#[repr(C)]
struct Request {
    text: *const u8,
    styles: *const u8,
    length: isize,
    width: f64,
    indent: f64,
    mode: c_int,
    utf8: bool,
}

#[repr(C)]
struct Operations {
    position: unsafe extern "C" fn(*mut c_void, isize) -> f64,
    boundary: unsafe extern "C" fn(*mut c_void, isize, c_int, bool) -> isize,
    discard_combined: unsafe extern "C" fn(*mut c_void, isize, isize) -> isize,
    add_line_start: unsafe extern "C" fn(*mut c_void, isize) -> bool,
}

struct Layout<'a> {
    context: *mut c_void,
    ops: &'a Operations,
    text: &'a [u8],
    styles: &'a [u8],
}

impl Layout<'_> {
    fn position(&self, byte: isize) -> f64 {
        unsafe { (self.ops.position)(self.context, byte) }
    }

    fn boundary(&self, byte: isize, direction: c_int, outside: bool) -> isize {
        unsafe { (self.ops.boundary)(self.context, byte, direction, outside) }
    }

    fn word_break(&self, start: isize, mut byte: isize, style_boundaries: bool) -> Option<isize> {
        while byte > start {
            let at = byte as usize;
            if (style_boundaries && self.styles[at - 1] != self.styles[at])
                || (self.text[at - 1] <= b' ' && self.text[at] > b' ')
            {
                return Some(byte);
            }
            byte = self.boundary(byte, -1, false);
        }
        None
    }

    fn character_break(&self, start: isize, mut byte: isize, utf8: bool) -> isize {
        if utf8 {
            // Keep accents and emoji modifiers with the base character when the
            // current row still contains another complete character.
            let after = self.boundary(byte, 1, false);
            let original = after - start;
            let remaining = unsafe { (self.ops.discard_combined)(self.context, start, original) };
            if remaining > 0 && remaining != original {
                byte = start + remaining;
            }
        }
        if byte == start {
            self.boundary(byte, 1, false)
        } else {
            byte
        }
    }

    fn wrap(&self, request: &Request) -> bool {
        let mut start = 0;
        let mut limit = request.width;
        let mut byte = 0;
        while byte < request.length {
            while byte < request.length && self.position(byte + 1) < limit {
                byte += 1;
            }
            if byte >= request.length {
                break;
            }
            let outside = if byte > 0 {
                self.boundary(byte, -1, true)
            } else {
                byte
            };
            let word = if request.mode == WRAP_CHAR {
                None
            } else {
                self.word_break(start, outside, request.mode != WRAP_WHITESPACE)
            };
            let next = word.unwrap_or_else(|| self.character_break(start, outside, request.utf8));
            if !unsafe { (self.ops.add_line_start)(self.context, next) } {
                return false;
            }
            start = next;
            limit = self.position(start) + (request.width - request.indent);
            byte = start + 1;
        }
        true
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_wrap(
    request: &Request,
    context: *mut c_void,
    ops: &Operations,
) -> bool {
    if request.length <= 0 {
        return true;
    }
    let length = request.length as usize;
    let layout = Layout {
        context,
        ops,
        text: unsafe { slice::from_raw_parts(request.text, length) },
        styles: unsafe { slice::from_raw_parts(request.styles, length) },
    };
    layout.wrap(request)
}
