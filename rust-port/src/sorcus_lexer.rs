//! SORCUS installation-file lexer based on the vendored Lexilla implementation.
//! Original by Eugen Bitter and Christoph Baumann at SORCUS Computer, based
//! on the ASM lexer by The Black Horus. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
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

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a `StyleContext` and the module's `WordList *` array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        state: context.state,
        previous: context.ch_prev,
        current: context.ch,
        line_start: context.at_line_start,
        line_end: context.at_line_end,
        more: context.more(),
    }
}

unsafe fn notex_sorcus_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_sorcus_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_sorcus_word(context: *mut c_void, words: *const c_void) -> i32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut word = [0u8; 100];
    unsafe { context.get_current_into(word.as_mut_ptr(), word.len()) };
    let words = words.cast::<*const WordList>();
    for (slot, style) in [COMMAND, PARAMETER, CONSTANT].into_iter().enumerate() {
        if unsafe { &**words.add(slot) }.in_list_cstr(&word) {
            return style;
        }
    }
    IDENTIFIER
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
unsafe fn notex_sorcus_lex(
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

const COMMAND: i32 = 1;
const PARAMETER: i32 = 2;
const CONSTANT: i32 = 9;

fn lex_sorcus(start: usize, length: isize, style: i32, words: Keywords, styler: &mut Accessor) {
    let size = styler.length() as usize;
    if start > size || length < 0 || length as usize > size - start {
        return;
    }
    let style = if style == STRING_EOL { DEFAULT } else { style };
    let styler: *mut Accessor = styler;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
    let mut cursor = snapshot(&context);
    unsafe { notex_sorcus_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

pub static MODULE: LexerModule = LexerModule {
    language: 94, // SCLEX_SORCUS
    name: c"sorcins",
    create: Create::Functions {
        lexer: lex_sorcus,
        folder: None,
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Command", c"Parameter", c"Constant"]),
};
