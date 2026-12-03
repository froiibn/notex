//! Common Intermediate Language styling based on the vendored Lexilla lexer.
//! See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const WORD: i32 = 3;
const STRING: i32 = 6;
const LABEL: i32 = 7;
const OPERATOR: i32 = 8;
const IDENTIFIER: i32 = 9;
const STRING_EOL: i32 = 10;
const FOLD_BASE: i32 = 0x0400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_start: bool,
    line_end: bool,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_cil_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_cil_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool);
    fn notex_cil_token(context: *mut c_void, buffer: *mut u8, length: usize);
    fn notex_cil_word(words: *const c_void, index: i32, token: *const u8) -> bool;
    fn notex_cil_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_cil_style(accessor: *mut c_void, position: isize) -> i32;
    fn notex_cil_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_cil_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_cil_set_level(accessor: *mut c_void, line: isize, level: i32);
}

fn ascii(value: i32) -> u8 {
    u8::try_from(value).unwrap_or_default()
}

fn word(value: i32) -> bool {
    (0..128).contains(&value)
        && (ascii(value).is_ascii_alphanumeric() || matches!(ascii(value), b'_' | b'.'))
}

fn operator(value: i32) -> bool {
    // The original strchr classification includes its terminating zero.
    let byte = value as u8;
    byte == 0 || b"!%&*+-/<=>@^|~()[]{}".contains(&byte)
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

struct Lexer {
    context: *mut c_void,
    words: *const c_void,
    at_start: bool,
    labels: bool,
}

impl Lexer {
    fn paint(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_cil_state(self.context, cursor, style, true) };
    }

    fn change(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_cil_state(self.context, cursor, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_cil_advance(self.context, cursor, style) };
    }

    fn classify(&self, cursor: &mut Cursor) {
        let mut token = [0; 100];
        unsafe { notex_cil_token(self.context, token.as_mut_ptr(), token.len()) };
        let style = (0..3)
            .find(|&index| unsafe { notex_cil_word(self.words, index, token.as_ptr()) })
            .map_or(IDENTIFIER, |index| WORD + index);
        self.change(cursor, style);
        self.paint(cursor, DEFAULT);
    }

    fn step(&mut self, cursor: &mut Cursor) {
        if cursor.line_start {
            if cursor.state == STRING {
                self.paint(cursor, STRING);
            }
            self.at_start = true;
        }
        let current = ascii(cursor.current);
        let next = ascii(cursor.next);
        if cursor.state == STRING && current == b'\\' && matches!(next, b'\n' | b'\r') {
            self.advance(cursor, -1);
            if ascii(cursor.current) == b'\r' && ascii(cursor.next) == b'\n' {
                self.advance(cursor, -1);
            }
            return;
        }
        match cursor.state {
            OPERATOR => self.paint(cursor, DEFAULT),
            IDENTIFIER if !word(cursor.current) => {
                if self.labels && current == b':' && next != b':' {
                    self.change(cursor, LABEL);
                    self.advance(cursor, DEFAULT);
                } else {
                    self.classify(cursor);
                }
            }
            COMMENT if (current, next) == (b'*', b'/') => {
                self.advance(cursor, -1);
                self.advance(cursor, DEFAULT);
            }
            COMMENT_LINE if cursor.line_start => self.paint(cursor, DEFAULT),
            STRING if current == b'\\' => {
                if matches!(next, b'"' | b'\\') {
                    self.advance(cursor, -1);
                }
            }
            STRING if current == b'"' => self.advance(cursor, DEFAULT),
            STRING if cursor.line_end => {
                self.change(cursor, STRING_EOL);
                self.advance(cursor, DEFAULT);
            }
            _ => {}
        }
        if cursor.state == DEFAULT {
            let current = ascii(cursor.current);
            let next = ascii(cursor.next);
            if current == b'"' {
                self.paint(cursor, STRING);
            } else if word(cursor.current) {
                self.labels = self.at_start && current != b'.' && !current.is_ascii_digit();
                self.paint(cursor, IDENTIFIER);
            } else if (current, next) == (b'/', b'*') {
                self.paint(cursor, COMMENT);
                self.advance(cursor, -1);
            } else if (current, next) == (b'/', b'/') {
                self.paint(cursor, COMMENT_LINE);
            } else if operator(cursor.current) {
                self.paint(cursor, OPERATOR);
            }
        }
        if !space(ascii(cursor.current)) {
            self.at_start = false;
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_cil_lex(
    context: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
) {
    let mut lexer = Lexer {
        context,
        words,
        at_start: false,
        labels: false,
    };
    while cursor.more {
        lexer.step(cursor);
        lexer.advance(cursor, -1);
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_cil_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    length: isize,
    mut previous_style: i32,
    comments: bool,
    compact: bool,
) {
    let byte = |position| unsafe { notex_cil_byte(accessor, position) };
    let style = |position| unsafe { notex_cil_style(accessor, position) };
    let level = |line| unsafe { notex_cil_level(accessor, line) };
    let mut line = unsafe { notex_cil_line(accessor, start) };
    let mut current = if line > 0 {
        level(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut next = current;
    let mut visible = false;
    for position in start..end {
        let ch = byte(position);
        let current_style = style(position);
        let at_end = ch == b'\n' || ch == b'\r' && byte(position + 1) != b'\n';
        if comments && current_style == COMMENT {
            if previous_style != COMMENT {
                next += 1;
            } else if !at_end && style(position + 1) != COMMENT {
                next -= 1;
            }
        }
        if current_style == OPERATOR {
            next += match ch {
                b'{' => 1,
                b'}' => -1,
                _ => 0,
            };
        }
        visible |= !space(ch);
        if at_end || position == end - 1 {
            let mut fold = current | (next << 16);
            if !visible && compact {
                fold |= FOLD_WHITE;
            }
            if current < next {
                fold |= FOLD_HEADER;
            }
            if fold != level(line) {
                unsafe { notex_cil_set_level(accessor, line, fold) };
            }
            line += 1;
            current = next;
            if compact && position == length - 1 {
                unsafe { notex_cil_set_level(accessor, line, fold | FOLD_WHITE) };
            }
            visible = false;
        }
        previous_style = current_style;
    }
}
