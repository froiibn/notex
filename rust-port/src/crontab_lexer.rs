//! nnCrontab lexer based on the vendored Lexilla implementation.
//! Original copyright 1998–2001 by Neil Hodgson. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, words_pointer},
    word_list::WordList,
};
use std::ffi::{CStr, c_char, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const TASK: i32 = 2;
const SECTION: i32 = 3;
const ASTERISK: i32 = 6;
const NUMBER: i32 = 7;
const STRING: i32 = 8;
const ENVIRONMENT: i32 = 9;
const IDENTIFIER: i32 = 10;

const KEYWORD: i32 = 4;
const MODIFIER: i32 = 5;

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are an `Accessor` and the module's `WordList *` array.
unsafe fn notex_crontab_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { &mut *accessor.cast::<Accessor>() }.safe_get_char_at(position, b' ')
}

unsafe fn notex_crontab_lead(accessor: *mut c_void, byte: u8) -> bool {
    unsafe { &*accessor.cast::<Accessor>() }.is_lead_byte(byte)
}

unsafe fn notex_crontab_style(accessor: *mut c_void, end: isize, style: i32) {
    let accessor = unsafe { &mut *accessor.cast::<Accessor>() };
    let last = end.min(accessor.length() - 1);
    if last >= 0 && last as usize >= accessor.get_start_segment() {
        accessor.colour_to(last as usize, style);
    }
}

unsafe fn notex_crontab_word(words: *const c_void, word: *const c_char) -> i32 {
    let word = unsafe { CStr::from_ptr(word) }.to_bytes();
    let words = words.cast::<*const WordList>();
    for (slot, style) in [SECTION, KEYWORD, MODIFIER].into_iter().enumerate() {
        if unsafe { &**words.add(slot) }.in_list_cstr(word) {
            return style;
        }
    }
    DEFAULT
}

struct Lexer {
    accessor: *mut c_void,
    words: *const c_void,
}

impl Lexer {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_crontab_byte(self.accessor, position) }
    }

    fn style(&self, end: isize, style: i32) {
        unsafe { notex_crontab_style(self.accessor, end, style) };
    }

    fn lex(&self, mut position: isize, limit: isize) {
        let mut state = DEFAULT;
        let mut inside_string = false;
        let mut word = Vec::new();
        while position < limit {
            let byte = self.byte(position);
            if unsafe { notex_crontab_lead(self.accessor, byte) } {
                position += 2;
                continue;
            }
            let end_of_line = matches!(byte, b'\r' | b'\n');
            match state {
                DEFAULT => {
                    state = match (byte, self.byte(position + 1)) {
                        (b'#', b'(') | (b')', b'#') => TASK,
                        (b'#', _) | (b'\\', b' ' | b'\t') => COMMENT,
                        (b'"', _) => STRING,
                        (b'%', _) | (b'<', b'%') => ENVIRONMENT,
                        (b'*', _) => {
                            self.style(position, ASTERISK);
                            position += 1;
                            continue;
                        }
                        (byte, _) if byte.is_ascii_alphabetic() || byte == b'<' => {
                            word.clear();
                            word.push(byte);
                            IDENTIFIER
                        }
                        (byte, _) if byte.is_ascii_digit() => NUMBER,
                        _ => DEFAULT,
                    };
                    if state != IDENTIFIER && state != NUMBER {
                        self.style(position, state);
                    }
                }
                COMMENT | TASK => {
                    if end_of_line {
                        state = DEFAULT;
                    } else {
                        self.style(position, state);
                    }
                }
                STRING => {
                    if byte == b'%' {
                        state = ENVIRONMENT;
                        inside_string = true;
                        self.style(position - 1, STRING);
                    } else {
                        if end_of_line || (byte == b'"' && self.byte(position - 1) != b'\\') {
                            state = DEFAULT;
                        }
                        self.style(position, STRING);
                    }
                }
                ENVIRONMENT => {
                    if byte == b'%' && inside_string {
                        state = STRING;
                        inside_string = false;
                    } else if end_of_line
                        || byte == b'>'
                        || (byte == b'%' && self.byte(position - 1) != b'\\')
                    {
                        state = DEFAULT;
                        self.style(position, ENVIRONMENT);
                    } else {
                        self.style(position + 1, ENVIRONMENT);
                    }
                }
                IDENTIFIER => {
                    if byte.is_ascii_alphanumeric() || b"_-/$.<>@".contains(&byte) {
                        word.push(byte);
                    } else {
                        word.push(0);
                        let style = unsafe { notex_crontab_word(self.words, word.as_ptr().cast()) };
                        self.style(position - isize::from(style != SECTION), style);
                        state = DEFAULT;
                        continue;
                    }
                }
                NUMBER => {
                    if !byte.is_ascii_digit() {
                        self.style(position - 1, NUMBER);
                        state = DEFAULT;
                        continue;
                    }
                }
                _ => unreachable!(),
            }
            position += 1;
        }
    }
}

/// # Safety
/// The accessor and three word lists remain valid for the styling pass.
unsafe fn notex_crontab_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: isize,
    end: isize,
) {
    Lexer { accessor, words }.lex(start, end);
}

fn lex_crontab(start: usize, length: isize, _: i32, words: Keywords, accessor: &mut Accessor) {
    let size = accessor.length() as usize;
    if start > size || length < 0 || length as usize > size - start {
        return;
    }
    accessor.start_at(start);
    accessor.start_segment(start);
    let first = start as isize;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_crontab_lex(accessor.cast(), words_pointer(words), first, first + length) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 26, // SCLEX_NNCRONTAB
    name: c"nncrontab",
    create: Create::Functions {
        lexer: lex_crontab,
        folder: None,
        classes: &[],
    },
    word_list_descriptions: Some(&[
        c"Section keywords and Forth words",
        c"nnCrontab keywords",
        c"Modifiers",
    ]),
};
