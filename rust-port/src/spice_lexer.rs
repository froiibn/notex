//! SPICE styling based on the vendored Lexilla lexer.
//! Original lexer Copyright 2006 by Fabien Proriol. See lexilla/License.txt.

use std::ffi::{c_char, c_void};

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

unsafe extern "C-unwind" {
    fn notex_spice_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_spice_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_spice_word(words: *const c_void, word: *const c_char) -> i32;
    fn notex_spice_set_line(styler: *mut c_void, line: isize, starts_attribute: bool);
}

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
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_spice_lex(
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
