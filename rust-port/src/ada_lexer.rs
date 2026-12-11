//! Ada styling based on the vendored Lexilla lexer. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const WORD: i32 = 1;
const IDENTIFIER: i32 = 2;
const NUMBER: i32 = 3;
const DELIMITER: i32 = 4;
const CHARACTER: i32 = 5;
const CHARACTER_EOL: i32 = 6;
const STRING: i32 = 7;
const STRING_EOL: i32 = 8;
const LABEL: i32 = 9;
const COMMENT: i32 = 10;
const ILLEGAL: i32 = 11;

#[repr(C)]
struct Cursor {
    current: i32,
    previous: i32,
    next: i32,
    line_end: bool,
    more: bool,
}

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext`, `accessor` an `Accessor` and `words` a `WordList`.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
        previous: context.ch_prev,
        next: context.ch_next,
        line_end: context.at_line_end,
        more: context.more(),
    }
}

unsafe fn notex_ada_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_ada_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_ada_word(words: *const c_void, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &*words.cast::<WordList>() }.in_list_cstr(token)
}

unsafe fn notex_ada_set_line_state(accessor: *mut c_void, line: isize, state: bool) {
    unsafe { &mut *accessor.cast::<Accessor>() }.set_line_state(line, i32::from(state));
}

fn lex_ada(start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Accessor) {
    let size = accessor.length() as usize;
    if start > size || length < 0 || length as usize > size - start {
        return;
    }
    let styler: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, initial, styler) };
    let mut cursor = snapshot(&context);
    let accessor = unsafe { &mut *styler };
    let line = accessor.get_line(start as isize);
    let attribute = (accessor.get_line_state(line) & 1) != 0;
    let keywords: *const WordList = words[0];
    unsafe {
        notex_ada_lex((&raw mut context).cast(), styler.cast(), &mut cursor, keywords.cast(), line, attribute)
    };
    context.complete();
}

pub static MODULE: LexerModule = LexerModule {
    language: 20, // SCLEX_ADA
    name: c"ada",
    create: Create::Functions { lexer: lex_ada, folder: None, classes: &[] },
    word_list_descriptions: Some(&[c"Keywords"]),
};

fn ascii(value: i32) -> u8 {
    u8::try_from(value).unwrap_or_default()
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

fn delimiter(byte: u8) -> bool {
    b"&'()*+,-./:;<=>|".contains(&byte)
}

fn separator(byte: u8) -> bool {
    space(byte) || delimiter(byte)
}

fn valid_identifier(token: &[u8]) -> bool {
    token.first().is_some_and(u8::is_ascii_alphabetic)
        && token.last() != Some(&b'_')
        && token
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        && !token.windows(2).any(|pair| pair == b"__")
}

fn digit(byte: u8) -> Option<u8> {
    match byte.to_ascii_lowercase() {
        byte @ b'0'..=b'9' => Some(byte - b'0'),
        byte @ b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn valid_mantissa(bytes: &[u8], base: u8, allow_dot: bool) -> Option<bool> {
    let mut has_dot = false;
    let mut after_digit = false;
    for &byte in bytes {
        if digit(byte).is_some_and(|digit| digit < base) {
            after_digit = true;
        } else if after_digit && byte == b'_' {
            after_digit = false;
        } else if after_digit && byte == b'.' && allow_dot && !has_dot {
            after_digit = false;
            has_dot = true;
        } else {
            return None;
        }
    }
    after_digit.then_some(has_dot)
}

fn valid_number(bytes: &[u8]) -> bool {
    let mut pieces = bytes.splitn(3, |&byte| byte == b'#');
    let before_hash = pieces.next().unwrap_or_default();
    let (has_dot, exponent) = if let Some(mantissa) = pieces.next() {
        if valid_mantissa(before_hash, 10, false).is_none() {
            return false;
        }
        let mut base = 0u8;
        for &byte in before_hash.iter().filter(|&&byte| byte != b'_') {
            let next = u16::from(base) * 10 + u16::from(byte - b'0');
            if next > 16 {
                return false;
            }
            base = next as u8;
        }
        let Some(exponent) = pieces.next() else {
            return false;
        };
        if base < 2 {
            return false;
        }
        let Some(has_dot) = valid_mantissa(mantissa, base, true) else {
            return false;
        };
        (has_dot, exponent)
    } else {
        let end = before_hash
            .iter()
            .position(|byte| !(byte.is_ascii_digit() || matches!(byte, b'_' | b'.')))
            .unwrap_or(before_hash.len());
        let Some(has_dot) = valid_mantissa(&before_hash[..end], 10, true) else {
            return false;
        };
        (has_dot, &before_hash[end..])
    };
    match exponent {
        [] => true,
        [b'e' | b'E', b'+', digits @ ..] => valid_mantissa(digits, 10, false).is_some(),
        [b'e' | b'E', b'-', digits @ ..] => has_dot && valid_mantissa(digits, 10, false).is_some(),
        [b'e' | b'E', digits @ ..] => valid_mantissa(digits, 10, false).is_some(),
        _ => false,
    }
}

struct Lexer {
    context: *mut c_void,
    words: *const c_void,
}

impl Lexer {
    fn paint(&self, style: i32) {
        unsafe { notex_ada_state(self.context, style, true) };
    }

    fn change(&self, style: i32) {
        unsafe { notex_ada_state(self.context, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_ada_advance(self.context, cursor, style) };
    }

    fn keyword(&self, token: &mut Vec<u8>) -> bool {
        token.push(0);
        let matches = unsafe { notex_ada_word(self.words, token.as_ptr()) };
        token.pop();
        matches
    }

    fn quoted(&self, cursor: &mut Cursor, quote: u8) {
        let character = quote == b'\'';
        self.paint(if character { CHARACTER } else { STRING });
        self.advance(cursor, -1);
        if character {
            self.advance(cursor, -1);
        }
        while !cursor.line_end && ascii(cursor.current) != quote {
            self.advance(cursor, -1);
        }
        if cursor.line_end {
            self.change(if character { CHARACTER_EOL } else { STRING_EOL });
        } else {
            self.advance(cursor, DEFAULT);
        }
    }

    fn label(&self, cursor: &mut Cursor) {
        self.paint(LABEL);
        self.advance(cursor, -1);
        self.advance(cursor, -1);
        let mut word = self.read_word(cursor);
        if (ascii(cursor.current), ascii(cursor.next)) == (b'>', b'>') {
            self.advance(cursor, -1);
            self.advance(cursor, -1);
        } else {
            self.change(ILLEGAL);
        }
        if !valid_identifier(&word) || self.keyword(&mut word) {
            self.change(ILLEGAL);
        }
        self.paint(DEFAULT);
    }

    fn read_word(&self, cursor: &mut Cursor) -> Vec<u8> {
        let mut word = Vec::new();
        while !cursor.line_end && !separator(ascii(cursor.current)) {
            word.push((cursor.current as u8).to_ascii_lowercase());
            self.advance(cursor, -1);
        }
        word
    }

    fn word(&self, cursor: &mut Cursor) -> bool {
        self.paint(IDENTIFIER);
        let mut word = self.read_word(cursor);
        let mut attribute = true;
        if !valid_identifier(&word) {
            self.change(ILLEGAL);
        } else if self.keyword(&mut word) {
            self.change(WORD);
            attribute = word == b"all";
        }
        self.paint(DEFAULT);
        attribute
    }

    fn number(&self, cursor: &mut Cursor) {
        let mut number = Vec::new();
        self.paint(NUMBER);
        while !separator(ascii(cursor.current))
            || ascii(cursor.current) == b'.' && ascii(cursor.next) != b'.'
        {
            number.push(cursor.current as u8);
            self.advance(cursor, -1);
        }
        if matches!(ascii(cursor.previous), b'e' | b'E')
            && matches!(ascii(cursor.current), b'+' | b'-')
        {
            number.push(cursor.current as u8);
            self.advance(cursor, -1);
            while !separator(ascii(cursor.current)) {
                number.push(cursor.current as u8);
                self.advance(cursor, -1);
            }
        }
        if !valid_number(&number) {
            self.change(ILLEGAL);
        }
        self.paint(DEFAULT);
    }
}

unsafe fn notex_ada_lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    mut line: isize,
    mut attribute: bool,
) {
    let lexer = Lexer { context, words };
    while cursor.more {
        if cursor.line_end {
            lexer.advance(cursor, -1);
            line += 1;
            unsafe { notex_ada_set_line_state(accessor, line, attribute) };
            lexer.paint(DEFAULT);
        }
        let current = ascii(cursor.current);
        let next = ascii(cursor.next);
        match (current, next) {
            (b'-', b'-') => {
                lexer.paint(COMMENT);
                while !cursor.line_end {
                    lexer.advance(cursor, -1);
                }
            }
            (b'"', _) => {
                attribute = true;
                lexer.quoted(cursor, current);
            }
            (b'\'', _) if !attribute => {
                attribute = true;
                lexer.quoted(cursor, current);
            }
            (b'<', b'<') => {
                attribute = false;
                lexer.label(cursor);
            }
            (byte, _) if space(byte) => {
                lexer.paint(DEFAULT);
                lexer.advance(cursor, DEFAULT);
            }
            (byte, _) if delimiter(byte) => {
                attribute = byte == b')';
                lexer.paint(DELIMITER);
                lexer.advance(cursor, DEFAULT);
            }
            (b'0'..=b'9' | b'#', _) => {
                attribute = true;
                lexer.number(cursor);
            }
            _ => attribute = lexer.word(cursor),
        }
    }
}
