//! BibTeX lexer based on the vendored Lexilla implementation.
//! Copyright 2008–2010 Sergiu Dotenco. See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const ENTRY: i32 = 1;
const UNKNOWN_ENTRY: i32 = 2;
const KEY: i32 = 3;
const PARAMETER: i32 = 4;
const VALUE: i32 = 5;
const COMMENT: i32 = 6;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    previous: i32,
    current: i32,
    state: i32,
    position: isize,
    line_end: bool,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_bibtex_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_bibtex_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_bibtex_complete(context: *mut c_void);
    fn notex_bibtex_keyword(words: *const c_void, word: *const u8) -> bool;
    fn notex_bibtex_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_bibtex_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_bibtex_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_bibtex_set_level(accessor: *mut c_void, line: isize, level: i32);
}

fn entry_start(previous: u8, current: u8) -> bool {
    previous != b'\\' && current == b'@'
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_bibtex_start(accessor: *mut c_void, mut start: isize) -> isize {
    let byte = |position| unsafe { notex_bibtex_byte(accessor, position) };
    while start > 0 && !entry_start(byte(start - 1), byte(start)) {
        start -= 1;
    }
    start
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    accessor: *mut c_void,
    words: *const c_void,
    line: isize,
    previous_level: i32,
    level: i32,
    closing: u8,
}

impl Lexer<'_> {
    fn byte(&self) -> u8 {
        u8::try_from(self.cursor.current).unwrap_or(0)
    }

    fn previous(&self) -> u8 {
        u8::try_from(self.cursor.previous).unwrap_or(0)
    }

    fn set(&mut self, style: i32) {
        unsafe { notex_bibtex_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_bibtex_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_bibtex_advance(self.context, self.cursor, style) };
    }

    fn line_at(&self, position: isize) -> isize {
        unsafe { notex_bibtex_line(self.accessor, position) }
    }

    fn level_at(&self, line: isize) -> i32 {
        unsafe { notex_bibtex_level(self.accessor, line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        unsafe { notex_bibtex_set_level(self.accessor, line, level) };
    }

    fn value(&mut self) {
        self.set(DEFAULT);
        self.advance(VALUE);
        let start = self.cursor.position;
        while self.cursor.more
            && !(self.cursor.current as u8).is_ascii_alphanumeric()
            && !matches!(self.byte(), b'"' | b'{')
        {
            self.advance(-1);
        }
        if self.cursor.more {
            let mut delimiter = self.cursor.current as u8;
            if delimiter.is_ascii_alphanumeric() {
                delimiter = 0;
            }
            let mut depth = 0;
            if delimiter != 0 {
                while self.cursor.more
                    && self.byte() == delimiter
                    && (delimiter != b'"' || depth < 1)
                {
                    self.advance(-1);
                    depth += 1;
                }
            }
            if delimiter == b'{' {
                delimiter = b'}';
            }
            while self.cursor.more && (depth > 0 || delimiter == 0 && !self.value_end()) {
                if self.previous() != b'\\' {
                    match self.byte() {
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        b'"' if depth == 1 && delimiter == b'"' => depth = 0,
                        _ => {}
                    }
                }
                self.advance(-1);
            }
        }
        self.set(DEFAULT);
        while self.cursor.more && !self.value_end() {
            self.advance(-1);
        }
        let state = if self.byte() == self.closing {
            self.level -= 1;
            DEFAULT
        } else {
            PARAMETER
        };
        self.line = self.line_at(self.cursor.position);
        for line in self.line_at(start)..=self.line {
            self.set_level(line, self.previous_level);
        }
        self.advance(state);
    }

    fn value_end(&self) -> bool {
        let byte = self.byte();
        byte == b',' || byte == self.closing
    }

    fn lex(&mut self, compact: bool) {
        let mut name = Vec::with_capacity(26);
        name.push(0);
        let mut in_comment = false;
        let mut collect_name = false;
        let mut visible = false;
        let mut going = self.cursor.more;
        while going {
            going = self.cursor.more;
            if in_comment {
                if self.cursor.line_end {
                    self.set(DEFAULT);
                    in_comment = false;
                }
            } else {
                if entry_start(self.cursor.previous as u8, self.cursor.current as u8) {
                    self.set(UNKNOWN_ENTRY);
                    self.advance(-1);
                    self.level += 1;
                    name.clear();
                    name.push(0);
                    collect_name = true;
                } else if matches!(self.cursor.state, ENTRY | UNKNOWN_ENTRY) {
                    let closing = match self.byte() {
                        b'{' => Some(b'}'),
                        b'(' => Some(b')'),
                        _ => None,
                    };
                    if let Some(closing) = closing {
                        self.closing = closing;
                        self.set(DEFAULT);
                        self.advance(if name == b"string\0" { PARAMETER } else { KEY });
                    }
                }
                if self.cursor.state == KEY && self.byte() == b',' {
                    self.set(DEFAULT);
                    self.advance(PARAMETER);
                } else if self.cursor.state == PARAMETER && self.byte() == b'=' {
                    self.value();
                }
                if self.cursor.state == PARAMETER && self.byte() == self.closing {
                    self.set(DEFAULT);
                    self.level -= 1;
                }
                if self.previous() != b'\\' && self.byte() == b'%' {
                    in_comment = true;
                    self.set(COMMENT);
                }
            }
            if matches!(self.cursor.state, ENTRY | UNKNOWN_ENTRY) {
                let byte = self.byte();
                collect_name &= byte.is_ascii_alphabetic();
                if collect_name {
                    name.pop();
                    name.push(byte.to_ascii_lowercase());
                    name.push(0);
                    let known = unsafe { notex_bibtex_keyword(self.words, name.as_ptr()) };
                    self.change(if known { ENTRY } else { UNKNOWN_ENTRY });
                }
            }
            if self.cursor.line_end {
                let mut level = self.previous_level;
                if !visible && compact {
                    level |= FOLD_WHITE;
                }
                if self.level > self.previous_level {
                    level |= FOLD_HEADER;
                }
                if level != self.level_at(self.line) {
                    self.set_level(self.line, level);
                }
                self.line += 1;
                self.previous_level = self.level;
                visible = false;
            }
            if !matches!(self.byte(), b'\t'..=b'\r' | b' ') {
                visible = true;
            }
            self.advance(-1);
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_bibtex_lex(
    context: *mut c_void,
    cursor: *mut Cursor,
    accessor: *mut c_void,
    words: *const c_void,
    line: isize,
    level: i32,
    compact: bool,
) {
    let mut lexer = Lexer {
        context,
        cursor: unsafe { &mut *cursor },
        accessor,
        words,
        line,
        previous_level: level,
        level,
        closing: 0,
    };
    lexer.lex(compact);
    unsafe { notex_bibtex_complete(context) };
    let flags = lexer.level_at(lexer.line) & !FOLD_MASK;
    lexer.set_level(lexer.line, lexer.previous_level | flags);
}
