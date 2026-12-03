//! Styling for Lexilla's Forth lexer.
//! Based on lexilla/lexers/LexForth.cxx, Copyright 1998-2003 by Neil Hodgson.
//! See lexilla/License.txt for license terms.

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

// Native IDocument calls may raise C++ exceptions.
unsafe extern "C-unwind" {
    fn notex_forth_forward(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_forth_state(context: *mut c_void, style: i32, paint: i32);
    fn notex_forth_words(context: *mut c_void, words: *const c_void) -> u32;
}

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

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_forth_lex(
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
