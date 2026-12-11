//! Scriptol styling based on the vendored Lexilla lexer. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor as Styler,
    module::{Create, Keywords, LexerModule, valid_range},
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT_LINE: i32 = 2;
const PERSISTENT: i32 = 3;
const CSTYLE: i32 = 4;
const COMMENT_BLOCK: i32 = 5;
const NUMBER: i32 = 6;
const STRING: i32 = 7;
const CHARACTER: i32 = 8;
const STRING_EOL: i32 = 9;
const KEYWORD: i32 = 10;
const OPERATOR: i32 = 11;
const IDENTIFIER: i32 = 12;
const TRIPLE: i32 = 13;
const CLASS_NAME: i32 = 14;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

// The native adapter's callbacks over the Rust lexer runtime; `accessor` is a
// runtime `Accessor` (`Styler` here) and `words` a `WordList`.
#[inline]
unsafe fn styler<'a>(accessor: *mut c_void) -> &'a mut Styler {
    unsafe { &mut *accessor.cast::<Styler>() }
}

unsafe fn notex_scriptol_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_scriptol_lead(accessor: *mut c_void, byte: u8) -> bool {
    unsafe { styler(accessor) }.is_lead_byte(byte)
}

unsafe fn notex_scriptol_start(accessor: *mut c_void, position: isize) {
    let accessor = unsafe { styler(accessor) };
    accessor.start_at(position as usize);
    accessor.start_segment(position as usize);
}

unsafe fn notex_scriptol_paint(accessor: *mut c_void, position: isize, style: i32) {
    unsafe { styler(accessor) }.colour_to(position as usize, style);
}

unsafe fn notex_scriptol_word(words: *const c_void, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &*words.cast::<WordList>() }.in_list_cstr(token)
}

unsafe fn notex_scriptol_style(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a char.
    i32::from(unsafe { styler(accessor) }.style_at(position) as i8)
}

unsafe fn notex_scriptol_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_scriptol_line_start(accessor: *mut c_void, line: isize) -> isize {
    unsafe { styler(accessor) }.line_start(line)
}

unsafe fn notex_scriptol_indent(accessor: *mut c_void, line: isize) -> i32 {
    let mut flags = 0;
    let mut is_comment = |styler: &mut Styler, position: isize, length: isize| unsafe {
        notex_scriptol_is_comment((styler as *mut Styler).cast(), position, length)
    };
    unsafe { styler(accessor) }.indent_amount(line, Some(&mut flags), Some(&mut is_comment))
}

unsafe fn notex_scriptol_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

fn lex_scriptol(start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let keywords: *const WordList = words[0];
    let accessor: *mut Styler = accessor;
    unsafe { notex_scriptol_lex(accessor.cast(), keywords.cast(), first, first + length, initial) };
}

fn fold_scriptol(start: usize, length: isize, initial: i32, _: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let accessor: *mut Styler = accessor;
    unsafe { notex_scriptol_fold(accessor.cast(), first, first + length, initial) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 33, // SCLEX_SCRIPTOL
    name: c"scriptol",
    create: Create::Functions { lexer: lex_scriptol, folder: Some(fold_scriptol), classes: &[] },
    word_list_descriptions: None,
};

fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_')
}

fn operator(byte: u8) -> bool {
    b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&byte)
}

fn quote(byte: u8) -> bool {
    matches!(byte, b'\'' | b'"')
}

fn line_end(byte: u8, next: u8) -> bool {
    byte == b'\n' || byte == b'\r' && next != b'\n'
}

#[derive(Clone, Copy)]
struct Accessor(*mut c_void);

impl Accessor {
    fn byte(self, position: isize) -> u8 {
        unsafe { notex_scriptol_byte(self.0, position) }
    }

    fn style(self, position: isize) -> i32 {
        unsafe { notex_scriptol_style(self.0, position) }
    }

    fn rewind(self, mut position: isize, mut initial: i32) -> (isize, isize, i32) {
        let mut line = unsafe { notex_scriptol_line(self.0, position) };
        if position > 0 && line > 0 {
            line -= 1;
            position = unsafe { notex_scriptol_line_start(self.0, line) };
            initial = if position == 0 {
                DEFAULT
            } else {
                self.style(position - 1)
            };
        }
        (position, line, initial & 31)
    }
}

struct Lexer {
    accessor: Accessor,
    words: *const c_void,
    segment: isize,
    previous_word: [u8; 31],
}

impl Lexer {
    fn paint(&mut self, position: isize, style: i32) {
        unsafe { notex_scriptol_paint(self.accessor.0, position, style) };
        self.segment = position + 1;
    }

    fn classify(&mut self, end: isize) {
        let start = self.segment;
        let mut token = [0; 31];
        for (slot, position) in token[..30].iter_mut().zip(start..=end) {
            *slot = self.accessor.byte(position);
        }
        let style = if self.previous_word.starts_with(b"class\0") {
            CLASS_NAME
        } else if self.accessor.byte(start).is_ascii_digit() {
            NUMBER
        } else if unsafe { notex_scriptol_word(self.words, token.as_ptr()) } {
            KEYWORD
        } else {
            for position in start..=end {
                if self.accessor.byte(position) == b'.' {
                    self.paint(position - 1, IDENTIFIER);
                    self.paint(position, OPERATOR);
                }
            }
            IDENTIFIER
        };
        self.paint(end, style);
        self.previous_word = token;
    }
}

unsafe fn notex_scriptol_lex(
    handle: *mut c_void,
    words: *const c_void,
    start: isize,
    end: isize,
    initial: i32,
) {
    let accessor = Accessor(handle);
    let (mut position, _, mut state) = accessor.rewind(start, initial);
    unsafe { notex_scriptol_start(handle, position) };
    if start == end {
        return;
    }
    let mut lexer = Lexer {
        accessor,
        words,
        segment: position,
        previous_word: [0; 31],
    };
    let mut string_type = b'"';
    let mut previous = b' ';
    let mut previous2 = b' ';
    let mut next = accessor.byte(position);
    while position < end {
        let mut byte = next;
        next = accessor.byte(position + 1);
        if line_end(byte, next) && matches!(state, DEFAULT | TRIPLE | COMMENT_BLOCK) {
            lexer.paint(position, state);
        }
        if unsafe { notex_scriptol_lead(handle, byte) } {
            next = accessor.byte(position + 2);
            previous = b' ';
            previous2 = b' ';
            position += 2;
            continue;
        }
        if state == STRING_EOL && !matches!(byte, b'\r' | b'\n') {
            lexer.paint(position - 1, state);
            state = DEFAULT;
        }
        let from_default = state == DEFAULT;
        let starts_string = quote(byte) && (from_default || state == KEYWORD);
        if state == KEYWORD && !word_byte(byte) {
            lexer.classify(position - 1);
            state = match (byte, next) {
                (b'`', b'`') => PERSISTENT,
                (b'`', _) => COMMENT_LINE,
                _ => DEFAULT,
            };
            if !starts_string && state == DEFAULT && operator(byte) {
                lexer.paint(position, OPERATOR);
            }
            if starts_string {
                lexer.paint(position - 1, DEFAULT);
            }
        } else if state == DEFAULT {
            if word_byte(byte) {
                lexer.paint(position - 1, DEFAULT);
                state = KEYWORD;
            } else if byte == b'`' {
                lexer.paint(position - 1, DEFAULT);
                state = COMMENT_LINE;
            } else if byte == b'/' {
                lexer.paint(position - 1, DEFAULT);
                state = match next {
                    b'/' => CSTYLE,
                    b'*' => COMMENT_BLOCK,
                    _ => DEFAULT,
                };
            } else if starts_string {
                lexer.paint(position - 1, DEFAULT);
            } else if operator(byte) {
                lexer.paint(position - 1, DEFAULT);
                lexer.paint(position, OPERATOR);
            }
        } else {
            match state {
                COMMENT_LINE | PERSISTENT | CSTYLE if matches!(byte, b'\r' | b'\n') => {
                    lexer.paint(position - 1, state);
                    state = DEFAULT;
                }
                COMMENT_BLOCK if previous == b'*' && byte == b'/' => {
                    lexer.paint(position, state);
                    state = DEFAULT;
                }
                STRING | CHARACTER => {
                    if matches!(byte, b'\r' | b'\n') && previous != b'\\' {
                        lexer.paint(position - 1, state);
                        state = STRING_EOL;
                    } else if byte == b'\\' && (quote(next) || next == b'\\') {
                        position += 1;
                        byte = next;
                        next = accessor.byte(position + 1);
                    } else if quote(byte) && byte == string_type {
                        lexer.paint(position, state);
                        state = DEFAULT;
                    }
                }
                TRIPLE if quote(byte) && byte == previous && byte == previous2 => {
                    lexer.paint(position, state);
                    state = DEFAULT;
                }
                _ => {}
            }
        }
        if starts_string {
            state = if byte == next && byte == accessor.byte(position + 2) {
                position += 2;
                byte = b' ';
                previous = b' ';
                next = accessor.byte(position + 1);
                TRIPLE
            } else {
                if from_default {
                    string_type = byte;
                }
                STRING
            };
        }
        previous2 = previous;
        previous = byte;
        position += 1;
    }
    if state == KEYWORD {
        lexer.classify(end - 1);
    } else {
        lexer.paint(end - 1, state);
    }
}

unsafe fn notex_scriptol_is_comment(
    handle: *mut c_void,
    position: isize,
    length: isize,
) -> bool {
    let accessor = Accessor(handle);
    length > 0
        && (accessor.byte(position) == b'`'
            || length > 1
                && accessor.byte(position) == b'/'
                && matches!(accessor.byte(position + 1), b'/' | b'*'))
}

unsafe fn notex_scriptol_fold(
    handle: *mut c_void,
    start: isize,
    end: isize,
    initial: i32,
) {
    let accessor = Accessor(handle);
    let (start, mut line, state) = accessor.rewind(start, initial);
    let indent = |line| unsafe { notex_scriptol_indent(handle, line) };
    let mut current = indent(line);
    if state == TRIPLE {
        current |= FOLD_WHITE;
    }
    for position in start..end {
        let byte = accessor.byte(position);
        if !line_end(byte, accessor.byte(position + 1)) {
            continue;
        }
        let mut next = indent(line + 1);
        if accessor.style(position) & 31 == TRIPLE {
            next |= FOLD_WHITE;
        }
        let mut level = current;
        if current & FOLD_WHITE == 0 {
            let indent_level = current & FOLD_MASK;
            if indent_level < next & FOLD_MASK
                || next & FOLD_WHITE != 0 && indent_level < indent(line + 2) & FOLD_MASK
            {
                level |= FOLD_HEADER;
            }
        }
        unsafe { notex_scriptol_set_level(handle, line, level) };
        line += 1;
        current = next;
    }
}
