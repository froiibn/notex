//! Specman E lexer based on the vendored Lexilla implementation.
//! Original author Avi Yegudin, based on Neil Hodgson's C++ lexer.
//! Copyright 1998–2002 Neil Hodgson. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const CODE: i32 = 1;
const COMMENT_LINE: i32 = 2;
const COMMENT_BANG: i32 = 3;
const NUMBER: i32 = 4;
const STRING: i32 = 6;
const PREPROCESSOR: i32 = 9;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const STRING_EOL: i32 = 12;
const REGEX_TAG: i32 = 13;
const SIGNAL: i32 = 14;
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

unsafe fn notex_specman_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_specman_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_specman_word(context: *mut c_void, words: *const c_void) -> i32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut buffer = [0u8; 100];
    unsafe { context.get_current_into(buffer.as_mut_ptr(), buffer.len()) };
    // SCE_SN_WORD, WORD2, WORD3, USER.
    const STYLES: [i32; 4] = [5, 7, 8, 19];
    let words = words.cast::<*const WordList>();
    for (index, style) in STYLES.into_iter().enumerate() {
        if unsafe { &**words.add(index) }.in_list_cstr(&buffer) {
            return style;
        }
    }
    IDENTIFIER
}

unsafe fn notex_specman_bang(context: *mut c_void) -> bool {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    context.match_str(b"//!") || context.match_str(b"--!")
}

unsafe fn notex_specman_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_specman_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { accessor_of(accessor) }.style_at(position) as i8)
}

unsafe fn notex_specman_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_specman_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_specman_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

fn word_start(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'\x60')
}

fn number(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'\'')
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_specman_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_specman_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_specman_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
        let mut visible = false;
        while self.cursor.more {
            if self.cursor.line_start && self.cursor.state == STRING {
                self.set(STRING);
            }
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            if byte == b'\\' && matches!(next, b'\n' | b'\r') {
                self.advance(-1);
                if self.cursor.current == i32::from(b'\r') && self.cursor.next == i32::from(b'\n') {
                    self.advance(-1);
                }
                self.advance(-1);
                continue;
            }
            match self.cursor.state {
                OPERATOR => self.set(CODE),
                NUMBER if !number(byte) => self.set(CODE),
                IDENTIFIER if !number(byte) => {
                    let style = unsafe { notex_specman_word(self.context, self.words) };
                    if style != IDENTIFIER {
                        self.change(style);
                    }
                    self.set(CODE);
                }
                PREPROCESSOR if space(byte) => self.set(CODE),
                DEFAULT if (byte, next) == (b'<', b'\'') => {
                    self.advance(-1);
                    self.advance(CODE);
                }
                COMMENT_LINE | COMMENT_BANG if self.cursor.line_end => {
                    self.set(CODE);
                    visible = false;
                }
                STRING => match byte {
                    b'\\' if matches!(next, b'"' | b'\'' | b'\\') => self.advance(-1),
                    b'\\' => {}
                    b'"' => self.advance(CODE),
                    _ if self.cursor.line_end => {
                        self.change(STRING_EOL);
                        self.advance(CODE);
                        visible = false;
                    }
                    _ => {}
                },
                SIGNAL => {
                    if self.cursor.line_end {
                        self.change(STRING_EOL);
                        self.advance(CODE);
                        visible = false;
                    } else if byte == b'\\' && matches!(next, b'"' | b'\'' | b'\\') {
                        self.advance(-1);
                    } else if byte == b'\'' {
                        self.advance(CODE);
                    }
                }
                REGEX_TAG if !byte.is_ascii_digit() => self.set(CODE),
                _ => {}
            }
            if self.cursor.state == CODE {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                match (byte, next) {
                    (b'$', b'0'..=b'9') => {
                        self.set(REGEX_TAG);
                        self.advance(-1);
                    }
                    (b'0'..=b'9', _) => self.set(NUMBER),
                    _ if word_start(byte) => self.set(IDENTIFIER),
                    (b'\'', b'>') => {
                        self.set(DEFAULT);
                        self.advance(-1);
                    }
                    (b'/', b'/') | (b'-', b'-') => {
                        let bang = unsafe { notex_specman_bang(self.context) };
                        self.set(if bang { COMMENT_BANG } else { COMMENT_LINE });
                    }
                    (b'"', _) => self.set(STRING),
                    (b'\'', _) => self.set(SIGNAL),
                    (b'#', _) if !visible => {
                        self.set(PREPROCESSOR);
                        self.advance(-1);
                        while self.cursor.more && matches!(self.cursor.current, 9 | 32) {
                            self.advance(-1);
                        }
                        if self.cursor.line_end {
                            self.set(CODE);
                        }
                    }
                    (b'@', _) => self.set(OPERATOR),
                    _ if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(self.cursor.current as u8)) => {
                        self.set(OPERATOR);
                    }
                    _ => {}
                }
            }
            if self.cursor.line_end {
                visible = false;
            }
            visible |= !space(u8::try_from(self.cursor.current).unwrap_or(0));
            self.advance(-1);
        }
    }
}

unsafe fn notex_specman_lex(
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

unsafe fn notex_specman_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    fold_comment: bool,
    fold_compact: bool,
    fold_at_else: bool,
) {
    let byte_at = |position| unsafe { notex_specman_byte(accessor, position) };
    let style_at = |position| unsafe { notex_specman_style_at(accessor, position) };
    let level_at = |line| unsafe { notex_specman_level(accessor, line) };
    let mut line = unsafe { notex_specman_line(accessor, start) };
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
        if fold_comment
            && style == COMMENT_LINE
            && matches!((byte, next), (b'/', b'/') | (b'-', b'-'))
        {
            match byte_at(position + 2) {
                b'{' => next_level += 1,
                b'}' => next_level -= 1,
                _ => {}
            }
        }
        if style == OPERATOR {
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
                unsafe { notex_specman_set_level(accessor, line, combined) };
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

fn lex_specman(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let style = if style == STRING_EOL { CODE } else { style };
    let accessor: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, accessor) };
    let mut cursor = snapshot(&context);
    unsafe { notex_specman_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_specman(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let comment = accessor.get_property_int(b"fold.comment", 0) != 0;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let at_else = accessor.get_property_int(b"fold.at.else", 0) != 0;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_specman_fold(accessor.cast(), first, first + length, comment, compact, at_else) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 59, // SCLEX_SPECMAN
    name: c"specman",
    create: Create::Functions {
        lexer: lex_specman,
        folder: Some(fold_specman),
        classes: &[],
    },
    word_list_descriptions: Some(&[
        c"Primary keywords and identifiers",
        c"Secondary keywords and identifiers",
        c"Sequence keywords and identifiers",
        c"User defined keywords and identifiers",
        c"Unused",
    ]),
};
