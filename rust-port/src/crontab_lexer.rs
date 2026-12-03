//! nnCrontab lexer based on the vendored Lexilla implementation.
//! Original copyright 1998–2001 by Neil Hodgson. See lexilla/License.txt.

use std::ffi::{c_char, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const TASK: i32 = 2;
const SECTION: i32 = 3;
const ASTERISK: i32 = 6;
const NUMBER: i32 = 7;
const STRING: i32 = 8;
const ENVIRONMENT: i32 = 9;
const IDENTIFIER: i32 = 10;

unsafe extern "C-unwind" {
    fn notex_crontab_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_crontab_lead(accessor: *mut c_void, byte: u8) -> bool;
    fn notex_crontab_style(accessor: *mut c_void, end: isize, style: i32);
    fn notex_crontab_word(words: *const c_void, word: *const c_char) -> i32;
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
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_crontab_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: isize,
    end: isize,
) {
    Lexer { accessor, words }.lex(start, end);
}
