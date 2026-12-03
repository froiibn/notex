//! DMIS lexer based on the vendored Lexilla implementation.
//! Copyright 1998–2005 Neil Hodgson and 2013–2014 Andreas Tscharner.
//! See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const STRING: i32 = 2;
const NUMBER: i32 = 3;
const KEYWORD: i32 = 4;
const LABEL: i32 = 9;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_end: bool,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_dmis_advance(context: *mut c_void, cursor: *mut Cursor);
    fn notex_dmis_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_dmis_word(context: *mut c_void, words: *const c_void, if_line: *mut bool) -> i32;
    fn notex_dmis_fold_delta(words: *const c_void, token: *const u8) -> i32;
    fn notex_dmis_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_dmis_style_at(accessor: *mut c_void, position: isize) -> i32;
    fn notex_dmis_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_dmis_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_dmis_set_level(accessor: *mut c_void, line: isize, level: i32);
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_dmis_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_dmis_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self) {
        unsafe { notex_dmis_advance(self.context, self.cursor) };
    }

    fn lex(&mut self) {
        let mut if_line = false;
        while self.cursor.more {
            if self.cursor.line_end {
                if_line = false;
            }
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            match self.cursor.state {
                DEFAULT => match (byte, next) {
                    (b'$', b'$') => {
                        self.set(COMMENT);
                        self.advance();
                    }
                    (b'\'', _) => self.set(STRING),
                    (b'0'..=b'9', _) | (b'+' | b'-', b'0'..=b'9') => self.set(NUMBER),
                    (b'(', _) if !if_line => self.set(LABEL),
                    _ if self.cursor.current >= 0x80
                        || byte.is_ascii_alphabetic()
                        || byte == b'-' =>
                    {
                        self.set(KEYWORD);
                    }
                    _ => {}
                },
                COMMENT if self.cursor.line_end => self.set(DEFAULT),
                STRING if byte == b'\'' => self.set(DEFAULT),
                NUMBER if !byte.is_ascii_digit() && !b".-+eE".contains(&byte) => self.set(DEFAULT),
                KEYWORD if !byte.is_ascii_alphabetic() => {
                    let style =
                        unsafe { notex_dmis_word(self.context, self.words, &raw mut if_line) };
                    if style != KEYWORD {
                        self.change(style);
                    }
                    self.set(if byte == b'(' && !if_line {
                        LABEL
                    } else {
                        DEFAULT
                    });
                }
                LABEL if byte == b')' => self.set(DEFAULT),
                _ => {}
            }
            self.advance();
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_dmis_lex(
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
unsafe extern "C-unwind" fn notex_dmis_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    words: *const c_void,
) {
    let byte_at = |position| unsafe { notex_dmis_byte(accessor, position) };
    let mut line = unsafe { notex_dmis_line(accessor, start) };
    let mut previous = unsafe { notex_dmis_level(accessor, line) } & FOLD_MASK;
    let mut current = previous;
    let mut token = [0; 100];
    let mut length = 0;
    for position in start..end {
        let byte = byte_at(position);
        if byte.is_ascii_alphabetic() {
            if length < token.len() - 1 {
                token[length] = byte.to_ascii_uppercase();
                length += 1;
            }
        } else if length != 0 {
            let style = unsafe { notex_dmis_style_at(accessor, position) };
            if !matches!(style, COMMENT | STRING) {
                token[length] = 0;
                current += unsafe { notex_dmis_fold_delta(words, token.as_ptr()) };
            }
            length = 0;
        }
        if byte == b'\n' || byte == b'\r' && byte_at(position + 1) != b'\n' || position == end - 1 {
            let mut level = previous;
            if current > previous {
                level |= FOLD_HEADER;
            }
            if level != unsafe { notex_dmis_level(accessor, line) } {
                unsafe { notex_dmis_set_level(accessor, line, level) };
            }
            line += 1;
            previous = current;
        }
    }
}
