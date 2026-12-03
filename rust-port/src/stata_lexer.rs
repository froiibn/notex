//! Stata lexer based on the vendored Lexilla implementation.
//! Original author Luke Rasmussen. See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const COMMENT_BLOCK: i32 = 3;
const NUMBER: i32 = 4;
const OPERATOR: i32 = 5;
const IDENTIFIER: i32 = 6;
const STRING: i32 = 7;
const FOLD_BASE: i32 = 0x0400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
const REFERENCE_FOLD_OPERATOR: i32 = 8;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_start: bool,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_stata_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_stata_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_stata_word(context: *mut c_void, words: *const c_void) -> i32;
    fn notex_stata_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_stata_style_at(accessor: *mut c_void, position: isize) -> i32;
    fn notex_stata_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_stata_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_stata_set_level(accessor: *mut c_void, line: isize, level: i32);
}

fn word_start(character: i32) -> bool {
    character >= 0x80
        || u8::try_from(character).is_ok_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
}

fn word(character: i32) -> bool {
    word_start(character)
        || u8::try_from(character).is_ok_and(|byte| byte.is_ascii_digit() || byte == b'.')
}

fn operator(byte: u8) -> bool {
    b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&byte)
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_stata_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_stata_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
        let mut line_has_code = false;
        while self.cursor.more {
            if self.cursor.line_start {
                line_has_code = false;
            }
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            match self.cursor.state {
                OPERATOR => self.set(DEFAULT),
                NUMBER if !word(self.cursor.current) => self.set(DEFAULT),
                IDENTIFIER if !word(self.cursor.current) || byte == b'.' => {
                    let style = unsafe { notex_stata_word(self.context, self.words) };
                    if style != IDENTIFIER {
                        unsafe { notex_stata_state(self.context, style, false) };
                    }
                    self.set(DEFAULT);
                }
                COMMENT_BLOCK if (byte, next) == (b'*', b'/') => {
                    self.advance(-1);
                    self.advance(DEFAULT);
                }
                COMMENT | COMMENT_LINE if self.cursor.line_start => self.set(DEFAULT),
                STRING if byte == b'\\' && matches!(next, b'$' | b'\x60' | b'\\') => {
                    self.advance(-1);
                }
                STRING if byte == b'"' => self.advance(DEFAULT),
                _ => {}
            }

            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                match (byte, next) {
                    (b'0'..=b'9', _) => {
                        line_has_code = true;
                        self.set(NUMBER);
                    }
                    (b'.', b'0'..=b'9') => {
                        line_has_code = true;
                        self.set(NUMBER);
                    }
                    _ if word_start(self.cursor.current) => {
                        line_has_code = true;
                        self.set(IDENTIFIER);
                    }
                    (b'*', _) if !line_has_code => self.set(COMMENT),
                    (b'/', b'*') => {
                        self.set(COMMENT_BLOCK);
                        self.advance(-1);
                    }
                    (b'/', b'/') => self.set(COMMENT_LINE),
                    (b'"', _) => {
                        line_has_code = true;
                        self.set(STRING);
                    }
                    _ if operator(byte) => {
                        line_has_code = true;
                        self.set(OPERATOR);
                    }
                    _ => {}
                }
            }
            self.advance(-1);
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_stata_lex(
    context: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
) {
    Lexer {
        context,
        cursor: unsafe { &mut *cursor },
        words,
    }
    .lex();
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_stata_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    compact: bool,
    at_else: bool,
) {
    let byte_at = |position| unsafe { notex_stata_byte(accessor, position) };
    let mut line = unsafe { notex_stata_line(accessor, start) };
    let mut current = if line > 0 {
        (unsafe { notex_stata_level(accessor, line - 1) }) >> 16
    } else {
        FOLD_BASE
    };
    let mut minimum = current;
    let mut next = current;
    let mut visible = false;
    for position in start..end {
        let byte = byte_at(position);
        // The original Stata folder compares against the R operator style.
        if unsafe { notex_stata_style_at(accessor, position) } == REFERENCE_FOLD_OPERATOR {
            match byte {
                b'{' => {
                    minimum = minimum.min(next);
                    next += 1;
                }
                b'}' => next -= 1,
                _ => {}
            }
        }
        if byte == b'\n' || byte == b'\r' && byte_at(position + 1) != b'\n' {
            let used = if at_else { minimum } else { current };
            let mut level = used | (next << 16);
            if !visible && compact {
                level |= FOLD_WHITE;
            }
            if used < next {
                level |= FOLD_HEADER;
            }
            if level != unsafe { notex_stata_level(accessor, line) } {
                unsafe { notex_stata_set_level(accessor, line, level) };
            }
            line += 1;
            current = next;
            minimum = current;
            visible = false;
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
    }
}
