//! KiXtart lexer state machine, based on the vendored Lexilla implementation.
//! Original lexer Copyright 2004 by Manfred Becker. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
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

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext` and `words` the keyword list array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        state: context.state,
        previous: context.ch_prev,
        current: context.ch,
        next: context.ch_next,
        flags: if context.at_line_end { AT_LINE_END } else { 0 } | if context.more() { MORE } else { 0 },
    }
}

unsafe fn notex_kix_forward(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_kix_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_kix_words(context: *mut c_void, words: *const c_void, macro_token: bool) -> u32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let words = words.cast::<*const WordList>();
    let mut word = [0u8; 100];
    unsafe { context.get_current_lowered_into(word.as_mut_ptr(), word.len()) };
    let list = |slot: usize| unsafe { &**words.add(slot) };
    if macro_token {
        return if list(2).in_list_cstr(&word[1..]) { 4 } else { 0 };
    }
    u32::from(list(0).in_list_cstr(&word)) | if list(1).in_list_cstr(&word) { 2 } else { 0 }
}

fn lex_kix(start: usize, length: isize, style: i32, words: Keywords, styler: &mut Accessor) {
    let size = styler.length() as usize;
    if start > size || length < 0 || length as usize > size - start {
        return;
    }
    styler.start_at(start);
    let styler: *mut Accessor = styler;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
    let mut cursor = snapshot(&context);
    unsafe { notex_kix_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

pub static MODULE: LexerModule = LexerModule {
    language: 57, // SCLEX_KIX
    name: c"kix",
    create: Create::Functions { lexer: lex_kix, folder: None, classes: &[] },
    word_list_descriptions: None,
};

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
unsafe fn notex_kix_lex(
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
