//! SPICE styling based on the vendored Lexilla lexer.
//! Original lexer Copyright 2006 by Fabien Proriol. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_char, c_void};

const DEFAULT: i32 = 0;
const IDENTIFIER: i32 = 1;
const NUMBER: i32 = 5;
const DELIMITER: i32 = 6;
const COMMENT: i32 = 8;

#[repr(C)]
struct Cursor {
    previous: i32,
    current: i32,
    next: i32,
    at_line_start: bool,
    at_line_end: bool,
    more: bool,
}

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext`, `styler` an `Accessor` and `words` the keyword list array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        previous: context.ch_prev,
        current: context.ch,
        next: context.ch_next,
        at_line_start: context.at_line_start,
        at_line_end: context.at_line_end,
        more: context.more(),
    }
}

unsafe fn notex_spice_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_spice_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_spice_word(words: *const c_void, word: *const c_char) -> i32 {
    const STYLES: [i32; 3] = [2, 3, 4]; // SCE_SPICE_KEYWORD, SCE_SPICE_KEYWORD2, SCE_SPICE_KEYWORD3
    let word = unsafe { CStr::from_ptr(word) }.to_bytes();
    let words = words.cast::<*const WordList>();
    for (slot, style) in STYLES.into_iter().enumerate() {
        if unsafe { &**words.add(slot) }.in_list_cstr(word) {
            return style;
        }
    }
    IDENTIFIER
}

unsafe fn notex_spice_set_line(styler: *mut c_void, line: isize, starts_attribute: bool) {
    unsafe { &mut *styler.cast::<Accessor>() }.set_line_state(line, i32::from(starts_attribute));
}

fn lex_spice(start: usize, length: isize, style: i32, words: Keywords, styler: &mut Accessor) {
    let size = styler.length() as usize;
    if start > size || length < 0 || length as usize > size - start {
        return;
    }
    let styler: *mut Accessor = styler;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
    let mut cursor = snapshot(&context);
    let accessor = unsafe { &*styler };
    let line = accessor.get_line(start as isize);
    let starts_attribute = (accessor.get_line_state(line) & 1) != 0;
    unsafe {
        notex_spice_lex(
            (&raw mut context).cast(),
            styler.cast(),
            &mut cursor,
            words_pointer(words),
            line,
            starts_attribute,
        )
    };
    context.complete();
}

pub static MODULE: LexerModule = LexerModule {
    language: 78, // SCLEX_SPICE
    name: c"spice",
    create: Create::Functions { lexer: lex_spice, folder: None, classes: &[] },
    word_list_descriptions: Some(&[c"Keywords", c"Keywords2", c"Keywords3"]),
};

fn space(character: i32) -> bool {
    matches!(character, 9..=13 | 32)
}

fn delimiter(character: i32) -> bool {
    u8::try_from(character).is_ok_and(|byte| b"&'()*+,-./:;<=>|".contains(&byte))
}

fn separator(character: i32) -> bool {
    space(character) || delimiter(character)
}

struct Styling<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
    starts_attribute: bool,
    word: Vec<u8>,
}

impl Styling<'_> {
    fn set(&self, style: i32) {
        unsafe { notex_spice_state(self.context, style, true) };
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_spice_advance(self.context, self.cursor, style) };
    }

    fn number(&mut self) {
        self.starts_attribute = true;
        self.set(NUMBER);
        while !separator(self.cursor.current)
            || (self.cursor.current == i32::from(b'.') && self.cursor.next != i32::from(b'.'))
        {
            self.advance(-1);
        }
        if matches!(u8::try_from(self.cursor.previous).ok(), Some(b'e' | b'E'))
            && matches!(u8::try_from(self.cursor.current).ok(), Some(b'+' | b'-'))
        {
            self.advance(-1);
            while !separator(self.cursor.current) {
                self.advance(-1);
            }
        }
        self.set(DEFAULT);
    }

    fn identifier(&mut self) {
        self.starts_attribute = true;
        self.set(IDENTIFIER);
        self.word.clear();
        while !self.cursor.at_line_end && !separator(self.cursor.current) {
            let byte = self.cursor.current as u8;
            self.word.push(if (0..=127).contains(&self.cursor.current) {
                byte.to_ascii_lowercase()
            } else {
                byte
            });
            self.advance(-1);
        }
        let is_all = self.word == b"all";
        self.word.push(0);
        let style = unsafe { notex_spice_word(self.words, self.word.as_ptr().cast()) };
        if style != IDENTIFIER {
            unsafe { notex_spice_state(self.context, style, false) };
            self.starts_attribute = is_all;
        }
        self.set(DEFAULT);
    }
}

/// # Safety
/// The accessor, cursor, and three native word lists remain live during the pass.
unsafe fn notex_spice_lex(
    context: *mut c_void,
    styler: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
    mut line: isize,
    starts_attribute: bool,
) {
    let mut styling = Styling {
        context,
        cursor: unsafe { &mut *cursor },
        words,
        starts_attribute,
        word: Vec::new(),
    };
    while styling.cursor.more {
        if styling.cursor.at_line_end {
            styling.advance(-1);
            line += 1;
            unsafe { notex_spice_set_line(styler, line, styling.starts_attribute) };
            styling.set(DEFAULT);
        }
        let character = styling.cursor.current;
        if character == i32::from(b'*')
            && (styling.cursor.at_line_start || styling.cursor.next == i32::from(b'~'))
        {
            styling.set(COMMENT);
            while !styling.cursor.at_line_end {
                styling.advance(-1);
            }
        } else if space(character) {
            styling.set(DEFAULT);
            styling.advance(DEFAULT);
        } else if delimiter(character) {
            styling.starts_attribute = character == i32::from(b')');
            styling.set(DELIMITER);
            styling.advance(DEFAULT);
        } else if u8::try_from(character).is_ok_and(|byte| byte.is_ascii_digit() || byte == b'#') {
            styling.number();
        } else {
            styling.identifier();
        }
    }
}
