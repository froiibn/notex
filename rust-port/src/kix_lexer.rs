//! KiXtart lexer state machine, based on the vendored Lexilla implementation.
//! Original lexer Copyright 2004 by Manfred Becker. See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const DOUBLE_STRING: i32 = 2;
const SINGLE_STRING: i32 = 3;
const NUMBER: i32 = 4;
const VARIABLE: i32 = 5;
const MACRO: i32 = 6;
const KEYWORD: i32 = 7;
const FUNCTION: i32 = 8;
const OPERATOR: i32 = 9;
const BLOCK_COMMENT: i32 = 10;
const IDENTIFIER: i32 = 31;
const AT_LINE_END: i32 = 1;
const MORE: i32 = 2;

#[repr(C)]
struct Cursor {
    state: i32,
    previous: i32,
    current: i32,
    next: i32,
    flags: i32,
}

unsafe extern "C-unwind" {
    fn notex_kix_forward(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_kix_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_kix_words(context: *mut c_void, words: *const c_void, macro_token: bool) -> u32;
}

struct Context<'a> {
    native: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Context<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_kix_state(self.native, style, true) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_kix_forward(self.native, self.cursor, style) };
    }

    fn classify(&mut self, macro_token: bool) {
        let words = unsafe { notex_kix_words(self.native, self.words, macro_token) };
        let replacement = match (macro_token, words) {
            (true, 0) => Some(DEFAULT),
            (false, 1 | 3) => Some(KEYWORD),
            (false, 2) => Some(FUNCTION),
            _ => None,
        };
        if let Some(style) = replacement {
            unsafe { notex_kix_state(self.native, style, false) };
        }
        self.set(DEFAULT);
    }

    fn finish_token(&mut self) {
        let current = self.cursor.current;
        match self.cursor.state {
            COMMENT if self.cursor.flags & AT_LINE_END != 0 => self.set(DEFAULT),
            BLOCK_COMMENT
                if current == i32::from(b'/') && self.cursor.previous == i32::from(b'*') =>
            {
                self.advance(DEFAULT)
            }
            DOUBLE_STRING if current == i32::from(b'"') => self.advance(DEFAULT),
            SINGLE_STRING if current == i32::from(b'\'') => self.advance(DEFAULT),
            NUMBER if !digit(current) => self.set(DEFAULT),
            VARIABLE if !word(current) => self.set(DEFAULT),
            MACRO if !word(current) => self.classify(true),
            OPERATOR if !operator(current) => self.set(DEFAULT),
            IDENTIFIER if !word(current) => self.classify(false),
            _ => {}
        }
    }

    fn start_token(&mut self) {
        let current = self.cursor.current;
        let style = match u8::try_from(current).ok() {
            Some(b';') => COMMENT,
            Some(b'/') if self.cursor.next == i32::from(b'*') => BLOCK_COMMENT,
            Some(b'"') => DOUBLE_STRING,
            Some(b'\'') => SINGLE_STRING,
            Some(b'$') => VARIABLE,
            Some(b'@') => MACRO,
            Some(b'.' | b'&') if digit(self.cursor.next) => NUMBER,
            _ if digit(current) => NUMBER,
            _ if operator(current) => OPERATOR,
            _ if word(current) => IDENTIFIER,
            _ => return,
        };
        self.set(style);
    }
}

fn digit(value: i32) -> bool {
    (i32::from(b'0')..=i32::from(b'9')).contains(&value)
}

fn word(value: i32) -> bool {
    value >= 0x80
        || u8::try_from(value).is_ok_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn operator(value: i32) -> bool {
    u8::try_from(value).is_ok_and(|byte| b"+-*/&|<>=".contains(&byte))
}

/// # Safety
/// The caller provides live Lexilla objects and the cursor for the current lex request.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_kix_lex(
    native: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
) {
    let mut context = Context {
        native,
        cursor: unsafe { &mut *cursor },
        words,
    };
    while context.cursor.flags & MORE != 0 {
        context.finish_token();
        if context.cursor.state == DEFAULT {
            context.start_token();
        }
        context.advance(-1);
    }
}
