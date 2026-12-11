//! Lisp lexer based on the vendored Lexilla implementation.
//! Original author Alexey Yutkin. Copyright 1998–2001 Neil Hodgson.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const KEYWORD: i32 = 3;
const KEYWORD_KW: i32 = 4;
const SYMBOL: i32 = 5;
const STRING: i32 = 6;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 9;
const SPECIAL: i32 = 11;
const MULTI_COMMENT: i32 = 12;
const CHARACTER: i32 = 29;
const MACRO: i32 = 30;
const DISPATCH: i32 = 31;

const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are an `Accessor` and the module's `WordList *` array.
unsafe fn accessor_of<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_lisp_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_lisp_lead_byte(accessor: *mut c_void, byte: u8) -> bool {
    unsafe { accessor_of(accessor) }.is_lead_byte(byte)
}

unsafe fn notex_lisp_segment(accessor: *mut c_void) -> isize {
    unsafe { accessor_of(accessor) }.get_start_segment() as isize
}

unsafe fn notex_lisp_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { accessor_of(accessor) }.style_at(position) as i8)
}

unsafe fn notex_lisp_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_lisp_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_lisp_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

unsafe fn notex_lisp_paint(accessor: *mut c_void, end: isize, style: i32) {
    let accessor = unsafe { accessor_of(accessor) };
    if end as usize > accessor.get_start_segment() {
        accessor.colour_to((end - 1) as usize, style);
    }
}

unsafe fn notex_lisp_keyword(words: *const c_void, word: *const u8, slot: usize) -> bool {
    let word = unsafe { CStr::from_ptr(word.cast()) }.to_bytes();
    unsafe { &**words.cast::<*const WordList>().add(slot) }.in_list_cstr(word)
}

struct Document(*mut c_void);

impl Document {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_lisp_byte(self.0, position) }
    }

    fn paint(&self, end: isize, style: i32) {
        unsafe { notex_lisp_paint(self.0, end, style) };
    }

    fn segment(&self) -> isize {
        unsafe { notex_lisp_segment(self.0) }
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { notex_lisp_level(self.0, line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        unsafe { notex_lisp_set_level(self.0, line, level) };
    }

    fn classify(&self, end: isize, words: *const c_void) -> i32 {
        let mut token = [0; 100];
        let mut length = 0;
        let mut numeric = true;
        for (out, position) in token[..99].iter_mut().zip(self.segment()..end) {
            *out = self.byte(position);
            numeric &= out.is_ascii_digit() || *out == b'.';
            length += 1;
        }
        if numeric {
            NUMBER
        } else if unsafe { notex_lisp_keyword(words, token.as_ptr(), 0) } {
            KEYWORD
        } else if unsafe { notex_lisp_keyword(words, token.as_ptr(), 1) } {
            KEYWORD_KW
        } else if matches!((token[0], token[length - 1]), (b'*', b'*') | (b'+', b'+')) {
            SPECIAL
        } else {
            IDENTIFIER
        }
    }

    fn paint_operator(&self, position: isize, state: i32, byte: u8, next: u8) -> i32 {
        self.paint(position, state);
        self.paint(position + 1, OPERATOR);
        if byte == b'\'' && word(next) {
            SYMBOL
        } else {
            state
        }
    }
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

fn operator(byte: u8) -> bool {
    matches!(
        byte,
        b'\'' | b'\x60' | b'(' | b')' | b'[' | b']' | b'{' | b'}'
    )
}

fn word(byte: u8) -> bool {
    byte.is_ascii() && !matches!(byte, b';' | b'"') && !operator(byte) && !space(byte)
}

fn digit_in(byte: u8, radix: Option<u32>) -> bool {
    radix.is_none_or(|radix| char::from(byte).is_digit(radix))
}

unsafe fn notex_lisp_lex(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    mut state: i32,
    words: *const c_void,
) {
    let document = Document(accessor);
    let mut radix = None;
    let mut position = start;
    while position < end {
        let byte = document.byte(position);
        let next = document.byte(position + 1);
        let line_end = byte == b'\n' || byte == b'\r' && next != b'\n';
        if unsafe { notex_lisp_lead_byte(accessor, byte) } {
            position += 2;
            continue;
        }
        match state {
            DEFAULT => {
                state = match byte {
                    b'#' => {
                        radix = None;
                        DISPATCH
                    }
                    b':' if word(next) => SYMBOL,
                    b';' => COMMENT,
                    b'"' => STRING,
                    _ if word(byte) => IDENTIFIER,
                    _ if operator(byte) => {
                        state = document.paint_operator(position, state, byte, next);
                        position += 1;
                        continue;
                    }
                    _ => DEFAULT,
                };
                if state != DEFAULT {
                    document.paint(position, DEFAULT);
                }
            }
            IDENTIFIER | SYMBOL | SPECIAL => {
                if !word(byte) || state == SPECIAL && !digit_in(byte, radix) {
                    let style = if state == IDENTIFIER {
                        document.classify(position, words)
                    } else {
                        state
                    };
                    document.paint(position, style);
                    state = DEFAULT;
                }
                if operator(byte) {
                    state = document.paint_operator(position, state, byte, next);
                }
            }
            DISPATCH if !byte.is_ascii_digit() => {
                state = if !matches!(byte, b'r' | b'R') && position - document.segment() > 1 {
                    DEFAULT
                } else {
                    match byte {
                        b'|' => MULTI_COMMENT,
                        b'o' | b'O' | b'x' | b'X' | b'b' | b'B' => {
                            radix = Some(match byte.to_ascii_lowercase() {
                                b'o' => 8,
                                b'x' => 16,
                                _ => 2,
                            });
                            MACRO
                        }
                        b'\\' => CHARACTER,
                        b':' | b'-' | b'+' => MACRO,
                        b'\'' if word(next) => SPECIAL,
                        _ if operator(byte) => {
                            document.paint_operator(position, DEFAULT, byte, next);
                            DEFAULT
                        }
                        _ => DEFAULT,
                    }
                };
            }
            MACRO => {
                state = if word(byte) && digit_in(byte, radix) {
                    SPECIAL
                } else {
                    DEFAULT
                };
            }
            CHARACTER => {
                state = if operator(byte) {
                    document.paint(position + 1, SPECIAL);
                    DEFAULT
                } else if word(byte) {
                    document.paint(position + 1, SPECIAL);
                    SPECIAL
                } else {
                    DEFAULT
                };
            }
            COMMENT if line_end => {
                document.paint(position, COMMENT);
                state = DEFAULT;
            }
            MULTI_COMMENT if (byte, next) == (b'|', b'#') => {
                position += 1;
                document.paint(position + 1, MULTI_COMMENT);
                state = DEFAULT;
            }
            STRING => match byte {
                b'\\' if matches!(next, b'"' | b'\'' | b'\\') => position += 1,
                b'"' => {
                    document.paint(position + 1, STRING);
                    state = DEFAULT;
                }
                _ => {}
            },
            _ => {}
        }
        position += 1;
    }
    document.paint(end, state);
}

unsafe fn notex_lisp_fold(accessor: *mut c_void, start: isize, end: isize) {
    let document = Document(accessor);
    let mut line = unsafe { notex_lisp_line(accessor, start) };
    let mut previous = document.level(line) & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    for position in start..end {
        let byte = document.byte(position);
        if unsafe { notex_lisp_style_at(accessor, position) } == OPERATOR {
            current += match byte {
                b'(' | b'[' | b'{' => 1,
                b')' | b']' | b'}' => -1,
                _ => 0,
            };
        }
        if byte == b'\n' || byte == b'\r' && document.byte(position + 1) != b'\n' {
            let mut level = previous;
            if !visible {
                level |= FOLD_WHITE;
            }
            if visible && current > previous {
                level |= FOLD_HEADER;
            }
            if level != document.level(line) {
                document.set_level(line, level);
            }
            line += 1;
            previous = current;
            visible = false;
        }
        if !space(byte) {
            visible = true;
        }
    }
    document.set_level(line, previous | (document.level(line) & !FOLD_MASK));
}

fn lex_lisp(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    accessor.start_at(start);
    accessor.start_segment(start);
    let first = start as isize;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_lisp_lex(accessor.cast(), first, first + length, style, words_pointer(words)) };
}

fn fold_lisp(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_lisp_fold(accessor.cast(), first, first + length) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 21, // SCLEX_LISP
    name: c"lisp",
    create: Create::Functions {
        lexer: lex_lisp,
        folder: Some(fold_lisp),
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Functions and special operators", c"Keywords"]),
};
