//! Bullant lexer based on the vendored Lexilla implementation.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range},
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const STRING_EOL: i32 = 12;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

// The native adapter's callbacks over the Rust lexer runtime; `accessor` is an
// `Accessor` and `words` a `WordList`.
#[inline]
unsafe fn styler<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_bullant_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_bullant_lead_byte(accessor: *mut c_void, byte: u8) -> bool {
    unsafe { styler(accessor) }.is_lead_byte(byte)
}

unsafe fn notex_bullant_segment(accessor: *mut c_void) -> isize {
    unsafe { styler(accessor) }.get_start_segment() as isize
}

unsafe fn notex_bullant_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_bullant_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_bullant_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

unsafe fn notex_bullant_paint(accessor: *mut c_void, end: isize, style: i32) {
    let accessor = unsafe { styler(accessor) };
    if end as usize > accessor.get_start_segment() {
        accessor.colour_to((end - 1) as usize, style);
    }
}

unsafe fn notex_bullant_keyword(words: *const c_void, word: *const u8) -> bool {
    let word = unsafe { CStr::from_ptr(word.cast()) }.to_bytes();
    unsafe { &*words.cast::<WordList>() }.in_list_cstr(word)
}

fn lex_bullant(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    accessor.start_at(start);
    accessor.start_segment(start);
    let first = start as isize;
    let fold = accessor.get_property_int(b"fold", 0) != 0;
    let keywords: *const WordList = words[0];
    let accessor: *mut Accessor = accessor;
    unsafe { notex_bullant_lex(accessor.cast(), first, first + length, style, keywords.cast(), fold) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 27, // SCLEX_BULLANT
    name: c"bullant",
    create: Create::Functions { lexer: lex_bullant, folder: None, classes: &[] },
    word_list_descriptions: Some(&[c"Keywords"]),
};

struct Document(*mut c_void);

impl Document {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_bullant_byte(self.0, position) }
    }

    fn paint(&self, end: isize, style: i32) {
        unsafe { notex_bullant_paint(self.0, end, style) };
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { notex_bullant_level(self.0, line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        unsafe { notex_bullant_set_level(self.0, line, level) };
    }

    fn classify(&self, end: isize, words: *const c_void) -> i32 {
        let start = unsafe { notex_bullant_segment(self.0) };
        let mut token = [0; 31];
        let mut length = 0;
        for (out, position) in token[..30].iter_mut().zip(start..end) {
            *out = self.byte(position).to_ascii_lowercase();
            length += 1;
        }
        if token[0].is_ascii_digit() || token[0] == b'.' {
            self.paint(end, NUMBER);
            0
        } else if unsafe { notex_bullant_keyword(words, token.as_ptr()) } {
            self.paint(end, WORD);
            match &token[..length] {
                b"end" => -1,
                b"method" | b"case" | b"class" | b"debug" | b"test" | b"if" | b"lock"
                | b"transaction" | b"trap" | b"until" | b"while" => 1,
                _ => 0,
            }
        } else {
            self.paint(end, IDENTIFIER);
            0
        }
    }
}

fn word_start(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn operator(byte: u8) -> bool {
    b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&byte)
}

unsafe fn notex_bullant_lex(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    mut state: i32,
    words: *const c_void,
    fold: bool,
) {
    let document = Document(accessor);
    let mut line = unsafe { notex_bullant_line(accessor, start) };
    let mut previous_level = document.level(line) & FOLD_MASK;
    let mut level = previous_level;
    let mut visible = false;
    let mut end_found = false;
    let mut previous = b' ';
    if state == STRING_EOL {
        state = DEFAULT;
    }
    let mut position = start;
    let mut next = document.byte(start);
    while position < end {
        let mut byte = next;
        next = document.byte(position + 1);
        if byte == b'\n' || byte == b'\r' && next != b'\n' {
            end_found = false;
            if state == STRING_EOL {
                document.paint(position + 1, state);
                state = DEFAULT;
            }
            if fold {
                let mut saved = previous_level;
                if !visible {
                    saved |= FOLD_WHITE;
                }
                if visible && level > previous_level {
                    saved |= FOLD_HEADER;
                }
                document.set_level(line, saved);
                line += 1;
                previous_level = level;
            }
            visible = false;
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
        if unsafe { notex_bullant_lead_byte(accessor, byte) } {
            previous = b' ';
            next = document.byte(position + 2);
            position += 2;
            continue;
        }

        match state {
            DEFAULT => {
                state = match byte {
                    b'@' if next == b'o'
                        && document.byte(position + 2) == b'f'
                        && document.byte(position + 3) == b'f' =>
                    {
                        COMMENT
                    }
                    b'#' => COMMENT_LINE,
                    b'"' => STRING,
                    b'\'' => CHARACTER,
                    _ if word_start(byte) => IDENTIFIER,
                    _ if operator(byte) => {
                        document.paint(position, DEFAULT);
                        document.paint(position + 1, OPERATOR);
                        DEFAULT
                    }
                    _ => DEFAULT,
                };
                if state != DEFAULT {
                    document.paint(position, DEFAULT);
                }
            }
            IDENTIFIER if !word_start(byte) && byte != b'.' => {
                let change = document.classify(position, words);
                state = match byte {
                    b'#' => COMMENT_LINE,
                    b'"' => STRING,
                    b'\'' => CHARACTER,
                    _ if operator(byte) => {
                        document.paint(position + 1, OPERATOR);
                        DEFAULT
                    }
                    _ => DEFAULT,
                };
                if !end_found {
                    level += change;
                }
                end_found |= change == -1;
            }
            COMMENT if (byte, next) == (b'@', b'o') && document.byte(position + 2) == b'n' => {
                document.paint(position + 3, state);
                state = DEFAULT;
                position += 2;
            }
            COMMENT_LINE if matches!(byte, b'\r' | b'\n') => {
                end_found = false;
                document.paint(position, state);
                state = DEFAULT;
            }
            STRING | CHARACTER => {
                let invalid = if state == STRING {
                    !matches!(byte, b'\\' | b'"') && matches!(next, b'\r' | b'\n')
                } else {
                    matches!(byte, b'\r' | b'\n') && previous != b'\\'
                };
                if invalid {
                    end_found = false;
                    document.paint(position, STRING_EOL);
                    state = STRING_EOL;
                } else if byte == b'\\' && matches!(next, b'"' | b'\'' | b'\\') {
                    position += 1;
                    byte = next;
                    next = document.byte(position + 1);
                } else if (state == STRING && byte == b'"') || (state == CHARACTER && byte == b'\'')
                {
                    document.paint(position + 1, state);
                    state = DEFAULT;
                }
            }
            _ => {}
        }
        previous = byte;
        position += 1;
    }
    document.paint(end, state);
    if fold {
        document.set_level(line, previous_level | (document.level(line) & !FOLD_MASK));
    }
}
