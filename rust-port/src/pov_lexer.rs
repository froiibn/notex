//! POV-Ray SDL lexer based on the vendored Lexilla implementation.
//! Original author Philippe Lhoste. Copyright 1998–2005 Neil Hodgson.
//! See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const NUMBER: i32 = 3;
const OPERATOR: i32 = 4;
const IDENTIFIER: i32 = 5;
const STRING: i32 = 6;
const STRING_EOL: i32 = 7;
const DIRECTIVE: i32 = 8;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_end: bool,
    more: bool,
    line_start: bool,
}

unsafe extern "C-unwind" {
    fn notex_pov_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_pov_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_pov_word(context: *mut c_void, words: *const c_void, state: i32) -> i32;
    fn notex_pov_set_line_state(context: *mut c_void, accessor: *mut c_void, depth: i32);
    fn notex_pov_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_pov_style_at(accessor: *mut c_void, position: isize) -> i32;
    fn notex_pov_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_pov_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_pov_set_level(accessor: *mut c_void, line: isize, level: i32);
}

struct Lexer<'a> {
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

fn word(ch: i32) -> bool {
    u8::try_from(ch).is_ok_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_pov_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_pov_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_pov_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self, mut depth: i32) {
        let mut string_length = 0;
        while self.cursor.more {
            if self.cursor.line_end {
                let depth = if self.cursor.state == COMMENT {
                    depth
                } else {
                    0
                };
                unsafe { notex_pov_set_line_state(self.context, self.accessor, depth) };
            }
            if self.cursor.line_start && self.cursor.state == STRING {
                self.set(STRING);
            }
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            match self.cursor.state {
                OPERATOR => self.set(DEFAULT),
                NUMBER
                    if !byte.is_ascii_digit()
                        && !matches!(byte, b'.' | b'+' | b'-' | b'e' | b'E') =>
                {
                    self.set(DEFAULT);
                }
                state @ (IDENTIFIER | DIRECTIVE) if !word(self.cursor.current) => {
                    let style = unsafe { notex_pov_word(self.context, self.words, state) };
                    if style != state {
                        self.change(style);
                    }
                    self.set(DEFAULT);
                }
                COMMENT => {
                    if (byte, next) == (b'/', b'*') {
                        depth = depth.saturating_add(1);
                        self.advance(-1);
                    } else if (byte, next) == (b'*', b'/') && depth > 0 {
                        depth -= 1;
                        self.advance(-1);
                        if depth == 0 {
                            self.advance(DEFAULT);
                        }
                    }
                }
                COMMENT_LINE if self.cursor.line_end => self.advance(DEFAULT),
                STRING => {
                    match byte {
                        b'\\' => {
                            string_length += 1;
                            let escape = self.cursor.next as u8;
                            if escape == 0 || b"abfnrtuv0'\"".contains(&escape) {
                                self.advance(-1);
                            }
                        }
                        b'"' => self.advance(DEFAULT),
                        _ if self.cursor.line_end => {
                            self.change(STRING_EOL);
                            self.advance(DEFAULT);
                        }
                        _ => string_length += 1,
                    }
                    if string_length > 256 {
                        self.set(STRING_EOL);
                    }
                }
                STRING_EOL => match byte {
                    b'\\' if matches!(next, b'"' | b'\\') => self.advance(-1),
                    b'\\' => {}
                    b'"' => self.advance(DEFAULT),
                    _ if self.cursor.line_end => self.advance(DEFAULT),
                    _ => {}
                },
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                match (byte, next) {
                    (b'0'..=b'9', _) | (b'.', b'0'..=b'9') => self.set(NUMBER),
                    _ if byte.is_ascii_alphabetic() => self.set(IDENTIFIER),
                    (b'/', b'*') => {
                        depth = 1;
                        self.set(COMMENT);
                        self.advance(-1);
                    }
                    (b'/', b'/') => self.set(COMMENT_LINE),
                    (b'"', _) => {
                        self.set(STRING);
                        string_length = 0;
                    }
                    (b'#', _) => {
                        self.set(DIRECTIVE);
                        self.advance(-1);
                        while self.cursor.more && matches!(self.cursor.current, 9 | 32) {
                            self.advance(-1);
                        }
                        if self.cursor.line_end {
                            self.set(DEFAULT);
                        }
                    }
                    _ if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(self.cursor.current as u8)) => {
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
unsafe extern "C-unwind" fn notex_pov_lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
    depth: i32,
) {
    Lexer {
        context,
        accessor,
        cursor: unsafe { &mut *cursor },
        words,
    }
    .lex(depth);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_pov_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    initial_style: i32,
    fold_comment: bool,
    fold_directive: bool,
    fold_compact: bool,
) {
    let byte_at = |position| unsafe { notex_pov_byte(accessor, position) };
    let style_at = |position| unsafe { notex_pov_style_at(accessor, position) };
    let mut line = unsafe { notex_pov_line(accessor, start) };
    let mut previous = unsafe { notex_pov_level(accessor, line) } & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    let mut prior_style = initial_style;
    for position in start..end {
        let byte = byte_at(position);
        let next = byte_at(position + 1);
        let style = style_at(position);
        let line_end = byte == b'\n' || byte == b'\r' && next != b'\n';
        if fold_comment && style == COMMENT {
            if prior_style != style {
                current += 1;
            } else if style_at(position + 1) != style && !line_end {
                current -= 1;
            }
        }
        if fold_comment && style == COMMENT_LINE && (byte, next) == (b'/', b'/') {
            match byte_at(position + 2) {
                b'{' => current += 1,
                b'}' => current -= 1,
                _ => {}
            }
        }
        if fold_directive && style == DIRECTIVE && byte == b'#' {
            // The original scans to the directive word without changing a fold level.
            let mut next = position + 1;
            while next < end && matches!(byte_at(next), b' ' | b'\t') {
                next += 1;
            }
        }
        if style == OPERATOR {
            match byte {
                b'{' => current += 1,
                b'}' => current -= 1,
                _ => {}
            }
        }
        if line_end {
            let mut level = previous;
            if !visible && fold_compact {
                level |= FOLD_WHITE;
            }
            if current > previous && visible {
                level |= FOLD_HEADER;
            }
            if level != unsafe { notex_pov_level(accessor, line) } {
                unsafe { notex_pov_set_level(accessor, line, level) };
            }
            line += 1;
            previous = current;
            visible = false;
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
        prior_style = style;
    }
    let flags = unsafe { notex_pov_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_pov_set_level(accessor, line, previous | flags) };
}
