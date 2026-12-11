//! Asymptote lexer based on the vendored Lexilla implementation.
//! Original author instanton. See lexilla/License.txt.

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
const NUMBER: i32 = 3;
const STRING: i32 = 5;
const CHARACTER: i32 = 6;
const OPERATOR: i32 = 7;
const IDENTIFIER: i32 = 8;
const STRING_EOL: i32 = 9;
const COMMENT_LINE_DOC: i32 = 10;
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

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext`, `accessor` an `Accessor` and `words` the keyword list array.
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

#[inline]
unsafe fn styler<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_asy_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_asy_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_asy_word(context: *mut c_void, words: *const c_void) -> i32 {
    let mut buffer = [0u8; 1000];
    unsafe { (*context.cast::<StyleContext>()).get_current_lowered_into(buffer.as_mut_ptr(), buffer.len()) };
    let words = words.cast::<*const WordList>();
    if unsafe { &**words }.in_list_cstr(&buffer) {
        return 4; // SCE_ASY_WORD
    }
    if unsafe { &**words.add(1) }.in_list_cstr(&buffer) {
        return 11; // SCE_ASY_WORD2
    }
    IDENTIFIER
}

unsafe fn notex_asy_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_asy_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a char.
    i32::from(unsafe { styler(accessor) }.style_at(position) as i8)
}

unsafe fn notex_asy_line_start(accessor: *mut c_void, line: isize) -> isize {
    unsafe { styler(accessor) }.line_start(line)
}

unsafe fn notex_asy_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_asy_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_asy_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

fn lex_asy(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let accessor: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, accessor) };
    let mut cursor = snapshot(&context);
    unsafe { notex_asy_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_asy(start: usize, length: isize, initial_style: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let fold_comment = accessor.get_property_int(b"fold.comment", 0) != 0;
    let fold_compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let fold_at_else = accessor.get_property_int(b"fold.at.else", 0) != 0;
    let accessor: *mut Accessor = accessor;
    unsafe {
        notex_asy_fold(accessor.cast(), first, first + length, initial_style, fold_comment, fold_compact, fold_at_else)
    };
}

pub static MODULE: LexerModule = LexerModule {
    language: 85, // SCLEX_ASYMPTOTE
    name: c"asy",
    create: Create::Functions { lexer: lex_asy, folder: Some(fold_asy), classes: &[] },
    word_list_descriptions: Some(&[c"Primary keywords and identifiers", c"Secondary keywords and identifiers"]),
};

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
        unsafe { notex_asy_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_asy_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_asy_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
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
                OPERATOR => self.set(DEFAULT),
                NUMBER if !word(self.cursor.current) => self.set(DEFAULT),
                IDENTIFIER if !word(self.cursor.current) || byte == b'.' => {
                    let style = unsafe { notex_asy_word(self.context, self.words) };
                    if style != IDENTIFIER {
                        self.change(style);
                    }
                    self.set(DEFAULT);
                }
                COMMENT if (byte, next) == (b'*', b'/') => {
                    self.advance(-1);
                    self.advance(DEFAULT);
                }
                COMMENT_LINE if self.cursor.line_start => self.set(DEFAULT),
                STRING | CHARACTER => {
                    let delimiter = if self.cursor.state == STRING {
                        b'"'
                    } else {
                        b'\''
                    };
                    if self.cursor.line_end {
                        self.change(STRING_EOL);
                    } else if byte == b'\\' && matches!(next, b'"' | b'\'' | b'\\') {
                        self.advance(-1);
                    } else if byte == delimiter {
                        self.advance(DEFAULT);
                    }
                }
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                match (byte, next) {
                    _ if word_start(self.cursor.current) || byte == b'@' => self.set(IDENTIFIER),
                    (b'/', b'*') => {
                        self.set(COMMENT);
                        self.advance(-1);
                    }
                    (b'/', b'/') => self.set(COMMENT_LINE),
                    (b'"', _) => self.set(STRING),
                    (b'\'', _) => self.set(CHARACTER),
                    (b'#', _) => {
                        self.advance(-1);
                        while self.cursor.more && matches!(self.cursor.current, 9 | 32) {
                            self.advance(-1);
                        }
                        if self.cursor.line_end {
                            self.set(DEFAULT);
                        }
                    }
                    _ if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(self.cursor.current as u8)) => {
                        self.set(OPERATOR)
                    }
                    _ => {}
                }
            }
            self.advance(-1);
        }
    }
}

unsafe fn notex_asy_lex(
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

unsafe fn notex_asy_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    initial_style: i32,
    fold_comment: bool,
    fold_compact: bool,
    fold_at_else: bool,
) {
    let byte_at = |position| unsafe { notex_asy_byte(accessor, position) };
    let style_at = |position| unsafe { notex_asy_style_at(accessor, position) };
    let level_at = |line| unsafe { notex_asy_level(accessor, line) };
    let drawing = |line| {
        let start = unsafe { notex_asy_line_start(accessor, line) };
        let end = unsafe { notex_asy_line_start(accessor, line + 1) } - 1;
        (start..end)
            .find(|&position| byte_at(position) != b' ')
            .is_some_and(|position| {
                [b"draw".as_slice(), b"pair", b"label"]
                    .iter()
                    .any(|prefix| {
                        prefix
                            .iter()
                            .enumerate()
                            .all(|(offset, &byte)| byte_at(position + offset as isize) == byte)
                    })
            })
    };
    let mut line = unsafe { notex_asy_line(accessor, start) };
    let mut current = if line > 0 {
        level_at(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut minimum = current;
    let mut next_level = current;
    let mut visible = false;
    let mut prior_style = initial_style;
    for position in start..end {
        let byte = byte_at(position);
        let next = byte_at(position + 1);
        let style = style_at(position);
        let next_style = style_at(position + 1);
        let line_end = byte == b'\n' || byte == b'\r' && next != b'\n';
        if fold_comment && style == COMMENT {
            if !matches!(prior_style, COMMENT | COMMENT_LINE_DOC) {
                next_level += 1;
            } else if !matches!(next_style, COMMENT | COMMENT_LINE_DOC) && !line_end {
                next_level -= 1;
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
            if drawing(line) {
                let before = line > 0 && drawing(line - 1);
                let after = drawing(line + 1);
                if !before && after {
                    next_level += 1;
                } else if before && !after {
                    next_level -= 1;
                }
            }
            let level = if fold_at_else { minimum } else { current };
            let mut combined = level | (next_level << 16);
            if !visible && fold_compact {
                combined |= FOLD_WHITE;
            }
            if level < next_level {
                combined |= FOLD_HEADER;
            }
            if combined != level_at(line) {
                unsafe { notex_asy_set_level(accessor, line, combined) };
            }
            line += 1;
            current = next_level;
            minimum = current;
            visible = false;
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
        prior_style = style;
    }
}
