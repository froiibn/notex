//! Lout lexer based on the vendored Lexilla implementation.
//! Original copyright 2003 by Kein-Hong Man. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const STRING: i32 = 7;
const OPERATOR: i32 = 8;
const IDENTIFIER: i32 = 9;
const STRING_EOL: i32 = 10;
const WORD: i32 = 3;
const WORD2: i32 = 4;
const WORD3: i32 = 5;
const WORD4: i32 = 6;

const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_end: bool,
    more: bool,
    line_start: bool,
}

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a `StyleContext`, an `Accessor` and the module's `WordList *` array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
        next: context.ch_next,
        state: context.state,
        line_end: context.at_line_end,
        more: context.more(),
        line_start: context.at_line_start,
    }
}

unsafe fn accessor_of<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_lout_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_lout_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_lout_keyword(context: *mut c_void, words: *const c_void, slot: usize) -> bool {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut buffer = [0u8; 100];
    unsafe { context.get_current_into(buffer.as_mut_ptr(), buffer.len()) };
    unsafe { &**words.cast::<*const WordList>().add(slot) }.in_list_cstr(&buffer)
}

unsafe fn notex_lout_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_lout_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { accessor_of(accessor) }.style_at(position) as i8)
}

unsafe fn notex_lout_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_lout_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_lout_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

fn word(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || matches!(byte, b'@' | b'_')
}

fn operator(byte: u8) -> bool {
    b"{}!$%&'()*+,-./:;<=>?[]^\x60|~".contains(&byte)
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

impl Cursor {
    fn current(&self) -> u8 {
        u8::try_from(self.current).unwrap_or(0)
    }

    fn next(&self) -> u8 {
        u8::try_from(self.next).unwrap_or(0)
    }
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_lout_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_lout_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_lout_advance(self.context, self.cursor, style) };
    }

    fn keyword(&self, slot: usize) -> bool {
        unsafe { notex_lout_keyword(self.context, self.words, slot) }
    }

    fn lex(&mut self) {
        let mut visible = false;
        let mut first_word = false;
        let mut leading_at = false;
        while self.cursor.more {
            let byte = self.cursor.current();
            let next = self.cursor.next();
            if self.cursor.line_start && self.cursor.state == STRING {
                self.set(STRING);
            }
            match self.cursor.state {
                COMMENT if self.cursor.line_end => {
                    self.set(DEFAULT);
                    visible = false;
                }
                NUMBER if !byte.is_ascii_digit() && byte != b'.' => self.set(DEFAULT),
                STRING => match byte {
                    b'\\' => {
                        if matches!(next, b'"' | b'\\') {
                            self.advance(-1);
                        }
                    }
                    b'"' => self.advance(DEFAULT),
                    _ if self.cursor.line_end => {
                        self.change(STRING_EOL);
                        self.advance(DEFAULT);
                        visible = false;
                    }
                    _ => {}
                },
                IDENTIFIER if !word(byte) => {
                    if leading_at {
                        self.change(if self.keyword(0) { WORD } else { WORD4 });
                    } else if first_word && self.keyword(2) {
                        self.change(WORD3);
                    }
                    self.set(DEFAULT);
                }
                OPERATOR if !operator(byte) => {
                    if self.keyword(1) {
                        self.change(WORD2);
                    }
                    self.set(DEFAULT);
                }
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = self.cursor.current();
                match byte {
                    b'#' => self.set(COMMENT),
                    b'"' => self.set(STRING),
                    b'0'..=b'9' => self.set(NUMBER),
                    b'.' if self.cursor.next().is_ascii_digit() => self.set(NUMBER),
                    _ if word(byte) => {
                        first_word = !visible;
                        leading_at = byte == b'@';
                        self.set(IDENTIFIER);
                    }
                    _ if operator(byte) => self.set(OPERATOR),
                    _ => {}
                }
            }
            if self.cursor.line_end {
                visible = false;
            }
            if !space(self.cursor.current()) {
                visible = true;
            }
            self.advance(-1);
        }
    }
}

unsafe fn notex_lout_lex(
    context: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
) {
    Lexer {
        context,
        cursor: unsafe { &mut *cursor },
        words,
    }
    .lex();
}

unsafe fn notex_lout_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    compact: bool,
) {
    let byte_at = |position| unsafe { notex_lout_byte(accessor, position) };
    let mut line = unsafe { notex_lout_line(accessor, start) };
    let mut previous = unsafe { notex_lout_level(accessor, line) } & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    for position in start..end {
        let byte = byte_at(position);
        match unsafe { notex_lout_style_at(accessor, position) } {
            WORD if byte == b'@' => {
                let mut token = [0; 8];
                let mut length = 0;
                for (index, target) in token.iter_mut().enumerate() {
                    let item = byte_at(position + index as isize);
                    if !word(item) {
                        break;
                    }
                    *target = item;
                    length += 1;
                }
                current += match &token[..length] {
                    b"@Begin" => 1,
                    b"@End" => -1,
                    _ => 0,
                };
            }
            OPERATOR if byte == b'{' => current += 1,
            OPERATOR if byte == b'}' => current -= 1,
            _ => {}
        }
        if byte == b'\n' || byte == b'\r' && byte_at(position + 1) != b'\n' {
            let mut level = previous;
            if !visible && compact {
                level |= FOLD_WHITE;
            }
            if visible && current > previous {
                level |= FOLD_HEADER;
            }
            if level != unsafe { notex_lout_level(accessor, line) } {
                unsafe { notex_lout_set_level(accessor, line, level) };
            }
            line += 1;
            previous = current;
            visible = false;
        }
        if !space(byte) {
            visible = true;
        }
    }
    let flags = unsafe { notex_lout_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_lout_set_level(accessor, line, previous | flags) };
}

fn lex_lout(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let accessor: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, accessor) };
    let mut cursor = snapshot(&context);
    unsafe { notex_lout_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_lout(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_lout_fold(accessor.cast(), first, first + length, compact) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 40, // SCLEX_LOUT
    name: c"lout",
    create: Create::Functions {
        lexer: lex_lout,
        folder: Some(fold_lout),
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Predefined identifiers", c"Predefined delimiters", c"Predefined keywords"]),
};
