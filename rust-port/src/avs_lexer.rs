//! AviSynth lexer based on the vendored Lexilla implementation.
//! Copyright 2012 Bruno Barbieri. Based on Neil Hodgson's POV lexer.
//! See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT_BLOCK: i32 = 1;
const COMMENT_NESTED: i32 = 2;
const COMMENT_LINE: i32 = 3;
const NUMBER: i32 = 4;
const OPERATOR: i32 = 5;
const IDENTIFIER: i32 = 6;
const STRING: i32 = 7;
const TRIPLE_STRING: i32 = 8;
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
}

unsafe extern "C-unwind" {
    fn notex_avs_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_avs_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_avs_word(context: *mut c_void, words: *const c_void) -> i32;
    fn notex_avs_match_triple(context: *mut c_void) -> bool;
    fn notex_avs_set_line_state(context: *mut c_void, accessor: *mut c_void, depth: i32);
    fn notex_avs_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_avs_style_at(accessor: *mut c_void, position: isize) -> i32;
    fn notex_avs_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_avs_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_avs_set_level(accessor: *mut c_void, line: isize, level: i32);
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

fn block(state: i32) -> bool {
    matches!(state, COMMENT_BLOCK | COMMENT_NESTED)
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_avs_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_avs_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_avs_advance(self.context, self.cursor, style) };
    }

    fn finish_identifier(&mut self) {
        let style = unsafe { notex_avs_word(self.context, self.words) };
        if style != IDENTIFIER {
            self.change(style);
        }
        self.set(DEFAULT);
    }

    fn lex(&mut self, mut depth: i32) {
        while self.cursor.more {
            if self.cursor.line_end {
                let depth = if block(self.cursor.state) { depth } else { 0 };
                unsafe { notex_avs_set_line_state(self.context, self.accessor, depth) };
            }
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            match self.cursor.state {
                OPERATOR => self.set(DEFAULT),
                NUMBER if !byte.is_ascii_digit() && !matches!(byte, b'.' | b'+' | b'-') => {
                    self.set(DEFAULT);
                }
                IDENTIFIER if !word(self.cursor.current) => self.finish_identifier(),
                state @ (COMMENT_BLOCK | COMMENT_NESTED) => {
                    let (open, close) = if state == COMMENT_BLOCK {
                        (b'/', b'/')
                    } else {
                        (b'[', b']')
                    };
                    if (byte, next) == (open, b'*') {
                        depth = depth.saturating_add(1);
                        self.advance(-1);
                    } else if (byte, next) == (b'*', close) && depth > 0 {
                        depth -= 1;
                        self.advance(-1);
                        if depth == 0 {
                            self.advance(DEFAULT);
                        }
                    }
                }
                COMMENT_LINE if self.cursor.line_end => self.advance(DEFAULT),
                STRING if byte == b'"' => self.advance(DEFAULT),
                TRIPLE_STRING if unsafe { notex_avs_match_triple(self.context) } => {
                    self.advance(-1);
                    self.advance(-1);
                    self.advance(DEFAULT);
                }
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                match (byte, next) {
                    (b'0'..=b'9', _) | (b'.', b'0'..=b'9') => self.set(NUMBER),
                    (b',', b'0'..=b'9') => {
                        self.advance(-1);
                        self.set(NUMBER);
                    }
                    (b'/' | b'[', b'*') => {
                        depth = 1;
                        self.set(if byte == b'/' {
                            COMMENT_BLOCK
                        } else {
                            COMMENT_NESTED
                        });
                        self.advance(-1);
                    }
                    (b'#', _) => self.set(COMMENT_LINE),
                    (b'"', _) => self.set(if unsafe { notex_avs_match_triple(self.context) } {
                        TRIPLE_STRING
                    } else {
                        STRING
                    }),
                    _ if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(self.cursor.current as u8)) => {
                        self.set(OPERATOR);
                    }
                    (b' ' | b'\n' | b'(' | b'.' | b',', _) => {}
                    _ => self.set(IDENTIFIER),
                }
            }
            self.advance(-1);
        }
        if self.cursor.state == IDENTIFIER && !word(self.cursor.current) {
            self.finish_identifier();
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_avs_lex(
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
unsafe extern "C-unwind" fn notex_avs_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    initial_style: i32,
    fold_comment: bool,
    fold_compact: bool,
) {
    let byte_at = |position| unsafe { notex_avs_byte(accessor, position) };
    let style_at = |position| unsafe { notex_avs_style_at(accessor, position) };
    let mut line = unsafe { notex_avs_line(accessor, start) };
    let mut previous = unsafe { notex_avs_level(accessor, line) } & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    let mut prior_style = initial_style;
    for position in start..end {
        let byte = byte_at(position);
        let next = byte_at(position + 1);
        let style = style_at(position);
        let line_end = byte == b'\n' || byte == b'\r' && next != b'\n';
        if fold_comment && block(style) {
            if prior_style != style {
                current += 1;
            } else if style_at(position + 1) != style && !line_end {
                current -= 1;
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
            if level != unsafe { notex_avs_level(accessor, line) } {
                unsafe { notex_avs_set_level(accessor, line, level) };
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
    let flags = unsafe { notex_avs_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_avs_set_level(accessor, line, previous | flags) };
}
