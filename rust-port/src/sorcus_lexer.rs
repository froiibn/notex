//! SORCUS installation-file lexer based on the vendored Lexilla implementation.
//! Original by Eugen Bitter and Christoph Baumann at SORCUS Computer, based
//! on the ASM lexer by The Black Horus. See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 3;
const STRING: i32 = 4;
const STRING_EOL: i32 = 5;
const IDENTIFIER: i32 = 6;
const OPERATOR: i32 = 7;
const NUMBER: i32 = 8;

#[repr(C)]
struct Cursor {
    state: i32,
    previous: i32,
    current: i32,
    line_start: bool,
    line_end: bool,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_sorcus_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_sorcus_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_sorcus_word(context: *mut c_void, words: *const c_void) -> i32;
}

struct Context<'a> {
    native: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Context<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_sorcus_state(self.native, style, true) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_sorcus_advance(self.native, self.cursor, style) };
    }

    fn identifier(&self) -> bool {
        u8::try_from(self.cursor.current).is_ok_and(|ch| {
            ch.is_ascii_alphabetic()
                || ch == b'_'
                || ch.is_ascii_digit() && self.cursor.previous == i32::from(b'M')
        })
    }

    fn number(&self) -> bool {
        u8::try_from(self.cursor.current).is_ok_and(|ch| ch.is_ascii_digit())
            && self.cursor.previous != i32::from(b'M')
    }

    fn lex(&mut self) {
        while self.cursor.more {
            if self.cursor.line_start && self.cursor.state == STRING {
                self.set(STRING);
            }
            match self.cursor.state {
                OPERATOR if self.cursor.current != i32::from(b'=') => self.set(DEFAULT),
                NUMBER if !self.number() => self.set(DEFAULT),
                IDENTIFIER if !self.identifier() => {
                    let style = unsafe { notex_sorcus_word(self.native, self.words) };
                    unsafe { notex_sorcus_state(self.native, style, false) };
                    self.set(DEFAULT);
                }
                COMMENT if self.cursor.line_end => self.set(DEFAULT),
                STRING if self.cursor.current == i32::from(b'"') => self.advance(DEFAULT),
                STRING if self.cursor.line_end => {
                    unsafe { notex_sorcus_state(self.native, STRING_EOL, false) };
                    self.advance(DEFAULT);
                }
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let style = match u8::try_from(self.cursor.current).ok() {
                    Some(b';' | b'\'') => COMMENT,
                    _ if self.identifier() => IDENTIFIER,
                    Some(b'"') => STRING,
                    Some(b'=') => OPERATOR,
                    _ if self.number() => NUMBER,
                    _ => DEFAULT,
                };
                if style != DEFAULT {
                    self.set(style);
                }
            }
            self.advance(-1);
        }
    }
}

// The adapter owns the StyleContext, its cursor snapshot and live word lists.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_sorcus_lex(
    native: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
) {
    Context {
        native,
        cursor: unsafe { &mut *cursor },
        words,
    }
    .lex();
}
