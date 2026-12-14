//! DMIS lexer based on the vendored Lexilla implementation.
//! Copyright 1998–2005 Neil Hodgson and 2013–2014 Andreas Tscharner.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::Lexer as LexerInterface,
    module::{Create, LexerModule, valid_range},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_char, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const STRING: i32 = 2;
const NUMBER: i32 = 3;
const KEYWORD: i32 = 4;
const LABEL: i32 = 9;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_end: bool,
    more: bool,
}

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a `StyleContext`, a lexer runtime `Accessor` (Lexilla's
// `LexAccessor`) and the lexer's array of six `WordList` objects.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
        next: context.ch_next,
        state: context.state,
        line_end: context.at_line_end,
        more: context.more(),
    }
}

unsafe fn accessor_of<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn list<'a>(words: *const c_void, slot: usize) -> &'a WordList {
    unsafe { &*words.cast::<WordList>().add(slot) }
}

unsafe fn notex_dmis_advance(context: *mut c_void, cursor: *mut Cursor) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    context.forward();
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_dmis_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_dmis_word(context: *mut c_void, words: *const c_void, if_line: *mut bool) -> i32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut buffer = [0u8; 100];
    unsafe { context.get_current_into(buffer.as_mut_ptr(), buffer.len() - 1) };
    for ch in buffer.iter_mut().take_while(|ch| **ch != 0) {
        if ch.is_ascii_lowercase() {
            *ch -= b'a' - b'A';
        }
    }
    // SCE_DMIS_MINORWORD, MAJORWORD, UNSUPPORTED_MAJOR and UNSUPPORTED_MINOR.
    let mut style = if unsafe { list(words, 1) }.in_list_cstr(&buffer) { 6 } else { KEYWORD };
    if unsafe { list(words, 0) }.in_list_cstr(&buffer) {
        unsafe { *if_line = CStr::from_bytes_until_nul(&buffer).is_ok_and(|word| word == c"IF") };
        style = 5;
    }
    if unsafe { list(words, 2) }.in_list_cstr(&buffer) {
        style = 7;
    }
    if unsafe { list(words, 3) }.in_list_cstr(&buffer) {
        style = 8;
    }
    style
}

unsafe fn notex_dmis_fold_delta(words: *const c_void, token: *const u8) -> i32 {
    let word = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    i32::from(unsafe { list(words, 4) }.in_list_cstr(word)) - i32::from(unsafe { list(words, 5) }.in_list_cstr(word))
}

unsafe fn notex_dmis_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_dmis_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { accessor_of(accessor) }.style_at(position) as i8)
}

unsafe fn notex_dmis_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_dmis_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_dmis_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_dmis_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_dmis_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self) {
        unsafe { notex_dmis_advance(self.context, self.cursor) };
    }

    fn lex(&mut self) {
        let mut if_line = false;
        while self.cursor.more {
            if self.cursor.line_end {
                if_line = false;
            }
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            match self.cursor.state {
                DEFAULT => match (byte, next) {
                    (b'$', b'$') => {
                        self.set(COMMENT);
                        self.advance();
                    }
                    (b'\'', _) => self.set(STRING),
                    (b'0'..=b'9', _) | (b'+' | b'-', b'0'..=b'9') => self.set(NUMBER),
                    (b'(', _) if !if_line => self.set(LABEL),
                    _ if self.cursor.current >= 0x80
                        || byte.is_ascii_alphabetic()
                        || byte == b'-' =>
                    {
                        self.set(KEYWORD);
                    }
                    _ => {}
                },
                COMMENT if self.cursor.line_end => self.set(DEFAULT),
                STRING if byte == b'\'' => self.set(DEFAULT),
                NUMBER if !byte.is_ascii_digit() && !b".-+eE".contains(&byte) => self.set(DEFAULT),
                KEYWORD if !byte.is_ascii_alphabetic() => {
                    let style =
                        unsafe { notex_dmis_word(self.context, self.words, &raw mut if_line) };
                    if style != KEYWORD {
                        self.change(style);
                    }
                    self.set(if byte == b'(' && !if_line {
                        LABEL
                    } else {
                        DEFAULT
                    });
                }
                LABEL if byte == b')' => self.set(DEFAULT),
                _ => {}
            }
            self.advance();
        }
    }
}

unsafe fn notex_dmis_lex(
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

unsafe fn notex_dmis_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    words: *const c_void,
) {
    let byte_at = |position| unsafe { notex_dmis_byte(accessor, position) };
    let mut line = unsafe { notex_dmis_line(accessor, start) };
    let mut previous = unsafe { notex_dmis_level(accessor, line) } & FOLD_MASK;
    let mut current = previous;
    let mut token = [0; 100];
    let mut length = 0;
    for position in start..end {
        let byte = byte_at(position);
        if byte.is_ascii_alphabetic() {
            if length < token.len() - 1 {
                token[length] = byte.to_ascii_uppercase();
                length += 1;
            }
        } else if length != 0 {
            let style = unsafe { notex_dmis_style_at(accessor, position) };
            if !matches!(style, COMMENT | STRING) {
                token[length] = 0;
                current += unsafe { notex_dmis_fold_delta(words, token.as_ptr()) };
            }
            length = 0;
        }
        if byte == b'\n' || byte == b'\r' && byte_at(position + 1) != b'\n' || position == end - 1 {
            let mut level = previous;
            if current > previous {
                level |= FOLD_HEADER;
            }
            if level != unsafe { notex_dmis_level(accessor, line) } {
                unsafe { notex_dmis_set_level(accessor, line, level) };
            }
            line += 1;
            previous = current;
        }
    }
}

/// The adapter's `DmisLexer` (a `DefaultLexer`).
#[derive(Default)]
struct DmisLexer {
    words: [WordList; 6],
}

impl LexerInterface for DmisLexer {
    fn property_names(&mut self) -> *const c_char {
        std::ptr::null()
    }
    fn property_type(&mut self, _: &[u8]) -> i32 {
        -1
    }
    fn describe_property(&mut self, _: &[u8]) -> *const c_char {
        std::ptr::null()
    }
    fn property_set(&mut self, _: &[u8], _: &[u8]) -> Position {
        -1
    }
    fn property_get(&mut self, _: &[u8]) -> *const c_char {
        std::ptr::null()
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        c"DMIS Major Words\nDMIS Minor Words\nUnsupported DMIS Major Words\nUnsupported DMIS Minor Words\nKeywords for code folding start\nCorresponding keywords for code folding end\n".as_ptr()
    }
    fn word_list_set(&mut self, n: i32, list: &[u8]) -> Position {
        let Some(words) = usize::try_from(n).ok().and_then(|n| self.words.get_mut(n)) else {
            return -1;
        };
        words.clear();
        words.set(list, false);
        0
    }
    fn lex(&mut self, start: usize, length: Position, style: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if !valid_range(start, length, accessor.length()) {
            return;
        }
        let mut context = unsafe { StyleContext::new(start, length as usize, style, &mut accessor) };
        let mut cursor = snapshot(&context);
        let words: *const WordList = self.words.as_ptr();
        unsafe { notex_dmis_lex((&raw mut context).cast(), &mut cursor, words.cast()) };
        context.complete();
    }
    fn fold(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if !valid_range(start, length, accessor.length()) {
            return;
        }
        let first = start as isize;
        let words: *const WordList = self.words.as_ptr();
        let accessor: *mut Accessor = &mut accessor;
        unsafe { notex_dmis_fold(accessor.cast(), first, first + length, words.cast()) };
    }
    fn get_name(&mut self) -> *const c_char {
        c"DMIS".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        114 // SCLEX_DMIS
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    crate::lexlib::lexer::into_raw(Box::new(DmisLexer::default()))
}

pub static MODULE: LexerModule = LexerModule {
    language: 114, // SCLEX_DMIS
    name: c"DMIS",
    create: Create::Factory(factory),
    word_list_descriptions: Some(&[
        c"DMIS Major Words",
        c"DMIS Minor Words",
        c"Unsupported DMIS Major Words",
        c"Unsupported DMIS Minor Words",
        c"Keywords for code folding start",
        c"Corresponding keywords for code folding end",
    ]),
};
