//! Styling for Lexilla's Forth lexer.
//! Based on lexilla/lexers/LexForth.cxx, Copyright 1998-2003 by Neil Hodgson.
//! See lexilla/License.txt for license terms.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_BLOCK: i32 = 2;
const IDENTIFIER: i32 = 3;
const CONTROL: i32 = 4;
const KEYWORD: i32 = 5;
const DEFINITION: i32 = 6;
const PREWORD_ONE: i32 = 7;
const PREWORD_TWO: i32 = 8;
const NUMBER: i32 = 9;
const STRING: i32 = 10;
const LOCALE: i32 = 11;

const LINE_START: i32 = 1;
const LINE_END: i32 = 2;
const MORE: i32 = 4;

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
fn cursor_of(context: &StyleContext) -> Cursor {
    Cursor {
        state: context.state,
        previous: context.ch_prev,
        current: context.ch,
        next: context.ch_next,
        flags: if context.at_line_start { LINE_START } else { 0 }
            | if context.match_line_end() { LINE_END } else { 0 }
            | if context.more() { MORE } else { 0 },
    }
}

unsafe fn context<'a>(context: *mut c_void) -> &'a mut StyleContext {
    unsafe { &mut *context.cast::<StyleContext>() }
}

unsafe fn notex_forth_forward(native: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { context(native) };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = cursor_of(context) };
}

unsafe fn notex_forth_state(native: *mut c_void, style: i32, paint: i32) {
    let context = unsafe { context(native) };
    if paint != 0 {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_forth_words(native: *mut c_void, words: *const c_void) -> u32 {
    let context = unsafe { context(native) };
    let mut word = [0u8; 100];
    unsafe { context.get_current_lowered_into(word.as_mut_ptr(), word.len()) };
    let words = words.cast::<*const WordList>();
    let mut matches = 0;
    for slot in 0..6 {
        if unsafe { &**words.add(slot) }.in_list_cstr(&word) {
            matches |= 1u32 << slot;
        }
    }
    matches
}

fn lex_forth(start: usize, length: isize, style: i32, keywords: Keywords, styler: &mut Accessor) {
    let size = styler.length() as usize;
    if start <= size && length >= 0 && length as usize <= size - start {
        let styler: *mut Accessor = styler;
        let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
        let mut cursor = cursor_of(&context);
        unsafe { notex_forth_lex((&raw mut context).cast(), &mut cursor, words_pointer(keywords)) };
        context.complete();
    }
}

fn fold_forth(_: usize, _: isize, _: i32, _: Keywords, _: &mut Accessor) {}

pub static MODULE: LexerModule = LexerModule {
    language: 52, // SCLEX_FORTH
    name: c"forth",
    create: Create::Functions { lexer: lex_forth, folder: Some(fold_forth), classes: &[] },
    word_list_descriptions: Some(&[
        c"control keywords",
        c"keywords",
        c"definition words",
        c"prewords with one argument",
        c"prewords with two arguments",
        c"string definition keywords",
    ]),
};

struct Context<'a> {
    native: *mut c_void,
    cursor: &'a mut Cursor,
}

impl Context<'_> {
    fn forward(&mut self) {
        unsafe { notex_forth_forward(self.native, self.cursor, -1) };
    }

    fn forward_set(&mut self, style: i32) {
        unsafe { notex_forth_forward(self.native, self.cursor, style) };
    }

    fn set(&mut self, style: i32) {
        unsafe { notex_forth_state(self.native, style, 1) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_forth_state(self.native, style, 0) };
        self.cursor.state = style;
    }

    fn flag(&self, flag: i32) -> bool {
        self.cursor.flags & flag != 0
    }
}

fn space(character: i32) -> bool {
    matches!(character, 9..=13 | 32)
}

fn hex_digit(character: i32) -> bool {
    u8::try_from(character).is_ok_and(|byte| byte.is_ascii_hexdigit())
}

fn binary_digit(character: i32) -> bool {
    matches!(character, 48 | 49)
}

fn number_character(character: i32) -> bool {
    hex_digit(character) || character == i32::from(b'.')
}

fn word_start(character: i32) -> bool {
    u8::try_from(character)
        .is_ok_and(|byte| byte.is_ascii_alphanumeric() || b"!#'(*+,-./<=>?@[\\]_".contains(&byte))
}

fn continue_word(context: &mut Context<'_>, words: *const c_void) {
    let Cursor { state, current, .. } = *context.cursor;
    if space(current) {
        let mut next_style = if state == NUMBER { NUMBER } else { DEFAULT };
        const WORD_STYLES: [i32; 6] = [
            CONTROL,
            KEYWORD,
            DEFINITION,
            PREWORD_ONE,
            PREWORD_TWO,
            STRING,
        ];
        let matches = unsafe { notex_forth_words(context.native, words) };
        if let Some(&style) = WORD_STYLES.get(matches.trailing_zeros() as usize) {
            context.change(style);
            if style == STRING {
                next_style = STRING;
            }
        }
        context.set(next_style);
    }
    if context.cursor.state == NUMBER {
        if space(current) {
            context.set(DEFAULT);
        } else if !number_character(current) {
            context.change(IDENTIFIER);
        }
    }
}

fn begin_token(context: &mut Context<'_>) {
    let Cursor {
        previous,
        current,
        next,
        ..
    } = *context.cursor;
    let word_boundary = context.flag(LINE_START) || space(previous);
    let line_boundary = context.flag(LINE_END) || space(next);
    if current == i32::from(b'\\') && word_boundary && space(next) {
        context.set(COMMENT);
    } else if current == i32::from(b'(') && word_boundary && line_boundary {
        context.set(COMMENT_BLOCK);
    } else if current == i32::from(b'$') && hex_digit(next) {
        context.set(NUMBER);
        while context.flag(MORE) && hex_digit(context.cursor.next) {
            context.forward();
        }
    } else if current == i32::from(b'%') && binary_digit(next) {
        context.set(NUMBER);
        while context.flag(MORE) && binary_digit(context.cursor.next) {
            context.forward();
        }
    } else if hex_digit(current) || (matches!(current, 45 | 46) && hex_digit(next)) {
        context.set(NUMBER);
    } else if word_start(current) {
        context.set(IDENTIFIER);
    } else if current == i32::from(b'{') {
        context.set(LOCALE);
    } else if current == i32::from(b':') && space(next) {
        context.set(DEFINITION);
        while context.flag(MORE) && space(context.cursor.next) {
            context.forward();
        }
    } else if current == i32::from(b';') && word_boundary && line_boundary {
        context.set(DEFINITION);
        context.forward_set(DEFAULT);
    }
}

unsafe fn notex_forth_lex(
    native: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
) {
    let mut context = Context { native, cursor };
    while context.flag(MORE) {
        let current = context.cursor.current;
        match context.cursor.state {
            COMMENT if context.flag(LINE_END) => context.set(DEFAULT),
            COMMENT_BLOCK if current == i32::from(b')') => context.forward_set(DEFAULT),
            IDENTIFIER | NUMBER => continue_word(&mut context, words),
            STRING if current == i32::from(b'"') => context.forward_set(DEFAULT),
            LOCALE if current == i32::from(b'}') => context.forward_set(DEFAULT),
            DEFINITION if space(current) => context.set(DEFAULT),
            _ => {}
        }
        if context.cursor.state == DEFAULT {
            begin_token(&mut context);
        }
        context.forward();
    }
}
