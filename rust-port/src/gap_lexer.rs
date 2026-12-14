//! GAP lexer based on the vendored Lexilla implementation.
//! Original copyright 2007 Istvan Szollosi. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const IDENTIFIER: i32 = 1;
const KEYWORD: i32 = 2;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const OPERATOR: i32 = 8;
const COMMENT: i32 = 9;
const NUMBER: i32 = 10;
const STRING_EOL: i32 = 11;
const FOLD_MASK: i32 = 0x0fff;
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

unsafe fn notex_gap_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_gap_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_gap_word(context: *mut c_void, words: *const c_void) -> i32 {
    let mut buffer = [0u8; 1000];
    unsafe { (*context.cast::<StyleContext>()).get_current_into(buffer.as_mut_ptr(), buffer.len()) };
    let words = words.cast::<*const WordList>();
    for index in 0..4 {
        if unsafe { &**words.add(index) }.in_list_cstr(&buffer) {
            return KEYWORD + index as i32;
        }
    }
    IDENTIFIER
}

unsafe fn notex_gap_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_gap_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a char.
    i32::from(unsafe { styler(accessor) }.style_at(position) as i8)
}

unsafe fn notex_gap_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_gap_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_gap_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

fn lex_gap(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let style = crate::lexer_initial_style::notex_lexer_initial_style(1, style);
    let accessor: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, accessor) };
    let mut cursor = snapshot(&context);
    unsafe { notex_gap_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_gap(start: usize, length: isize, initial_style: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_gap_fold(accessor.cast(), first, first + length, initial_style) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 81, // SCLEX_GAP
    name: c"gap",
    create: Create::Functions { lexer: lex_gap, folder: Some(fold_gap), classes: &[] },
    word_list_descriptions: Some(&[
        c"Keywords 1",
        c"Keywords 2",
        c"Keywords 3 (unused)",
        c"Keywords 4 (unused)",
    ]),
};

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

fn word_start(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn word(byte: u8) -> bool {
    word_start(byte) || byte == b'.'
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_gap_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_gap_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_gap_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
        while self.cursor.more {
            if self.cursor.line_start && matches!(self.cursor.state, STRING | CHARACTER) {
                self.set(self.cursor.state);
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
                NUMBER if !byte.is_ascii_digit() => {
                    if byte == b'\\' {
                        if !self.cursor.line_end && !next.is_ascii_digit() {
                            self.advance(-1);
                            self.change(IDENTIFIER);
                        }
                    } else if byte.is_ascii_alphabetic() || byte == b'_' {
                        self.change(IDENTIFIER);
                    } else {
                        self.set(DEFAULT);
                    }
                }
                IDENTIFIER if !word_start(self.cursor.current as u8) && byte != b'$' => {
                    if byte == b'\\' {
                        self.advance(-1);
                    } else {
                        let style = unsafe { notex_gap_word(self.context, self.words) };
                        if style != IDENTIFIER {
                            self.change(style);
                        }
                        self.set(DEFAULT);
                    }
                }
                COMMENT if self.cursor.line_end => self.set(DEFAULT),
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
                STRING_EOL if self.cursor.line_start => self.set(DEFAULT),
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                match byte {
                    _ if b"+-*/^,!.=<>();[]{}:".contains(&(self.cursor.current as u8)) => {
                        self.set(OPERATOR)
                    }
                    b'0'..=b'9' => self.set(NUMBER),
                    b'\\' => {
                        self.set(IDENTIFIER);
                        self.advance(-1);
                    }
                    b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' | b'~' => self.set(IDENTIFIER),
                    b'#' => self.set(COMMENT),
                    b'"' => self.set(STRING),
                    b'\'' => self.set(CHARACTER),
                    _ => {}
                }
            }
            self.advance(-1);
        }
    }
}

unsafe fn notex_gap_lex(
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

unsafe fn notex_gap_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    initial_style: i32,
) {
    let byte_at = |position| unsafe { notex_gap_byte(accessor, position) };
    let style_at = |position| unsafe { notex_gap_style_at(accessor, position) };
    let mut line = unsafe { notex_gap_line(accessor, start) };
    let mut previous = unsafe { notex_gap_level(accessor, line) } & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    let mut token_start = 0;
    let mut prior_style = initial_style;
    for position in start..end {
        let byte = byte_at(position);
        let next = byte_at(position + 1);
        let style = style_at(position);
        if prior_style != KEYWORD && style == KEYWORD {
            token_start = position;
        }
        if prior_style == KEYWORD && word(byte) && !word(next) {
            let mut token = [0; 9];
            let mut length = 0;
            for (index, output) in token.iter_mut().enumerate() {
                let offset = token_start + index as isize;
                if offset > position {
                    break;
                }
                let value = byte_at(offset);
                if value == 0 {
                    break;
                }
                *output = value;
                length += 1;
            }
            current += match &token[..length] {
                b"function" | b"do" | b"if" | b"repeat" => 1,
                b"end" | b"od" | b"fi" | b"until" => -1,
                _ => 0,
            };
        }
        if byte == b'\n' || byte == b'\r' && next != b'\n' {
            let mut level = previous;
            if current > previous && visible {
                level |= FOLD_HEADER;
            }
            if level != unsafe { notex_gap_level(accessor, line) } {
                unsafe { notex_gap_set_level(accessor, line, level) };
            }
            line += 1;
            previous = current;
            visible = false;
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
        prior_style = style;
    }
    let flags = unsafe { notex_gap_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_gap_set_level(accessor, line, previous | flags) };
}
