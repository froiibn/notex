//! Maxima lexer based on the vendored Lexilla implementation.
//! Original copyright 2018 by Gunter Königsmann, based on the Lisp lexer by
//! Alexey Yutkin and Neil Hodgson. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule},
};
use std::ffi::c_void;

const OPERATOR: i32 = 0;
const COMMAND_END: i32 = 1;
const COMMENT: i32 = 2;
const NUMBER: i32 = 3;
const STRING: i32 = 4;
const COMMAND: i32 = 5;
const VARIABLE: i32 = 6;
const UNKNOWN: i32 = 7;

// The native adapter's callbacks over the Rust lexer runtime; `accessor` is an
// `Accessor`.
unsafe fn notex_maxima_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { &mut *accessor.cast::<Accessor>() }.safe_get_char_at(position, b' ')
}

unsafe fn notex_maxima_lead(accessor: *mut c_void, byte: u8) -> bool {
    unsafe { &*accessor.cast::<Accessor>() }.is_lead_byte(byte)
}

unsafe fn notex_maxima_style(accessor: *mut c_void, end: isize, style: i32) {
    let accessor = unsafe { &mut *accessor.cast::<Accessor>() };
    // The token loop can finish just beyond its last byte. The document has
    // no style storage beyond its text, even when a partial span allows it.
    let last = end.min(accessor.length() - 1);
    if last >= 0 && last as usize >= accessor.get_start_segment() {
        accessor.colour_to(last as usize, style);
    }
}

fn lex_maxima(start: usize, length: isize, style: i32, _: Keywords, accessor: &mut Accessor) {
    let size = accessor.length() as usize;
    if start > size || length < 0 || length as usize > size - start {
        return;
    }
    accessor.start_at(start);
    accessor.start_segment(start);
    let accessor: *mut Accessor = accessor;
    unsafe { notex_maxima_lex(accessor.cast(), start as isize, start as isize + length, style) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 123, // SCLEX_MAXIMA
    name: c"maxima",
    create: Create::Functions { lexer: lex_maxima, folder: None, classes: &[] },
    word_list_descriptions: None,
};

struct Lexer {
    accessor: *mut c_void,
    limit: isize,
}

impl Lexer {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_maxima_byte(self.accessor, position) }
    }

    fn style(&self, end: isize, style: i32) {
        unsafe { notex_maxima_style(self.accessor, end, style) };
    }

    fn lex(&self, mut position: isize, previous: i32) {
        if previous == COMMENT {
            while position > 0 && !(self.byte(position) == b'/' && self.byte(position + 1) == b'*')
            {
                position -= 1;
            }
        }
        while position < self.limit {
            let byte = self.byte(position);
            let next = self.byte(position + 1);
            if unsafe { notex_maxima_lead(self.accessor, byte) } {
                position += 1;
                continue;
            }
            let (end, style) = match (byte, next) {
                (b'/', b'*') => (self.comment(position), COMMENT),
                (byte, _) if operator(byte) => (position, OPERATOR),
                (b'$' | b';', _) => (position, COMMAND_END),
                (byte, next) if byte.is_ascii_digit() => (self.number(position, next), NUMBER),
                (b'"', next) => (self.string(position, next), STRING),
                (byte, next) if !byte.is_ascii() || byte.is_ascii_alphabetic() || byte == b'_' => {
                    self.word(position, byte, next)
                }
                _ => (position - 1, UNKNOWN),
            };
            self.style(end, style);
            position = position.max(end) + 1;
        }
    }

    fn comment(&self, position: isize) -> isize {
        let mut position = position + 2;
        while position < self.limit {
            if self.byte(position) == b'*' && self.byte(position + 1) == b'/' {
                position += 2;
                break;
            }
            position += 1;
        }
        position.min(self.limit) - 1
    }

    fn number(&self, position: isize, mut next: u8) -> isize {
        let mut position = position + 1;
        while position < self.limit {
            let current = next;
            next = self.byte(position + 1);
            if matches!(current, b'e' | b'b' | b'g' | b'f') && matches!(next, b'+' | b'-') {
                position += 1;
                next = self.byte(position + 1);
            } else if current != b'.' && !current.is_ascii_alphanumeric() {
                return position - 1;
            }
            position += 1;
        }
        position
    }

    fn string(&self, position: isize, mut next: u8) -> isize {
        let mut position = position + 1;
        while position < self.limit {
            let current = next;
            next = self.byte(position + 1);
            match current {
                b'\\' => position += 1,
                b'"' => break,
                _ => {}
            }
            position += 1;
        }
        position
    }

    fn word(&self, position: isize, first: u8, mut next: u8) -> (isize, i32) {
        let mut position = position + 1;
        let mut word = [0; 99];
        let mut length = 1;
        word[0] = first;
        while position < self.limit {
            let current = next;
            next = self.byte(position + 1);
            if current == b'\\' {
                for _ in 0..2 {
                    if let Some(slot) = word.get_mut(length) {
                        *slot = current;
                        length += 1;
                    }
                }
                position += 1;
            } else if current.is_ascii() && !current.is_ascii_alphanumeric() && current != b'_' {
                position -= 1;
                break;
            } else if let Some(slot) = word.get_mut(length) {
                *slot = current;
                length += 1;
            }
            position += 1;
        }
        let keyword = matches!(
            &word[..length],
            b"if" | b"then" | b"else" | b"thru" | b"for" | b"while" | b"do"
        );
        let command = keyword
            || (position + 1..self.limit)
                .map(|offset| self.byte(offset))
                .find(|byte| !matches!(byte, b' ' | b'\t'..=b'\r'))
                == Some(b'(');
        (position, if command { COMMAND } else { VARIABLE })
    }
}

fn operator(byte: u8) -> bool {
    matches!(
        byte,
        b'\''
            | b'`'
            | b'('
            | b')'
            | b'['
            | b']'
            | b'{'
            | b'}'
            | b'!'
            | b'*'
            | b'/'
            | b'^'
            | b','
            | b':'
            | b'+'
            | b'-'
    )
}

// `lex_maxima` owns and validates the Accessor and the input span.
unsafe fn notex_maxima_lex(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    style: i32,
) {
    Lexer {
        accessor,
        limit: end,
    }
    .lex(start, style);
}
