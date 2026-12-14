//! SAS lexer based on the vendored Lexilla implementation.
//! Original author Luke Rasmussen. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const COMMENT_BLOCK: i32 = 3;
const NUMBER: i32 = 4;
const OPERATOR: i32 = 5;
const IDENTIFIER: i32 = 6;
const STRING: i32 = 7;
const MACRO: i32 = 11;
// The original checks SCE_R_OPERATOR here, which has style value 8.
const FOLD_OPERATOR: i32 = 8;
const FOLD_BASE: i32 = 0x0400;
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

unsafe fn notex_sas_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_sas_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_sas_word(context: *mut c_void, words: *const c_void, state: i32) -> i32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut buffer = [0u8; 1000];
    unsafe { context.get_current_lowered_into(buffer.as_mut_ptr(), buffer.len()) };
    let words = words.cast::<*const WordList>();
    let listed = |slot: usize| unsafe { &**words.add(slot) }.in_list_cstr(&buffer);
    // SCE_SAS_MACRO_KEYWORD, BLOCK_KEYWORD, MACRO_FUNCTION and STATEMENT.
    if state == MACRO {
        if listed(0) {
            return 12;
        }
        if listed(1) {
            return 13;
        }
        if listed(2) {
            return 14;
        }
    } else {
        if listed(3) {
            return 15;
        }
        if listed(1) {
            return 13;
        }
    }
    state
}

unsafe fn notex_sas_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_sas_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { accessor_of(accessor) }.style_at(position) as i8)
}

unsafe fn notex_sas_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_sas_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_sas_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

fn word_start(ch: i32) -> bool {
    ch >= 0x80 || u8::try_from(ch).is_ok_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
}

fn word(ch: i32) -> bool {
    word_start(ch) || u8::try_from(ch).is_ok_and(|byte| byte.is_ascii_digit() || byte == b'.')
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_sas_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_sas_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_sas_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
        let mut line_has_code = false;
        while self.cursor.more {
            if self.cursor.line_start {
                line_has_code = false;
            }
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            match self.cursor.state {
                OPERATOR => self.set(DEFAULT),
                NUMBER if !word(self.cursor.current) => self.set(DEFAULT),
                state @ (MACRO | IDENTIFIER) if !word(self.cursor.current) || byte == b'.' => {
                    let style = unsafe { notex_sas_word(self.context, self.words, state) };
                    if style != state {
                        self.change(style);
                    }
                    self.set(DEFAULT);
                }
                COMMENT_BLOCK if (byte, next) == (b'*', b'/') => {
                    self.advance(-1);
                    self.advance(DEFAULT);
                }
                COMMENT | COMMENT_LINE if byte == b';' => self.advance(DEFAULT),
                STRING if byte == b'"' => self.advance(DEFAULT),
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                let style = match (byte, next) {
                    (b'0'..=b'9', _) | (b'.', b'0'..=b'9') => NUMBER,
                    _ if word_start(self.cursor.current) => IDENTIFIER,
                    (b'*', _) if !line_has_code => COMMENT,
                    (b'/', b'*') => COMMENT_BLOCK,
                    (b'/', b'/') => COMMENT_LINE,
                    (b'"', _) => STRING,
                    (b'%', _) => MACRO,
                    _ if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(self.cursor.current as u8)) => {
                        OPERATOR
                    }
                    _ => DEFAULT,
                };
                if style != DEFAULT {
                    self.set(style);
                    if style == COMMENT_BLOCK {
                        self.advance(-1);
                    }
                    line_has_code |= !matches!(style, COMMENT | COMMENT_LINE | COMMENT_BLOCK);
                }
            }
            self.advance(-1);
        }
    }
}

unsafe fn notex_sas_lex(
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

unsafe fn notex_sas_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    fold_compact: bool,
    fold_at_else: bool,
) {
    let byte_at = |position| unsafe { notex_sas_byte(accessor, position) };
    let style_at = |position| unsafe { notex_sas_style_at(accessor, position) };
    let level_at = |line| unsafe { notex_sas_level(accessor, line) };
    let mut line = unsafe { notex_sas_line(accessor, start) };
    let mut current = if line > 0 {
        level_at(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut minimum = current;
    let mut next_level = current;
    let mut visible = false;
    for position in start..end {
        let byte = byte_at(position);
        let next = byte_at(position + 1);
        let style = style_at(position);
        let line_end = byte == b'\n' || byte == b'\r' && next != b'\n';
        if style == FOLD_OPERATOR {
            match byte {
                b'{' => {
                    minimum = minimum.min(next_level);
                    next_level += 1;
                }
                b'}' => next_level -= 1,
                _ => {}
            }
        }
        if line_end {
            let level = if fold_at_else { minimum } else { current };
            let mut combined = level | (next_level << 16);
            if !visible && fold_compact {
                combined |= FOLD_WHITE;
            }
            if level < next_level {
                combined |= FOLD_HEADER;
            }
            if combined != level_at(line) {
                unsafe { notex_sas_set_level(accessor, line, combined) };
            }
            line += 1;
            current = next_level;
            minimum = current;
            visible = false;
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
    }
}

fn lex_sas(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let accessor: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, accessor) };
    let mut cursor = snapshot(&context);
    unsafe { notex_sas_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_sas(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let at_else = accessor.get_property_int(b"fold.at.else", 0) != 0;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_sas_fold(accessor.cast(), first, first + length, compact, at_else) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 125, // SCLEX_SAS
    name: c"sas",
    create: Create::Functions {
        lexer: lex_sas,
        folder: Some(fold_sas),
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Language Keywords", c"Macro Keywords", c"Types"]),
};
