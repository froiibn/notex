//! DMAP lexer based on the vendored Lexilla implementation.
//! Original author Mark Robinson, based on Chuan-jian Shen's Fortran lexer.
//! Copyright 1998–2001 Neil Hodgson. See lexilla/License.txt.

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
const STRING_SINGLE: i32 = 3;
const STRING_DOUBLE: i32 = 4;
const STRING_EOL: i32 = 5;
const OPERATOR: i32 = 6;
const IDENTIFIER: i32 = 7;
const WORD: i32 = 8;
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
    position: isize,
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
        position: context.current_pos as isize,
    }
}

unsafe fn accessor_of<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_dmap_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_dmap_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_dmap_word(context: *mut c_void, words: *const c_void) -> i32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut buffer = [0u8; 100];
    unsafe { context.get_current_lowered_into(buffer.as_mut_ptr(), buffer.len()) };
    let words = words.cast::<*const WordList>();
    for index in 0..3 {
        if unsafe { &**words.add(index) }.in_list_cstr(&buffer) {
            return WORD + index as i32;
        }
    }
    IDENTIFIER
}

unsafe fn notex_dmap_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_dmap_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { accessor_of(accessor) }.style_at(position) as i8)
}

unsafe fn notex_dmap_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_dmap_line_start(accessor: *mut c_void, line: isize) -> isize {
    unsafe { accessor_of(accessor) }.line_start(line)
}

unsafe fn notex_dmap_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_dmap_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'%')
}

fn fold_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.')
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_dmap_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_dmap_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_dmap_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
        let mut line_start = 0;
        while self.cursor.more {
            if self.cursor.line_start {
                line_start = self.cursor.position;
                self.set(DEFAULT);
            }
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            if self.cursor.position - line_start >= 72 || byte == b'$' {
                self.set(COMMENT);
                while !self.cursor.line_end && self.cursor.more {
                    self.advance(-1);
                }
                self.advance(-1);
                continue;
            }
            match self.cursor.state {
                OPERATOR => self.set(DEFAULT),
                NUMBER if !word(byte) && !matches!(byte, b'\'' | b'"' | b'.') => self.set(DEFAULT),
                IDENTIFIER if !word(byte) || byte == b'%' => {
                    let style = unsafe { notex_dmap_word(self.context, self.words) };
                    if style != IDENTIFIER {
                        self.change(style);
                    }
                    self.set(DEFAULT);
                }
                COMMENT if matches!(byte, b'\n' | b'\r') => self.set(DEFAULT),
                STRING_SINGLE if byte == b'\'' => {
                    self.advance(if next == b'\'' { -1 } else { DEFAULT });
                }
                STRING_SINGLE | STRING_DOUBLE if self.cursor.line_end => {
                    self.change(STRING_EOL);
                    self.advance(DEFAULT);
                }
                STRING_DOUBLE if byte == b'"' => {
                    self.advance(if next == b'"' { -1 } else { DEFAULT });
                }
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                match (byte, next) {
                    (b'$', _) => self.set(COMMENT),
                    (b'0'..=b'9', _) | (b'.' | b'-', b'0'..=b'9') => self.set(NUMBER),
                    _ if byte.is_ascii_alphanumeric() => self.set(IDENTIFIER),
                    (b'"', _) => self.set(STRING_DOUBLE),
                    (b'\'', _) => self.set(STRING_SINGLE),
                    _ if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(self.cursor.current as u8)) => {
                        self.set(OPERATOR);
                    }
                    _ => {}
                }
            }
            self.advance(-1);
        }
    }
}

unsafe fn notex_dmap_lex_start(accessor: *mut c_void, mut start: isize) -> isize {
    while start > 1 && unsafe { notex_dmap_style_at(accessor, start) } != WORD {
        start -= 1;
    }
    let line = unsafe { notex_dmap_line(accessor, start) };
    unsafe { notex_dmap_line_start(accessor, line) }
}

unsafe fn notex_dmap_lex(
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

unsafe fn notex_dmap_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    initial_style: i32,
    compact: bool,
) {
    let byte_at = |position| unsafe { notex_dmap_byte(accessor, position) };
    let style_at = |position| unsafe { notex_dmap_style_at(accessor, position) };
    let mut line = unsafe { notex_dmap_line(accessor, start) };
    let mut previous = unsafe { notex_dmap_level(accessor, line) } & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    let mut token_start = 0;
    let mut previous_word = [0; 32];
    let mut prior_style = initial_style;
    for position in start..end {
        let byte = byte_at(position);
        let next = byte_at(position + 1);
        let style = style_at(position);
        if matches!(prior_style, DEFAULT | OPERATOR | COMMENT) && style == WORD {
            token_start = position;
        }
        if style == WORD && fold_word(byte) && !fold_word(next) {
            let mut token = [0; 32];
            for (index, output) in token[..31].iter_mut().enumerate() {
                let offset = token_start + index as isize;
                if offset > position {
                    break;
                }
                let value = byte_at(offset);
                if value == 0 {
                    break;
                }
                *output = value.to_ascii_lowercase();
            }
            let word = |bytes: &[u8; 32], expected: &[u8]| {
                bytes.starts_with(expected) && bytes[expected.len()] == 0
            };
            if word(&previous_word, b"else") && word(&token, b"if")
                || word(&token, b"enddo")
                || word(&token, b"endif")
            {
                current -= 1;
            } else if word(&previous_word, b"do") && word(&token, b"while") || word(&token, b"then")
            {
                current += 1;
            }
            previous_word = token;
        }
        if byte == b'\n' || byte == b'\r' && next != b'\n' {
            let mut level = previous;
            if !visible && compact {
                level |= FOLD_WHITE;
            }
            if current > previous && visible {
                level |= FOLD_HEADER;
            }
            if level != unsafe { notex_dmap_level(accessor, line) } {
                unsafe { notex_dmap_set_level(accessor, line, level) };
            }
            line += 1;
            previous = current;
            visible = false;
            previous_word.fill(0);
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
        prior_style = style;
    }
    let flags = unsafe { notex_dmap_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_dmap_set_level(accessor, line, previous | flags) };
}

fn lex_dmap(start: usize, length: isize, _: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let pointer: *mut Accessor = accessor;
    let origin = unsafe { notex_dmap_lex_start(pointer.cast(), start as isize) };
    let end = start as isize + length;
    // `StyleAt` returns a `char`.
    let initial = i32::from(accessor.style_at(origin - 1) as i8);
    let pointer: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(origin as usize, (end - origin) as usize, initial, pointer) };
    let mut cursor = snapshot(&context);
    unsafe { notex_dmap_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_dmap(start: usize, length: isize, initial: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_dmap_fold(accessor.cast(), first, first + length, initial, compact) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 112, // SCLEX_DMAP
    name: c"DMAP",
    create: Create::Functions {
        lexer: lex_dmap,
        folder: Some(fold_dmap),
        classes: &[],
    },
    word_list_descriptions: Some(&[
        c"Primary keywords and identifiers",
        c"Intrinsic functions",
        c"Extended and user defined functions",
    ]),
};
