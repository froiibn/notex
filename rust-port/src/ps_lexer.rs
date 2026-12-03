//! PostScript styling and folding based on the Lexilla lexer by Nigel Hathaway.
//! See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const DSC_COMMENT: i32 = 2;
const DSC_VALUE: i32 = 3;
const NUMBER: i32 = 4;
const NAME: i32 = 5;
const KEYWORD: i32 = 6;
const LITERAL: i32 = 7;
const IMMEDIATE: i32 = 8;
const ARRAY: i32 = 9;
const DICTIONARY: i32 = 10;
const PROCEDURE: i32 = 11;
const TEXT: i32 = 12;
const HEX_STRING: i32 = 13;
const BASE85_STRING: i32 = 14;
const BAD_STRING_CHARACTER: i32 = 15;
const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    position: isize,
    current: i32,
    previous: i32,
    next: i32,
    state: i32,
    line_start: bool,
    line_end: bool,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_ps_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_ps_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool);
    fn notex_ps_token(context: *mut c_void, buffer: *mut u8, size: usize);
    fn notex_ps_word(words: *const c_void, index: i32, token: *const u8) -> bool;
    fn notex_ps_relative(context: *mut c_void, offset: isize) -> i32;
    fn notex_ps_colour(accessor: *mut c_void, position: isize, style: i32);
    fn notex_ps_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_ps_style(accessor: *mut c_void, position: isize) -> i32;
    fn notex_ps_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_ps_line_state(accessor: *mut c_void, line: isize) -> i32;
    fn notex_ps_set_line_state(accessor: *mut c_void, line: isize, state: i32);
    fn notex_ps_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_ps_set_level(accessor: *mut c_void, line: isize, level: i32);
}

fn byte(ch: i32) -> u8 {
    u8::try_from(ch).unwrap_or(0xff)
}

fn whitespace(ch: u8) -> bool {
    matches!(ch, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0)
}

fn delimits(ch: u8) -> bool {
    whitespace(ch)
        || matches!(
            ch,
            b'[' | b']' | b'{' | b'}' | b'/' | b'<' | b'>' | b'(' | b')' | b'%'
        )
}

fn digit(ch: u8, radix: u32) -> bool {
    char::from(ch).is_digit(radix)
}

#[derive(Default)]
struct Numeric {
    radix: u32,
    point: bool,
    exponent: bool,
    sign: bool,
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    accessor: *mut c_void,
    words: *const c_void,
    level: i32,
    line: isize,
    nested: i32,
    numeric: Numeric,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_ps_state(self.context, self.cursor, style, true) };
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_ps_state(self.context, self.cursor, style, false) };
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_ps_advance(self.context, self.cursor, style) };
    }

    fn bad_character(&self) {
        unsafe { notex_ps_colour(self.accessor, self.cursor.position, BAD_STRING_CHARACTER) };
    }

    fn number(&mut self, ch: u8, next: u8) {
        if delimits(ch) {
            if matches!(byte(self.cursor.previous), b'+' | b'-' | b'E' | b'e')
                && self.numeric.radix == 0
            {
                self.change(NAME);
            }
            self.set(DEFAULT);
        } else if ch == b'#' {
            if self.numeric.point
                || self.numeric.exponent
                || self.numeric.sign
                || self.numeric.radix != 0
            {
                self.change(NAME);
            } else {
                let mut token = [0; 4];
                unsafe { notex_ps_token(self.context, token.as_mut_ptr(), token.len()) };
                let mut digits = token
                    .iter()
                    .copied()
                    .skip_while(|ch| matches!(ch, b'\t'..=b'\r' | b' '))
                    .peekable();
                let negative = digits.peek() == Some(&b'-');
                if matches!(digits.peek(), Some(b'+' | b'-')) {
                    digits.next();
                }
                let radix = if negative {
                    0
                } else {
                    digits
                        .take_while(u8::is_ascii_digit)
                        .fold(0, |value, digit| value * 10 + u32::from(digit - b'0'))
                };
                self.numeric.radix = radix;
                if !(2..=36).contains(&radix) {
                    self.change(NAME);
                }
            }
        } else if matches!(ch, b'E' | b'e') && self.numeric.radix == 0 {
            if self.numeric.exponent {
                self.change(NAME);
            } else {
                self.numeric.exponent = true;
                if matches!(next, b'+' | b'-') {
                    self.advance(-1);
                }
            }
        } else if ch == b'.' {
            if self.numeric.point || self.numeric.exponent || self.numeric.radix != 0 {
                self.change(NAME);
            } else {
                self.numeric.point = true;
            }
        } else if !digit(
            ch,
            if self.numeric.radix == 0 {
                10
            } else {
                self.numeric.radix
            },
        ) {
            self.change(NAME);
        }
    }

    fn keyword(&self) -> bool {
        let mut token = [0; 100];
        unsafe { notex_ps_token(self.context, token.as_mut_ptr(), token.len()) };
        (0..5).any(|index| {
            (index >= 3 || self.level > index)
                && unsafe { notex_ps_word(self.words, index, token.as_ptr()) }
        })
    }

    fn finish_state(&mut self) {
        let ch = byte(self.cursor.current);
        let next = byte(self.cursor.next);
        match self.cursor.state {
            COMMENT | DSC_VALUE if self.cursor.line_end => self.set(DEFAULT),
            DSC_COMMENT => {
                if ch == b':' {
                    self.advance(-1);
                    self.set(if self.cursor.line_end {
                        DEFAULT
                    } else {
                        DSC_VALUE
                    });
                } else if self.cursor.line_end {
                    self.set(DEFAULT);
                } else if whitespace(ch) && ch != b'\r' {
                    self.change(COMMENT);
                }
            }
            NUMBER => self.number(ch, next),
            NAME | KEYWORD if delimits(ch) => {
                if self.keyword() {
                    self.change(KEYWORD);
                }
                self.set(DEFAULT);
            }
            LITERAL | IMMEDIATE if delimits(ch) => self.set(DEFAULT),
            ARRAY | DICTIONARY | PROCEDURE => self.set(DEFAULT),
            TEXT => match ch {
                b'(' => self.nested += 1,
                b')' => {
                    self.nested -= 1;
                    if self.nested == 0 {
                        self.advance(DEFAULT);
                    }
                }
                b'\\' => self.advance(-1),
                _ => {}
            },
            HEX_STRING => {
                if ch == b'>' {
                    self.advance(DEFAULT);
                } else if !digit(ch, 16) && !whitespace(ch) {
                    self.set(HEX_STRING);
                    self.bad_character();
                }
            }
            BASE85_STRING => {
                if ch == b'~' && next == b'>' {
                    self.advance(-1);
                    self.advance(DEFAULT);
                } else if !matches!(ch, b'!'..=b'u' | b'z') && !whitespace(ch) {
                    self.set(BASE85_STRING);
                    self.bad_character();
                }
            }
            _ => {}
        }
    }

    fn start_number(&mut self, point: bool, sign: bool) {
        self.set(NUMBER);
        self.numeric = Numeric {
            point,
            sign,
            ..Numeric::default()
        };
    }

    fn start_state(&mut self) {
        let ch = byte(self.cursor.current);
        let next = byte(self.cursor.next);
        match ch {
            b'[' | b']' => self.set(ARRAY),
            b'{' | b'}' => self.set(PROCEDURE),
            b'/' if next == b'/' => {
                self.set(IMMEDIATE);
                self.advance(-1);
            }
            b'/' => self.set(LITERAL),
            b'<' if next == b'~' => {
                self.set(BASE85_STRING);
                self.advance(-1);
            }
            b'<' | b'>' if next == ch => {
                self.set(DICTIONARY);
                self.advance(-1);
            }
            b'<' => self.set(HEX_STRING),
            b'>' | b')' => {
                self.set(DEFAULT);
                self.bad_character();
            }
            b'(' => {
                self.set(TEXT);
                self.nested = 1;
            }
            b'%' if next == b'%' && self.cursor.line_start => {
                self.set(DSC_COMMENT);
                self.advance(-1);
                if self.cursor.next == i32::from(b'+') {
                    self.advance(-1);
                    self.advance(DSC_VALUE);
                }
            }
            b'%' => self.set(COMMENT),
            b'+' | b'-' | b'.' if next.is_ascii_digit() => {
                self.start_number(ch == b'.', ch != b'.')
            }
            b'+' | b'-'
                if next == b'.'
                    && byte(unsafe { notex_ps_relative(self.context, 2) }).is_ascii_digit() =>
            {
                self.start_number(false, true);
            }
            b'0'..=b'9' => self.start_number(false, false),
            _ if !whitespace(ch) => self.set(NAME),
            _ => {}
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_ps_lex(
    context: *mut c_void,
    cursor: &mut Cursor,
    accessor: *mut c_void,
    words: *const c_void,
    level: i32,
) {
    let line = unsafe { notex_ps_line(accessor, cursor.position) };
    let nested = if line > 0 && cursor.state == TEXT {
        unsafe { notex_ps_line_state(accessor, line - 1) }
    } else {
        0
    };
    let mut lexer = Lexer {
        context,
        cursor,
        accessor,
        words,
        level,
        line,
        nested,
        numeric: Numeric::default(),
    };
    while lexer.cursor.more {
        if lexer.cursor.line_start {
            lexer.line = unsafe { notex_ps_line(accessor, lexer.cursor.position) };
        }
        lexer.finish_state();
        if lexer.cursor.state == DEFAULT {
            lexer.start_state();
        }
        if lexer.cursor.line_end {
            unsafe { notex_ps_set_line_state(accessor, lexer.line, lexer.nested) };
        }
        lexer.advance(-1);
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_ps_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    compact: bool,
    at_else: bool,
) {
    let mut line = unsafe { notex_ps_line(accessor, start) };
    let mut level = if line > 0 {
        (unsafe { notex_ps_level(accessor, line - 1) }) >> 16
    } else {
        FOLD_BASE
    };
    let mut min_level = level;
    let mut next_level = level;
    let mut visible = false;
    let mut ch = unsafe { notex_ps_byte(accessor, start) };
    let mut style = unsafe { notex_ps_style(accessor, start) };
    for position in start..end {
        let next = unsafe { notex_ps_byte(accessor, position + 1) };
        let next_style = unsafe { notex_ps_style(accessor, position + 1) };
        if style & 31 == PROCEDURE {
            if ch == b'{' {
                min_level = min_level.min(next_level);
                next_level += 1;
            } else if ch == b'}' {
                next_level -= 1;
            }
        }
        if ch == b'\n' || ch == b'\r' && next != b'\n' {
            let first = if at_else { min_level } else { level };
            let mut fold = first | next_level << 16;
            if compact && !visible {
                fold |= FOLD_WHITE;
            }
            if first < next_level {
                fold |= FOLD_HEADER;
            }
            if fold != unsafe { notex_ps_level(accessor, line) } {
                unsafe { notex_ps_set_level(accessor, line, fold) };
            }
            line += 1;
            level = next_level;
            min_level = level;
            visible = false;
        }
        visible |= !matches!(ch, b'\t'..=b'\r' | b' ');
        ch = next;
        style = next_style;
    }
}
