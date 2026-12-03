//! OPAL lexer based on Sebastian Pipping's vendored Lexilla implementation.
//! See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 32;
const COMMENT_BLOCK: i32 = 1;
const COMMENT_LINE: i32 = 2;
const INTEGER: i32 = 3;
const KEYWORD: i32 = 4;
const SORT: i32 = 5;
const STRING: i32 = 6;
const PAR: i32 = 7;
const SPACE: i32 = 0;
const BOOL: i32 = 8;

unsafe extern "C-unwind" {
    fn notex_opal_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_opal_paint(accessor: *mut c_void, position: isize, style: i32);
    fn notex_opal_segment(accessor: *mut c_void, position: isize);
    fn notex_opal_word(words: *const c_void, token: *const u8) -> i32;
}

struct Lexer {
    accessor: *mut c_void,
    words: *const c_void,
    position: isize,
    end: isize,
}

impl Lexer {
    fn byte(&self) -> u8 {
        unsafe { notex_opal_byte(self.accessor, self.position) }
    }

    fn finish(&self, style: i32) -> bool {
        unsafe { notex_opal_paint(self.accessor, self.position - 1, style) };
        let more = self.position < self.end;
        if more {
            unsafe { notex_opal_segment(self.accessor, self.position) };
        }
        more
    }

    fn string(&mut self) -> bool {
        let mut escaped = false;
        self.position += 1;
        while self.position < self.end {
            match (escaped, self.byte()) {
                (_, b'\r' | b'\n') => break,
                (false, b'"') => {
                    self.position += 1;
                    break;
                }
                (false, b'\\') => escaped = true,
                _ => escaped = false,
            }
            self.position += 1;
        }
        self.finish(STRING)
    }

    fn block_comment(&mut self, verify_opener: bool) -> bool {
        if verify_opener {
            self.position += 1;
            if self.position >= self.end || self.byte() != b'*' {
                return self.finish(DEFAULT);
            }
        }
        self.position += 1;
        let mut star = false;
        while self.position < self.end {
            let byte = self.byte();
            self.position += 1;
            if star && byte == b'/' {
                break;
            }
            star = byte == b'*';
        }
        self.finish(COMMENT_BLOCK)
    }

    fn line_comment(&mut self, verify_opener: bool) -> bool {
        if verify_opener {
            self.position += 1;
            if self.position >= self.end || self.byte() != b'-' {
                return self.finish(DEFAULT);
            }
            self.position += 1;
            if self.position >= self.end || !matches!(self.byte(), b' ' | b'\t') {
                return self.finish(DEFAULT);
            }
        }
        let mut previous_cr = false;
        loop {
            self.position += 1;
            if self.position >= self.end {
                break;
            }
            if previous_cr {
                self.position -= 1;
                break;
            }
            match self.byte() {
                b'\r' => previous_cr = true,
                b'\n' => break,
                _ => {}
            }
        }
        self.finish(COMMENT_LINE)
    }

    fn integer(&mut self) -> bool {
        self.position += 1;
        while self.position < self.end && self.byte().is_ascii_digit() {
            self.position += 1;
        }
        self.finish(INTEGER)
    }

    fn spaces(&mut self) -> bool {
        self.position += 1;
        while self.position < self.end && matches!(self.byte(), b' ' | b'\t' | b'\r' | b'\n') {
            self.position += 1;
        }
        self.finish(SPACE)
    }

    fn word(&mut self) -> bool {
        let mut token = vec![self.byte()];
        self.position += 1;
        loop {
            let byte = self.byte();
            if !byte.is_ascii_alphanumeric() && !matches!(byte, b'_' | b'-') {
                break;
            }
            token.push(byte);
            self.position += 1;
            if self.position >= self.end {
                break;
            }
        }
        token.push(0);
        let style = unsafe { notex_opal_word(self.words, token.as_ptr()) };
        let style = if style == DEFAULT && matches!(token.as_slice(), b"true\0" | b"false\0") {
            BOOL
        } else {
            style
        };
        self.finish(style)
    }

    fn lex(&mut self, mut state: i32) {
        loop {
            let more = match state {
                KEYWORD | SORT => self.word(),
                INTEGER => self.integer(),
                COMMENT_BLOCK => self.block_comment(false),
                COMMENT_LINE => self.line_comment(false),
                STRING => self.string(),
                _ => match self.byte() {
                    b'"' => self.string(),
                    b'/' => self.block_comment(true),
                    b'-' => self.line_comment(true),
                    b'(' | b')' | b'[' | b']' | b'{' | b'}' => {
                        unsafe { notex_opal_paint(self.accessor, self.position, PAR) };
                        self.position += 1;
                        unsafe { notex_opal_segment(self.accessor, self.position) };
                        true
                    }
                    b' ' | b'\t' | b'\r' | b'\n' => self.spaces(),
                    byte if byte.is_ascii_digit() => self.integer(),
                    byte if byte.is_ascii_alphabetic() => self.word(),
                    _ => {
                        self.position += 1;
                        self.finish(DEFAULT)
                    }
                },
            };
            if !more {
                return;
            }
            state = DEFAULT;
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_opal_lex(
    accessor: *mut c_void,
    words: *const c_void,
    position: isize,
    end: isize,
    state: i32,
) {
    Lexer {
        accessor,
        words,
        position,
        end,
    }
    .lex(state);
}
