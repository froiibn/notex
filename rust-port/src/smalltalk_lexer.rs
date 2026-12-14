// Port of the Smalltalk lexer written by Sergey Philippov for Lexilla.
// Copyright 1998-2002 by Neil Hodgson. See ../../lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{c_int, c_void};

const DEFAULT: c_int = 0;
const STRING: c_int = 1;
const NUMBER: c_int = 2;
const COMMENT: c_int = 3;
const SYMBOL: c_int = 4;
const BINARY: c_int = 5;
const BOOL: c_int = 6;
const SELF: c_int = 7;
const SUPER: c_int = 8;
const NIL: c_int = 9;
const GLOBAL: c_int = 10;
const RETURN: c_int = 11;
const SPECIAL: c_int = 12;
const KEYWORD_SEND: c_int = 13;
const ASSIGN: c_int = 14;
const CHARACTER: c_int = 15;
const SPECIAL_SELECTOR: c_int = 16;

#[repr(C)]
pub struct SmalltalkCursor {
    current: c_int,
    next: c_int,
    more: c_int,
}

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a `StyleContext` and a `WordList`.
fn cursor_of(context: &StyleContext) -> SmalltalkCursor {
    SmalltalkCursor {
        current: context.ch,
        next: context.ch_next,
        more: c_int::from(context.more()),
    }
}

unsafe fn notex_smalltalk_forward(context: *mut c_void, cursor: *mut SmalltalkCursor) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    context.forward();
    unsafe { *cursor = cursor_of(context) };
}

unsafe fn notex_smalltalk_state(context: *mut c_void, style: c_int, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_smalltalk_relative(context: *mut c_void, offset: isize) -> c_int {
    unsafe { &mut *context.cast::<StyleContext>() }.get_relative(offset)
}

unsafe fn notex_smalltalk_is_selector(words: *const c_void, word: *const u8, length: usize) -> bool {
    let word = unsafe { std::slice::from_raw_parts(word, length) };
    unsafe { &*words.cast::<WordList>() }.in_list(word)
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut SmalltalkCursor,
    selectors: *const c_void,
}

impl Lexer<'_> {
    fn advance(&mut self) {
        unsafe { notex_smalltalk_forward(self.context, self.cursor) };
    }

    fn paint(&self, style: c_int) {
        unsafe { notex_smalltalk_state(self.context, style, true) };
    }

    fn more(&self) -> bool {
        self.cursor.more != 0
    }

    fn current(&self) -> u8 {
        ascii(self.cursor.current)
    }

    fn next(&self) -> u8 {
        ascii(self.cursor.next)
    }

    fn skip_comment(&mut self) {
        while self.more() && self.current() != b'"' {
            self.advance();
        }
    }

    fn skip_string(&mut self) {
        while self.more() {
            if self.current() == b'\'' {
                if self.next() != b'\'' {
                    break;
                }
                self.advance();
            }
            self.advance();
        }
    }

    fn skip_next(&mut self, predicate: impl Fn(u8) -> bool) {
        while predicate(self.next()) {
            self.advance();
        }
    }

    fn symbol(&mut self) {
        if special(self.next()) {
            self.paint(SPECIAL);
            return;
        }
        self.paint(SYMBOL);
        self.advance();
        let ch = self.current();
        if ch == b'\'' {
            self.advance();
            self.skip_string();
        } else if letter(ch) {
            self.skip_next(|ch| alphanumeric(ch) || ch == b':');
        } else if binary(ch) {
            self.skip_next(binary);
        }
    }

    fn punctuation(&mut self, ch: u8) {
        if ch == b':' && self.next() == b'=' {
            self.paint(ASSIGN);
            self.advance();
        } else {
            self.paint(if ch == b'^' { RETURN } else { SPECIAL });
        }
    }

    fn number(&mut self, first: u8) {
        self.paint(NUMBER);
        let mut digits = 1;
        let mut radix = if first == b'-' {
            0
        } else {
            c_int::from(first - b'0')
        };
        while digits < 255 && self.next().is_ascii_digit() {
            radix = radix
                .saturating_mul(10)
                .saturating_add(c_int::from(self.next() - b'0'));
            digits += 1;
            self.advance();
        }
        if self.next() == b'r' {
            self.advance();
            if self.next() == b'-' {
                self.advance();
            }
            self.skip_next(|ch| radix_digit(ch, radix));
        } else {
            radix = 10;
        }
        if self.next() == b'.' {
            let relative = ascii(unsafe { notex_smalltalk_relative(self.context, 2) });
            if !radix_digit(relative, radix) {
                return;
            }
            self.advance();
            self.skip_next(|ch| radix_digit(ch, radix));
        }
        match self.next() {
            b's' => {
                self.advance();
                self.skip_next(|ch| ch.is_ascii_digit());
            }
            b'e' | b'd' | b'q' => {
                self.advance();
                if matches!(self.next(), b'+' | b'-') {
                    self.advance();
                }
                self.skip_next(|ch| radix_digit(ch, radix));
            }
            _ => {}
        }
    }

    fn identifier(&mut self, first: u8) {
        self.paint(DEFAULT);
        let mut token = [0; 255];
        token[0] = first;
        let mut length = 1;
        while length < 254 && alphanumeric(self.next()) {
            token[length] = self.next();
            length += 1;
            self.advance();
        }
        let colon = self.next() == b':';
        if colon {
            token[length] = b':';
            length += 1;
            self.advance();
        }
        let token = &token[..length];
        let special =
            unsafe { notex_smalltalk_is_selector(self.selectors, token.as_ptr(), token.len()) };
        let style = if special {
            SPECIAL_SELECTOR
        } else if colon {
            KEYWORD_SEND
        } else if first.is_ascii_uppercase() {
            GLOBAL
        } else {
            match token {
                b"self" => SELF,
                b"super" => SUPER,
                b"nil" => NIL,
                b"true" | b"false" => BOOL,
                _ => DEFAULT,
            }
        };
        unsafe { notex_smalltalk_state(self.context, style, false) };
    }
}

fn ascii(ch: c_int) -> u8 {
    if (0..128).contains(&ch) { ch as u8 } else { 0 }
}

fn letter(ch: u8) -> bool {
    ch == b'_' || ch.is_ascii_alphabetic()
}

fn alphanumeric(ch: u8) -> bool {
    letter(ch) || ch.is_ascii_digit()
}

fn special(ch: u8) -> bool {
    b"()[]{};.^:".contains(&ch)
}

fn binary(ch: u8) -> bool {
    b"~@%&*-+=|\\/,<>?!".contains(&ch)
}

fn radix_digit(ch: u8, radix: c_int) -> bool {
    if ch.is_ascii_digit() {
        c_int::from(ch - b'0') < radix
    } else {
        ch.is_ascii_uppercase() && c_int::from(ch - b'A' + 10) < radix
    }
}

/// # Safety
/// The context, cursor, and selector list must be live and paired by the native adapter.
/// The cursor must be exclusively accessible during this call.
unsafe fn notex_smalltalk_lex(
    context: *mut c_void,
    cursor: *mut SmalltalkCursor,
    selectors: *const c_void,
    initial_style: c_int,
) {
    let mut lexer = Lexer {
        context,
        cursor: unsafe { &mut *cursor },
        selectors,
    };
    match initial_style {
        COMMENT => lexer.skip_comment(),
        STRING => lexer.skip_string(),
        _ => {}
    }
    if matches!(initial_style, COMMENT | STRING) && lexer.more() {
        lexer.advance();
    }
    while lexer.more() {
        let ch = lexer.current();
        match ch {
            b'"' => {
                lexer.paint(COMMENT);
                lexer.advance();
                lexer.skip_comment();
            }
            b'\'' => {
                lexer.paint(STRING);
                lexer.advance();
                lexer.skip_string();
            }
            b'#' => lexer.symbol(),
            b'$' => {
                lexer.paint(CHARACTER);
                lexer.advance();
            }
            ch if special(ch) => lexer.punctuation(ch),
            ch if ch.is_ascii_digit() || ch == b'-' && lexer.next().is_ascii_digit() => {
                lexer.number(ch);
            }
            ch if letter(ch) => lexer.identifier(ch),
            ch if binary(ch) => {
                lexer.paint(BINARY);
                lexer.skip_next(binary);
            }
            _ => lexer.paint(DEFAULT),
        }
        lexer.advance();
    }
}

fn lex_smalltalk(start: usize, length: isize, style: i32, words: Keywords, styler: &mut Accessor) {
    if valid_range(start, length, styler.length()) {
        let styler: *mut Accessor = styler;
        let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
        let mut cursor = cursor_of(&context);
        let selectors: *const WordList = words[0];
        unsafe {
            notex_smalltalk_lex((&raw mut context).cast(), &mut cursor, selectors.cast(), style)
        };
        context.complete();
    }
}

pub static MODULE: LexerModule = LexerModule {
    language: 72, // SCLEX_SMALLTALK
    name: c"smalltalk",
    create: Create::Functions {
        lexer: lex_smalltalk,
        folder: None,
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Special selectors"]),
};
