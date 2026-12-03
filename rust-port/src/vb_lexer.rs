//! Visual Basic and VBScript styling based on the vendored Lexilla lexers.
//! See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const KEYWORD: i32 = 3;
const STRING: i32 = 4;
const PREPROCESSOR: i32 = 5;
const OPERATOR: i32 = 6;
const IDENTIFIER: i32 = 7;
const DATE: i32 = 8;
const STRING_EOL: i32 = 9;
const KEYWORD2: i32 = 10;
const FILE_NUMBER: i32 = 100;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_end: bool,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_vb_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_vb_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool);
    fn notex_vb_token(context: *mut c_void, buffer: *mut u8, length: usize);
    fn notex_vb_word(words: *const c_void, index: i32, token: *const u8) -> bool;
    fn notex_vb_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_vb_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_vb_line_start(accessor: *mut c_void, line: isize) -> isize;
    fn notex_vb_indent(accessor: *mut c_void, line: isize) -> i32;
    fn notex_vb_set_level(accessor: *mut c_void, line: isize, level: i32);
}

fn ascii(value: i32) -> u8 {
    u8::try_from(value).unwrap_or_default()
}

fn word(value: i32, digits: bool) -> bool {
    !(0..128).contains(&value)
        || ascii(value).is_ascii_alphabetic()
        || value == i32::from(b'_')
        || digits && (ascii(value).is_ascii_digit() || value == i32::from(b'.'))
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

struct Lexer {
    context: *mut c_void,
    words: *const c_void,
    script: bool,
    multiline: bool,
    visible: bool,
    file_digits: u8,
}

impl Lexer {
    fn paint(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_vb_state(self.context, cursor, style, true) };
    }

    fn change(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_vb_state(self.context, cursor, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_vb_advance(self.context, cursor, style) };
    }

    fn check_identifier(&self, cursor: &mut Cursor) {
        let trim_type = !self.script && b"%&@!#$".contains(&ascii(cursor.current));
        if trim_type {
            self.advance(cursor, -1);
        }
        if ascii(cursor.current) == b']' {
            self.advance(cursor, -1);
        }
        let mut token = [0; 100];
        unsafe { notex_vb_token(self.context, token.as_mut_ptr(), token.len()) };
        if trim_type
            && let Some(end) = token.iter().position(|&byte| byte == 0)
            && end > 0
        {
            token[end - 1] = 0;
        }
        if token.starts_with(b"rem\0") {
            self.change(cursor, COMMENT);
            return;
        }
        for index in 0..4 {
            if unsafe { notex_vb_word(self.words, index, token.as_ptr()) } {
                self.change(
                    cursor,
                    if index == 0 {
                        KEYWORD
                    } else {
                        KEYWORD2 + index - 1
                    },
                );
                break;
            }
        }
        self.paint(cursor, DEFAULT);
    }

    fn step(&mut self, cursor: &mut Cursor) {
        let current = ascii(cursor.current);
        let next = ascii(cursor.next);
        match cursor.state {
            OPERATOR => self.paint(cursor, DEFAULT),
            IDENTIFIER if !word(cursor.current, true) => self.check_identifier(cursor),
            NUMBER if !(current.is_ascii_hexdigit() || b".-+_".contains(&current)) => {
                self.paint(cursor, DEFAULT);
            }
            STRING if current == b'"' => {
                if next == b'"' {
                    self.advance(cursor, -1);
                } else {
                    if next.eq_ignore_ascii_case(&b'c') {
                        self.advance(cursor, -1);
                    }
                    self.advance(cursor, DEFAULT);
                }
            }
            STRING if cursor.line_end && !self.multiline => {
                self.visible = false;
                self.change(cursor, STRING_EOL);
                self.advance(cursor, DEFAULT);
            }
            COMMENT | PREPROCESSOR if cursor.line_end => {
                self.visible = false;
                self.advance(cursor, DEFAULT);
            }
            FILE_NUMBER => {
                match current {
                    b'0'..=b'9' => {
                        self.file_digits += 1;
                        if self.file_digits > 3 {
                            self.change(cursor, DATE);
                        }
                    }
                    b'\r' | b'\n' | b',' => {
                        self.change(cursor, NUMBER);
                        self.paint(cursor, DEFAULT);
                    }
                    b'#' => {
                        self.change(cursor, DATE);
                        self.advance(cursor, DEFAULT);
                    }
                    _ => self.change(cursor, DATE),
                }
                if cursor.state != FILE_NUMBER {
                    self.file_digits = 0;
                }
            }
            DATE if cursor.line_end => {
                self.visible = false;
                self.change(cursor, STRING_EOL);
                self.advance(cursor, DEFAULT);
            }
            DATE if current == b'#' => self.advance(cursor, DEFAULT),
            _ => {}
        }

        if cursor.state == DEFAULT {
            let current = ascii(cursor.current);
            let next = ascii(cursor.next);
            let style = match current {
                b'\'' => Some(COMMENT),
                b'"' => Some(STRING),
                b'#' if !self.visible => Some(PREPROCESSOR),
                b'#' => Some(FILE_NUMBER),
                b'&' if matches!(next.to_ascii_lowercase(), b'h' | b'o' | b'b') => {
                    self.paint(cursor, NUMBER);
                    self.advance(cursor, -1);
                    None
                }
                b'0'..=b'9' => Some(NUMBER),
                b'.' if next.is_ascii_digit() => Some(NUMBER),
                byte if byte == b'[' || word(cursor.current, false) => Some(IDENTIFIER),
                byte if b"%^&*()-+=|{}[]:;<>,/?!.~\\".contains(&byte) => Some(OPERATOR),
                _ => None,
            };
            if let Some(style) = style {
                self.paint(cursor, style);
            }
        }
        if cursor.line_end {
            self.visible = false;
        }
        self.visible |= !space(ascii(cursor.current));
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_vb_lex(
    context: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    script: bool,
    multiline: bool,
) {
    let mut lexer = Lexer {
        context,
        words,
        script,
        multiline,
        visible: false,
        file_digits: 0,
    };
    while cursor.more {
        lexer.step(cursor);
        lexer.advance(cursor, -1);
    }
    if cursor.state == IDENTIFIER && !word(cursor.current, true) {
        lexer.check_identifier(cursor);
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_vb_fold(accessor: *mut c_void, mut start: isize, end: isize) {
    let mut line = unsafe { notex_vb_line(accessor, start) };
    if start > 0 && line > 0 {
        line -= 1;
        start = unsafe { notex_vb_line_start(accessor, line) };
    }
    let indent = |line| unsafe { notex_vb_indent(accessor, line) };
    let byte = |position| unsafe { notex_vb_byte(accessor, position) };
    let mut current = indent(line);
    for position in start..end {
        let byte_at_position = byte(position);
        if byte_at_position != b'\n' && !(byte_at_position == b'\r' && byte(position + 1) != b'\n')
        {
            continue;
        }
        let mut fold = current;
        let next = indent(line + 1);
        if current & FOLD_WHITE == 0 {
            let level = current & FOLD_MASK;
            if level < next & FOLD_MASK
                || next & FOLD_WHITE != 0 && level < indent(line + 2) & FOLD_MASK
            {
                fold |= FOLD_HEADER;
            }
        }
        unsafe { notex_vb_set_level(accessor, line, fold) };
        line += 1;
        current = next;
    }
}
