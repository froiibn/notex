//! Gui4Cli lexer based on the vendored Lexilla implementation.
//! Original author d. Keletsekis. Copyright 1998–2002 Neil Hodgson.
//! See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT_LINE: i32 = 1;
const COMMENT_BLOCK: i32 = 2;
const GLOBAL: i32 = 3;
const EVENT: i32 = 4;
const STRING: i32 = 8;
const OPERATOR: i32 = 9;
const FOLD_BASE: i32 = 0x0400;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_gui4cli_advance(context: *mut c_void, cursor: *mut Cursor);
    fn notex_gui4cli_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_gui4cli_paint(context: *mut c_void, accessor: *mut c_void, offset: isize, style: i32);
    fn notex_gui4cli_word(token: *const u8, words: *const c_void) -> i32;
    fn notex_gui4cli_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_gui4cli_style_at(accessor: *mut c_void, position: isize) -> i32;
    fn notex_gui4cli_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_gui4cli_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_gui4cli_set_level(accessor: *mut c_void, line: isize, level: i32);
}

struct Lexer<'a> {
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

fn word_start(ch: i32) -> bool {
    u8::try_from(ch)
        .is_ok_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'\\'))
}

fn whitespace(ch: i32) -> bool {
    matches!(ch, 9 | 10 | 13 | 32)
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_gui4cli_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_gui4cli_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self) {
        unsafe { notex_gui4cli_advance(self.context, self.cursor) };
    }

    fn paint(&self, offset: isize, style: i32) {
        unsafe { notex_gui4cli_paint(self.context, self.accessor, offset, style) };
    }

    fn first_word(&mut self) {
        while self.cursor.more && whitespace(self.cursor.current) {
            self.advance();
        }
        self.paint(-1, self.cursor.state);
        if !word_start(self.cursor.current) {
            return;
        }
        let mut token = [0; 500];
        for byte in &mut token[..499] {
            let ch = self.cursor.current;
            if !self.cursor.more
                || whitespace(ch)
                || u8::try_from(ch).is_ok_and(|byte| b"*/-+()=%[]<>,;:".contains(&byte))
            {
                break;
            }
            *byte = (ch as u8).to_ascii_uppercase();
            self.advance();
        }
        let style = unsafe { notex_gui4cli_word(token.as_ptr(), self.words) };
        self.change(style);
        self.paint(-1, style);
        if style != DEFAULT {
            self.change(DEFAULT);
        }
    }

    fn lex(&mut self) {
        let mut quote = 0;
        if self.cursor.state != COMMENT_BLOCK {
            self.first_word();
        }
        while self.cursor.more {
            let ch = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            let state = self.cursor.state;
            let normal = !matches!(state, COMMENT_BLOCK | COMMENT_LINE | STRING);
            match ch {
                b'/' if !matches!(state, COMMENT_BLOCK | STRING) => {
                    if matches!(next, b'/' | b'*') {
                        self.set(if next == b'/' {
                            COMMENT_LINE
                        } else {
                            COMMENT_BLOCK
                        });
                        self.advance();
                    }
                    self.paint(0, self.cursor.state);
                }
                b'*' if state != STRING => {
                    if state == COMMENT_BLOCK && next == b'/' {
                        self.advance();
                        self.paint(0, state);
                        self.change(DEFAULT);
                    } else {
                        self.paint(0, state);
                    }
                }
                b'\'' | b'"' if !matches!(state, COMMENT_BLOCK | COMMENT_LINE) => {
                    if state == STRING {
                        if ch == quote {
                            self.paint(0, state);
                            self.change(DEFAULT);
                            quote = 0;
                        }
                    } else {
                        self.paint(-1, state);
                        self.change(STRING);
                        quote = ch;
                    }
                }
                b';' if normal => {
                    self.paint(-1, state);
                    self.paint(0, OPERATOR);
                    self.change(DEFAULT);
                    self.advance();
                    self.first_word();
                    continue;
                }
                b'+' | b'-' | b'=' | b'!' | b'<' | b'>' | b'&' | b'|' | b'$' if normal => {
                    self.paint(-1, state);
                    self.paint(0, OPERATOR);
                    self.change(DEFAULT);
                }
                b'\\' if !matches!(state, COMMENT_BLOCK | COMMENT_LINE) => {
                    self.paint(-1, state);
                    self.advance();
                    self.paint(0, OPERATOR);
                    self.change(state);
                }
                b'\n' | b'\r' => {
                    if state == COMMENT_LINE {
                        self.paint(0, state);
                        self.change(DEFAULT);
                    } else if state != COMMENT_BLOCK {
                        self.first_word();
                        continue;
                    }
                }
                _ => {}
            }
            self.advance();
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_gui4cli_lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
) {
    Lexer {
        context,
        accessor,
        cursor: unsafe { &mut *cursor },
        words,
    }
    .lex();
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_gui4cli_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    compact: bool,
) {
    let byte_at = |position| unsafe { notex_gui4cli_byte(accessor, position) };
    let mut line = unsafe { notex_gui4cli_line(accessor, start) };
    let mut visible = false;
    let mut header = false;
    for position in start..end {
        let byte = byte_at(position);
        header |= matches!(
            unsafe { notex_gui4cli_style_at(accessor, position) },
            EVENT | GLOBAL
        );
        if byte == b'\n' || byte == b'\r' && byte_at(position + 1) != b'\n' {
            let mut level = if header {
                FOLD_BASE | FOLD_HEADER
            } else {
                FOLD_BASE + 1
            };
            if !visible && compact {
                level |= FOLD_WHITE;
            }
            if level != unsafe { notex_gui4cli_level(accessor, line) } {
                unsafe { notex_gui4cli_set_level(accessor, line, level) };
            }
            line += 1;
            visible = false;
            header = false;
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
    }
    let level = if header { FOLD_BASE } else { FOLD_BASE + 1 };
    let flags = unsafe { notex_gui4cli_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_gui4cli_set_level(accessor, line, level | flags) };
}
