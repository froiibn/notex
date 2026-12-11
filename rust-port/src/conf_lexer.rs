//! Apache Configuration lexer based on Lexilla's original by Ahmad Zawawi.
//! Copyright 1998–2001 by Neil Hodgson. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, words_pointer},
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const DIRECTIVE: i32 = 9;
const PARAMETER: i32 = 5;
const EXTENSION: i32 = 4;
const STRING: i32 = 6;
const OPERATOR: i32 = 7;
const IP: i32 = 8;

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are an `Accessor` and the module's `WordList *` array.
unsafe fn notex_conf_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { &mut *accessor.cast::<Accessor>() }.safe_get_char_at(position, b' ')
}

unsafe fn notex_conf_lead(accessor: *mut c_void, byte: u8) -> bool {
    unsafe { &*accessor.cast::<Accessor>() }.is_lead_byte(byte)
}

unsafe fn notex_conf_style(accessor: *mut c_void, end: isize, style: i32) {
    unsafe { &mut *accessor.cast::<Accessor>() }.colour_to(end as usize, style);
}

unsafe fn notex_conf_word(words: *const c_void, word: *const u8) -> i32 {
    let word = unsafe { CStr::from_ptr(word.cast()) }.to_bytes();
    let words = words.cast::<*const WordList>();
    if unsafe { &**words }.in_list_cstr(word) {
        return DIRECTIVE;
    }
    if unsafe { &**words.add(1) }.in_list_cstr(word) {
        return PARAMETER;
    }
    DEFAULT
}

fn lex_conf(start: usize, length: isize, _: i32, words: Keywords, accessor: &mut Accessor) {
    let size = accessor.length() as usize;
    if start > size || length <= 0 || length as usize > size - start {
        return;
    }
    accessor.start_at(start);
    accessor.start_segment(start);
    let accessor: *mut Accessor = accessor;
    unsafe {
        notex_conf_lex(
            accessor.cast(),
            start as isize,
            (start as isize).wrapping_add(length),
            words_pointer(words),
        )
    };
}

pub static MODULE: LexerModule = LexerModule {
    language: 17, // SCLEX_CONF
    name: c"conf",
    create: Create::Functions {
        lexer: lex_conf,
        folder: None,
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Directives", c"Parameters"]),
};

#[derive(Clone, Copy)]
enum State {
    Default,
    Comment,
    Extension,
    String,
    Identifier,
    Number { dot: bool },
}

struct Lexer {
    accessor: *mut c_void,
    words: *const c_void,
    token: Vec<u8>,
}

impl Lexer {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_conf_byte(self.accessor, position) }
    }

    fn style(&self, end: isize, style: i32) {
        unsafe { notex_conf_style(self.accessor, end, style) };
    }

    fn lex(&mut self, mut position: isize, end: isize) {
        let mut state = State::Default;
        while position < end {
            let byte = self.byte(position);
            if unsafe { notex_conf_lead(self.accessor, byte) } {
                position = position.saturating_add(2);
                continue;
            }
            let eol = matches!(byte, b'\n' | b'\r');
            let identifier = byte.is_ascii_alphanumeric()
                || matches!(byte, b'_' | b'-' | b'/' | b'$' | b'.' | b'*');
            state = match state {
                State::Default => self.begin(byte, position),
                State::Comment if eol => State::Default,
                State::Comment => {
                    self.style(position, COMMENT);
                    State::Comment
                }
                State::Extension if identifier => {
                    self.style(position, EXTENSION);
                    State::Extension
                }
                State::String => {
                    self.style(position, STRING);
                    if eol || byte == b'"' && self.byte(position - 1) != b'\\' {
                        State::Default
                    } else {
                        State::String
                    }
                }
                State::Identifier if identifier => {
                    self.token.push(byte.to_ascii_lowercase());
                    State::Identifier
                }
                State::Number { dot } if byte.is_ascii_digit() || byte == b'.' => State::Number {
                    dot: dot || byte == b'.',
                },
                State::Extension | State::Identifier | State::Number { .. } => {
                    match state {
                        State::Identifier => {
                            let path = self.token.iter().any(|byte| matches!(byte, b'/' | b'.'));
                            self.token.push(0);
                            let style = unsafe { notex_conf_word(self.words, self.token.as_ptr()) };
                            self.style(
                                position - 1,
                                if style == DEFAULT && path {
                                    EXTENSION
                                } else {
                                    style
                                },
                            );
                        }
                        State::Number { dot } => {
                            self.style(position - 1, if dot { IP } else { NUMBER })
                        }
                        _ => {}
                    }
                    // The delimiter begins another token at this position.
                    state = State::Default;
                    continue;
                }
            };
            position += 1;
        }
    }

    fn begin(&mut self, byte: u8, position: isize) -> State {
        let (state, style) = match byte {
            b'#' => (State::Comment, COMMENT),
            b'.' => (State::Extension, EXTENSION),
            b'"' => (State::String, STRING),
            _ if byte.is_ascii_punctuation() => (State::Default, OPERATOR),
            _ if byte.is_ascii_alphabetic() => {
                self.token.clear();
                self.token.push(byte.to_ascii_lowercase());
                return State::Identifier;
            }
            _ if byte.is_ascii_digit() => return State::Number { dot: false },
            _ => (State::Default, DEFAULT),
        };
        self.style(position, style);
        state
    }
}

// The adapter validates the document range and owns both keyword lists.
unsafe fn notex_conf_lex(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    words: *const c_void,
) {
    Lexer {
        accessor,
        words,
        token: Vec::new(),
    }
    .lex(start, end);
}
