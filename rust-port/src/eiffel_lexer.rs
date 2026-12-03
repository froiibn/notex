//! Eiffel lexers based on the vendored Lexilla implementation.
//! Copyright 1998–2001 Neil Hodgson. See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const WORD: i32 = 3;
const STRING: i32 = 4;
const CHARACTER: i32 = 5;
const OPERATOR: i32 = 6;
const IDENTIFIER: i32 = 7;
const STRING_EOL: i32 = 8;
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
    fn notex_eiffel_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_eiffel_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_eiffel_keyword(context: *mut c_void, words: *const c_void) -> bool;
    fn notex_eiffel_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_eiffel_style_at(accessor: *mut c_void, position: isize) -> i32;
    fn notex_eiffel_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_eiffel_line_start(accessor: *mut c_void, line: isize) -> isize;
    fn notex_eiffel_indent(accessor: *mut c_void, line: isize) -> i32;
    fn notex_eiffel_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_eiffel_set_level(accessor: *mut c_void, line: isize, level: i32);
}

fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_eiffel_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn advance(&mut self) {
        unsafe { notex_eiffel_advance(self.context, self.cursor, -1) };
    }

    fn lex(&mut self) {
        while self.cursor.more {
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let newline = matches!(byte, b'\r' | b'\n');
            match self.cursor.state {
                OPERATOR => self.set(DEFAULT),
                STRING_EOL if !newline => self.set(DEFAULT),
                WORD if !word(byte) => {
                    if !unsafe { notex_eiffel_keyword(self.context, self.words) } {
                        unsafe { notex_eiffel_state(self.context, IDENTIFIER, false) };
                    }
                    self.set(DEFAULT);
                }
                NUMBER if !word(byte) => self.set(DEFAULT),
                COMMENT if newline => self.set(DEFAULT),
                CHARACTER if newline => self.set(STRING_EOL),
                STRING | CHARACTER if byte == b'%' => self.advance(),
                STRING if byte == b'"' => {
                    self.advance();
                    self.set(DEFAULT);
                }
                CHARACTER if byte == b'\'' => {
                    self.advance();
                    self.set(DEFAULT);
                }
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let state = match byte {
                    b'-' if self.cursor.next == i32::from(b'-') => COMMENT,
                    b'"' => STRING,
                    b'\'' => CHARACTER,
                    b'0'..=b'9' | b'.' => NUMBER,
                    _ if word(byte) => WORD,
                    _ if b"*/\\-+()={}~[];<>,.^%:!@?".contains(&byte) => OPERATOR,
                    _ => DEFAULT,
                };
                if state != DEFAULT {
                    self.set(state);
                }
            }
            self.advance();
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_eiffel_lex(
    context: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
) {
    Lexer {
        context,
        cursor: unsafe { &mut *cursor },
        words,
    }
    .lex();
}

struct Document(*mut c_void);

impl Document {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_eiffel_byte(self.0, position) }
    }

    fn line(&self, position: isize) -> isize {
        unsafe { notex_eiffel_line(self.0, position) }
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { notex_eiffel_level(self.0, line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        unsafe { notex_eiffel_set_level(self.0, line, level) };
    }

    fn indent(&self, line: isize) -> i32 {
        unsafe { notex_eiffel_indent(self.0, line) }
    }

    fn line_end(&self, position: isize, byte: u8) -> bool {
        byte == b'\n' || byte == b'\r' && self.byte(position + 1) != b'\n'
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_eiffel_fold_indent(
    accessor: *mut c_void,
    mut start: isize,
    end: isize,
) {
    let document = Document(accessor);
    let mut line = document.line(start);
    if start > 0 && line > 0 {
        line -= 1;
        start = unsafe { notex_eiffel_line_start(accessor, line) };
    }
    let mut indent = document.indent(line);
    for position in start..end {
        if !document.line_end(position, document.byte(position)) {
            continue;
        }
        let next = document.indent(line + 1);
        let mut level = indent;
        if indent & FOLD_WHITE == 0 {
            let number = indent & FOLD_MASK;
            if number < next & FOLD_MASK
                || next & FOLD_WHITE != 0 && number < document.indent(line + 2) & FOLD_MASK
            {
                level |= FOLD_HEADER;
            }
        }
        document.set_level(line, level);
        line += 1;
        indent = next;
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_eiffel_fold_keywords(
    accessor: *mut c_void,
    start: isize,
    end: isize,
) {
    let document = Document(accessor);
    let mut line = document.line(start);
    let mut previous = document.level(line) & FOLD_MASK;
    let mut current = previous;
    let mut previous_style = DEFAULT;
    let mut visible = false;
    let mut deferred = false;
    for position in start..end {
        let byte = document.byte(position);
        let style = unsafe { notex_eiffel_style_at(accessor, position) };
        if previous_style != WORD && style == WORD {
            let mut token = [0; 19];
            let mut length = 0;
            for (index, output) in token.iter_mut().enumerate() {
                let byte = document.byte(position + index as isize);
                if !word(byte) && byte != b'.' {
                    break;
                }
                *output = byte;
                length += 1;
            }
            let token = &token[..length];
            current += match token {
                b"check" | b"debug" | b"deferred" | b"do" | b"from" | b"if" | b"inspect"
                | b"once" => 1,
                b"class" if !deferred => 1,
                b"end" => -1,
                _ => 0,
            };
            deferred = token == b"deferred";
        }
        if document.line_end(position, byte) {
            let mut level = previous;
            if !visible {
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
        previous_style = style;
    }
    document.set_level(line, previous | (document.level(line) & !FOLD_MASK));
}
