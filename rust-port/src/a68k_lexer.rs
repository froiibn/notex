//! A68k styling based on the Lexilla lexer by Martial Demolins.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const DECIMAL: i32 = 2;
const BINARY: i32 = 3;
const HEX: i32 = 4;
const SINGLE_STRING: i32 = 5;
const OPERATOR: i32 = 6;
const INSTRUCTION: i32 = 7;
const EXTENDED_INSTRUCTION: i32 = 8;
const REGISTER: i32 = 9;
const DIRECTIVE: i32 = 10;
const MACRO_ARGUMENT: i32 = 11;
const LABEL: i32 = 12;
const DOUBLE_STRING: i32 = 13;
const IDENTIFIER: i32 = 14;
const MACRO_DECLARATION: i32 = 15;
const ALERT: i32 = 17;
const DOXYGEN: i32 = 18;

#[repr(C)]
struct Cursor {
    current: i32,
    previous: i32,
    next: i32,
    state: i32,
    line_start: bool,
    more: bool,
}

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext` and `words` the keyword list array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
        previous: context.ch_prev,
        next: context.ch_next,
        state: context.state,
        line_start: context.at_line_start,
        more: context.more(),
    }
}

unsafe fn context<'a>(context: *mut c_void) -> &'a mut StyleContext {
    unsafe { &mut *context.cast::<StyleContext>() }
}

unsafe fn notex_a68k_advance(native: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { context(native) };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_a68k_state(native: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool) {
    let context = unsafe { context(native) };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_a68k_token(native: *mut c_void, buffer: *mut u8, length: usize, lower: bool) {
    let context = unsafe { context(native) };
    if lower {
        unsafe { context.get_current_lowered_into(buffer, length) };
    } else {
        unsafe { context.get_current_into(buffer, length) };
    }
}

unsafe fn notex_a68k_word(words: *const c_void, index: i32, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &**words.cast::<*const WordList>().offset(index as isize) }.in_list_cstr(token)
}

fn lex_a68k(start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Accessor) {
    let size = accessor.length() as usize;
    if start > size || length < 0 || length as usize > size - start {
        return;
    }
    let accessor: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, initial, accessor) };
    let mut cursor = snapshot(&context);
    unsafe { notex_a68k_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

pub static MODULE: LexerModule = LexerModule {
    language: 100, // SCLEX_A68K
    name: c"a68k",
    create: Create::Functions { lexer: lex_a68k, folder: None, classes: &[] },
    word_list_descriptions: Some(&[
        c"CPU instructions",
        c"Registers",
        c"Directives",
        c"Extended instructions",
        c"Comment special words",
        c"Doxygen keywords",
    ]),
};

fn byte(character: i32) -> u8 {
    u8::try_from(character).unwrap_or_default()
}

fn identifier_start(ch: u8) -> bool {
    ch.is_ascii_alphabetic() || matches!(ch, b'_' | b'\\')
}

fn identifier_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, b'_' | b'@' | b':' | b'.')
}

fn continues(state: i32, ch: u8) -> bool {
    match state {
        DECIMAL | MACRO_ARGUMENT => ch.is_ascii_digit(),
        BINARY => matches!(ch, b'0' | b'1'),
        HEX => ch.is_ascii_hexdigit(),
        SINGLE_STRING => ch != b'\'',
        DOUBLE_STRING => ch != b'"',
        MACRO_DECLARATION | IDENTIFIER | LABEL => identifier_char(ch),
        DOXYGEN => ch.is_ascii_alphabetic() || matches!(ch, b'$' | b'[' | b']' | b'{' | b'}'),
        ALERT => ch.is_ascii_alphabetic(),
        COMMENT => !ch.is_ascii_alphabetic() && ch != b'\\',
        _ => false,
    }
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Lexer<'_> {
    fn set(&mut self, state: i32) {
        unsafe { notex_a68k_state(self.context, self.cursor, state, true) };
    }

    fn change(&mut self, state: i32) {
        unsafe { notex_a68k_state(self.context, self.cursor, state, false) };
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_a68k_advance(self.context, self.cursor, style) };
    }

    fn token(&self, lower: bool) -> [u8; 100] {
        let mut token = [0; 100];
        unsafe { notex_a68k_token(self.context, token.as_mut_ptr(), token.len(), lower) };
        token
    }

    fn in_list(&self, index: i32, token: &[u8; 100]) -> bool {
        unsafe { notex_a68k_word(self.words, index, token.as_ptr()) }
    }

    fn start(&mut self) {
        let ch = byte(self.cursor.current);
        let next = byte(self.cursor.next);
        if self.cursor.line_start && ch == b'\\' && identifier_start(next) {
            self.set(LABEL);
        }
        if self.cursor.line_start && ch == b'\\' && next == b'\\' {
            self.advance(-1);
            self.advance(-1);
            if self.cursor.current == i32::from(b'@') && identifier_start(byte(self.cursor.next)) {
                self.change(LABEL);
                self.set(LABEL);
            }
        }

        let ch = byte(self.cursor.current);
        let next = byte(self.cursor.next);
        let style = match ch {
            _ if self.cursor.line_start && identifier_start(ch) => MACRO_DECLARATION,
            b';' => COMMENT,
            b'0'..=b'9' => DECIMAL,
            b'%' => BINARY,
            b'$' => HEX,
            b'\'' => SINGLE_STRING,
            b'"' => DOUBLE_STRING,
            b'\\' if next.is_ascii_digit() => MACRO_ARGUMENT,
            _ if identifier_start(ch) => IDENTIFIER,
            b'+' | b'-' | b'*' | b'/' | b'#' | b'(' | b')' | b'~' | b'&' | b'|' | b',' => OPERATOR,
            b'<' | b'>' if ch == next => {
                self.set(OPERATOR);
                self.advance(OPERATOR);
                return;
            }
            _ => return,
        };
        self.set(style);
    }

    fn step(&mut self) {
        if self.cursor.line_start {
            self.set(DEFAULT);
        }
        let ch = byte(self.cursor.current);
        let state = self.cursor.state;
        if continues(state, ch) {
            return;
        }
        match state {
            DEFAULT => {}
            SINGLE_STRING | DOUBLE_STRING => self.advance(-1),
            MACRO_DECLARATION if self.cursor.previous == i32::from(b':') => self.change(LABEL),
            DOXYGEN | ALERT => {
                let index = if state == DOXYGEN { 5 } else { 4 };
                if !self.in_list(index, &self.token(false)) {
                    self.change(COMMENT);
                }
                let style = if state == ALERT && ch == b'\\' {
                    DOXYGEN
                } else {
                    COMMENT
                };
                self.set(style);
                return;
            }
            COMMENT => {
                self.set(if ch == b'\\' { DOXYGEN } else { ALERT });
                return;
            }
            IDENTIFIER => {
                let token = self.token(true);
                for (index, style) in [
                    (0, INSTRUCTION),
                    (3, EXTENDED_INSTRUCTION),
                    (1, REGISTER),
                    (2, DIRECTIVE),
                ] {
                    if self.in_list(index, &token) {
                        self.change(style);
                        break;
                    }
                }
            }
            _ => {}
        }
        if state != DEFAULT {
            self.set(DEFAULT);
        }
        self.start();
    }
}

unsafe fn notex_a68k_lex(
    context: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
) {
    let mut lexer = Lexer {
        context,
        cursor,
        words,
    };
    while lexer.cursor.more {
        lexer.step();
        lexer.advance(-1);
    }
}
