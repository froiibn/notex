//! PL/M lexer based on the vendored Lexilla implementation.
//! Original copyright 1990–2007, Scientific Toolworks, Inc.
//! Original author Jason Haslam. See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const STRING: i32 = 2;
const NUMBER: i32 = 3;
const IDENTIFIER: i32 = 4;
const OPERATOR: i32 = 5;
const CONTROL: i32 = 6;
const KEYWORD: i32 = 7;

const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

unsafe extern "C-unwind" {
    fn notex_plm_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_plm_style_at(accessor: *mut c_void, position: isize) -> i32;
    fn notex_plm_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_plm_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_plm_set_level(accessor: *mut c_void, line: isize, level: i32);
    fn notex_plm_paint(accessor: *mut c_void, end: isize, style: i32);
    fn notex_plm_keyword(words: *const c_void, word: *const u8) -> bool;
}

struct Document(*mut c_void);

impl Document {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_plm_byte(self.0, position) }
    }

    fn paint(&self, end: isize, style: i32) {
        unsafe { notex_plm_paint(self.0, end, style) };
    }

    fn style(&self, position: isize) -> i32 {
        unsafe { notex_plm_style_at(self.0, position) }
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { notex_plm_level(self.0, line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        unsafe { notex_plm_set_level(self.0, line, level) };
    }

    fn word(&self, start: isize, end: isize) -> [u8; 1024] {
        let mut word = [0; 1024];
        for (byte, position) in word[..1023].iter_mut().zip(start..end) {
            *byte = self.byte(position).to_ascii_lowercase();
        }
        word
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_plm_lex(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    mut state: i32,
    words: *const c_void,
) {
    let document = Document(accessor);
    let mut segment = start;
    let mut position = start;
    while position < end {
        let byte = document.byte(position);
        let next = document.byte(position + 1);
        match state {
            DEFAULT => {
                state = match byte {
                    b'/' if next == b'*' => COMMENT,
                    b'\'' => STRING,
                    b'0'..=b'9' => NUMBER,
                    b'a'..=b'z' | b'A'..=b'Z' => IDENTIFIER,
                    b'+' | b'-' | b'*' | b'/' | b'=' | b'<' | b'>' | b':' => OPERATOR,
                    b'$' => CONTROL,
                    _ => DEFAULT,
                };
                if state != DEFAULT {
                    document.paint(position, DEFAULT);
                    segment = position;
                }
            }
            COMMENT if (byte, next) == (b'*', b'/') => {
                position += 2;
                document.paint(position, COMMENT);
                state = DEFAULT;
                continue;
            }
            STRING if byte == b'\'' => {
                if next == b'\'' {
                    position += 1;
                } else {
                    document.paint(position + 1, STRING);
                    state = DEFAULT;
                }
            }
            NUMBER | IDENTIFIER | OPERATOR | CONTROL => {
                let ending = match state {
                    NUMBER | IDENTIFIER => !byte.is_ascii_alphanumeric() && byte != b'$',
                    OPERATOR => !matches!(byte, b'=' | b'>'),
                    _ => matches!(byte, b'\r' | b'\n'),
                };
                if ending {
                    if state == IDENTIFIER {
                        let word = document.word(segment, position);
                        if unsafe { notex_plm_keyword(words, word.as_ptr()) } {
                            state = KEYWORD;
                        }
                    }
                    document.paint(position, state);
                    state = DEFAULT;
                    continue;
                }
            }
            _ => {}
        }
        position += 1;
    }
    document.paint(end, state);
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_plm_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    mut style: i32,
    comment: bool,
    compact: bool,
) {
    let document = Document(accessor);
    let mut line = unsafe { notex_plm_line(accessor, start) };
    let mut previous = document.level(line) & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    let mut keyword = 0;
    for position in start..end {
        let byte = document.byte(position);
        let style_before = style;
        style = document.style(position);
        if style_before != KEYWORD && style == KEYWORD {
            keyword = position;
        }
        if style == KEYWORD && document.style(position + 1) != KEYWORD {
            let word = document.word(keyword, position + 1);
            current += match &word[..] {
                [b'p', b'r', b'o', b'c', b'e', b'd', b'u', b'r', b'e', 0, ..]
                | [b'd', b'o', 0, ..] => 1,
                [b'e', b'n', b'd', 0, ..] => -1,
                _ => 0,
            };
        }
        if comment {
            current += i32::from(style == COMMENT) - i32::from(style_before == COMMENT);
        }
        if byte == b'\n' || byte == b'\r' && document.byte(position + 1) != b'\n' {
            let mut level = previous;
            if !visible && compact {
                level |= FOLD_WHITE;
            }
            if visible && current > previous {
                level |= FOLD_HEADER;
            }
            if level != document.level(line) {
                document.set_level(line, level);
            }
            line += 1;
            previous = current;
            visible = false;
        }
        if !matches!(byte, b'\t'..=b'\r' | b' ') {
            visible = true;
        }
    }
    document.set_level(line, previous | (document.level(line) & !FOLD_MASK));
}
