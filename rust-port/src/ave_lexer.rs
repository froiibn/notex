//! Avenue lexer based on the vendored Lexilla implementation.
//! Original author Alexey Yutkin. Copyright 1998–2002 Neil Hodgson.
//! See lexilla/License.txt.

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
const WORD: i32 = 3;
const STRING: i32 = 6;
const ENUM: i32 = 7;
const STRING_EOL: i32 = 8;
const IDENTIFIER: i32 = 9;
const OPERATOR: i32 = 10;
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

unsafe fn notex_ave_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_ave_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_ave_reset_line(context: *mut c_void, accessor: *mut c_void) {
    let position = unsafe { &*context.cast::<StyleContext>() }.current_pos;
    let accessor = unsafe { styler(accessor) };
    let line = accessor.get_line(position as isize);
    accessor.set_line_state(line, 0);
}

unsafe fn notex_ave_word(context: *mut c_void, words: *const c_void) -> i32 {
    let mut buffer = [0u8; 100];
    unsafe { (*context.cast::<StyleContext>()).get_current_lowered_into(buffer.as_mut_ptr(), buffer.len()) };
    // SCE_AVE_WORD, SCE_AVE_WORD2 ... SCE_AVE_WORD6
    const STYLES: [i32; 6] = [WORD, 12, 13, 14, 15, 16];
    let words = words.cast::<*const WordList>();
    for (index, style) in STYLES.into_iter().enumerate() {
        if unsafe { &**words.add(index) }.in_list_cstr(&buffer) {
            return style;
        }
    }
    IDENTIFIER
}

unsafe fn notex_ave_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_ave_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a char.
    i32::from(unsafe { styler(accessor) }.style_at(position) as i8)
}

unsafe fn notex_ave_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_ave_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_ave_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

fn lex_ave(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let style = crate::lexer_initial_style::notex_lexer_initial_style(0, style);
    let styler: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
    let mut cursor = snapshot(&context);
    unsafe { notex_ave_lex((&raw mut context).cast(), styler.cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_ave(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_ave_fold(accessor.cast(), first, first + length, compact) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 19, // SCLEX_AVE
    name: c"ave",
    create: Create::Functions { lexer: lex_ave, folder: Some(fold_ave), classes: &[] },
    word_list_descriptions: None,
};

fn word_start(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn word(byte: u8) -> bool {
    word_start(byte) || byte == b'.'
}

struct Lexer<'a> {
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_ave_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_ave_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_ave_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
        while self.cursor.more {
            if self.cursor.line_end {
                unsafe { notex_ave_reset_line(self.context, self.accessor) };
            }
            if self.cursor.line_start && self.cursor.state == STRING {
                self.set(STRING);
            }
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            match self.cursor.state {
                OPERATOR => self.set(DEFAULT),
                NUMBER if !byte.is_ascii_alphanumeric() && byte != b'.' => self.set(DEFAULT),
                ENUM if !word_start(byte) => self.set(DEFAULT),
                IDENTIFIER if !word_start(byte) => {
                    let style = unsafe { notex_ave_word(self.context, self.words) };
                    if style != IDENTIFIER {
                        self.change(style);
                    }
                    self.set(DEFAULT);
                }
                COMMENT if self.cursor.line_end => self.set(DEFAULT),
                STRING if byte == b'"' => self.advance(DEFAULT),
                STRING if self.cursor.line_end => {
                    self.change(STRING_EOL);
                    self.advance(DEFAULT);
                }
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                match (byte, next) {
                    (b'0'..=b'9', _) | (b'.', b'0'..=b'9') => self.set(NUMBER),
                    _ if word_start(byte) => self.set(IDENTIFIER),
                    (b'"', _) => self.set(STRING),
                    (b'\'', _) => {
                        self.set(COMMENT);
                        self.advance(-1);
                    }
                    _ if b"*/-+()={}[];<>,.".contains(&(self.cursor.current as u8)) => {
                        self.set(OPERATOR);
                    }
                    (b'#', _) => {
                        self.set(ENUM);
                        self.advance(-1);
                    }
                    _ => {}
                }
            }
            self.advance(-1);
        }
    }
}

unsafe fn notex_ave_lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
) {
    Lexer {
        context,
        accessor,
        cursor: unsafe { &mut *cursor },
        words,
    }
    .lex();
}

unsafe fn notex_ave_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    compact: bool,
) {
    let byte_at = |position| unsafe { notex_ave_byte(accessor, position) };
    let mut line = unsafe { notex_ave_line(accessor, start) };
    let mut previous = unsafe { notex_ave_level(accessor, line) } & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    for position in start..end {
        let byte = byte_at(position).to_ascii_lowercase();
        match unsafe { notex_ave_style_at(accessor, position) } {
            WORD if matches!(byte, b't' | b'f' | b'w' | b'e') => {
                let mut token = [0; 6];
                let mut length = 0;
                for (index, output) in token.iter_mut().enumerate() {
                    let byte = byte_at(position + index as isize).to_ascii_lowercase();
                    if !word(byte) {
                        break;
                    }
                    *output = byte;
                    length += 1;
                }
                current += match &token[..length] {
                    b"then" | b"for" | b"while" => 1,
                    b"end" | b"elseif" => -1,
                    _ => 0,
                };
            }
            OPERATOR if matches!(byte, b'{' | b'(') => current += 1,
            OPERATOR if matches!(byte, b'}' | b')') => current -= 1,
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
            if level != unsafe { notex_ave_level(accessor, line) } {
                unsafe { notex_ave_set_level(accessor, line, level) };
            }
            line += 1;
            previous = current;
            visible = false;
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
    }
    let flags = unsafe { notex_ave_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_ave_set_level(accessor, line, previous | flags) };
}
