//! SINEX styling based on the vendored Lexilla lexer by Franck Reinquin.
//! Copyright 1998–2002 Neil Hodgson. See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const BLOCK_START: i32 = 2;
const BLOCK_END: i32 = 3;
const DATE: i32 = 4;
const NUMBER: i32 = 5;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_HEADER: i32 = 0x2000;

unsafe extern "C-unwind" {
    fn notex_sinex_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_sinex_paint(accessor: *mut c_void, end: isize, style: i32);
    fn notex_sinex_style(accessor: *mut c_void, position: isize) -> i32;
    fn notex_sinex_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_sinex_line_start(accessor: *mut c_void, line: isize) -> isize;
    fn notex_sinex_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_sinex_set_level(accessor: *mut c_void, line: isize, level: i32);
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

struct Accessor(*mut c_void);

impl Accessor {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_sinex_byte(self.0, position) }
    }

    fn line_end(&self, position: isize) -> bool {
        let byte = self.byte(position);
        byte == b'\n' || byte == b'\r' && self.byte(position + 1) != b'\n'
    }

    fn paint(&self, end: isize, style: i32) {
        unsafe { notex_sinex_paint(self.0, end, style) };
    }

    fn style(&self, position: isize) -> i32 {
        unsafe { notex_sinex_style(self.0, position) }
    }

    fn line_start(&self, line: isize) -> isize {
        unsafe { notex_sinex_line_start(self.0, line) }
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { notex_sinex_level(self.0, line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        unsafe { notex_sinex_set_level(self.0, line, level) };
    }

    fn date(&self, start: isize, end: isize) -> bool {
        end - start >= 12
            && (0..12).all(|offset| {
                let byte = self.byte(start + offset);
                if matches!(offset, 2 | 6) {
                    byte == b':'
                } else {
                    byte.is_ascii_digit()
                }
            })
    }

    fn number(&self, mut start: isize, end: isize) -> bool {
        if start < end && matches!(self.byte(start), b'+' | b'-') {
            start += 1;
        }
        let digits_begin = start;
        while start < end && self.byte(start).is_ascii_digit() {
            start += 1;
        }
        let has_whole_digits = start > digits_begin;
        let mut has_fraction_digits = false;
        if start < end && self.byte(start) == b'.' {
            start += 1;
            let fraction_start = start;
            while start < end && self.byte(start).is_ascii_digit() {
                start += 1;
            }
            has_fraction_digits = start > fraction_start;
        }
        if !has_whole_digits && !has_fraction_digits {
            return false;
        }
        if start == end {
            return true;
        }
        if !matches!(self.byte(start), b'e' | b'E' | b'd' | b'D') {
            return false;
        }
        start += 1;
        if start < end && matches!(self.byte(start), b'+' | b'-') {
            start += 1;
        }
        start < end && (start..end).all(|position| self.byte(position).is_ascii_digit())
    }

    fn color_line(&self, start: isize, end: isize) {
        let line_style = match self.byte(start) {
            b'*' => COMMENT,
            b'+' => BLOCK_START,
            b'-' => BLOCK_END,
            _ => DEFAULT,
        };
        if line_style != DEFAULT {
            self.paint(end - 1, line_style);
            return;
        }
        let mut start = start;
        while start < end {
            let Some(whitespace) = (start..end).find(|&position| space(self.byte(position))) else {
                break;
            };
            if self.date(start, whitespace) {
                self.paint(whitespace - 1, DATE);
            } else if self.number(start, whitespace) {
                self.paint(whitespace - 1, NUMBER);
            }
            start = (whitespace..end)
                .find(|&position| !space(self.byte(position)))
                .unwrap_or(end);
            self.paint(start - 1, DEFAULT);
        }
        self.paint(end - 1, DEFAULT);
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_sinex_lex(accessor: *mut c_void, start: isize, end: isize) {
    let accessor = Accessor(accessor);
    let mut line = start;
    for position in start..end {
        if accessor.line_end(position) {
            accessor.color_line(line, position + 1);
            line = position + 1;
        }
    }
    if line < end {
        accessor.color_line(line, end);
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_sinex_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    fold_comments: bool,
) {
    let accessor = Accessor(accessor);
    if accessor.line_end(start) {
        return;
    }
    let first_line = unsafe { notex_sinex_line(accessor.0, start) };
    let mut line = first_line;
    while line > 0 && accessor.style(accessor.line_start(line - 1)) == COMMENT {
        line -= 1;
    }
    let start = if line == first_line {
        start
    } else {
        accessor.line_start(line)
    };
    let mut previous = accessor.level(line) & FOLD_MASK;
    let mut next = previous;
    let mut comments = 0;
    for position in start..end {
        if !accessor.line_end(position) {
            continue;
        }
        let style = accessor.style(position);
        let mut current = next;
        if fold_comments {
            if style == COMMENT {
                comments += 1;
                if comments == 2 {
                    current += 1;
                }
            } else {
                if comments >= 2 {
                    current -= 1;
                }
                comments = 0;
            }
            next = current;
        }
        match style {
            BLOCK_START => next += 1,
            BLOCK_END => next -= 1,
            _ => {}
        }
        accessor.set_level(line, current);
        if current > previous {
            let level = previous | FOLD_HEADER;
            if level != accessor.level(line - 1) {
                accessor.set_level(line - 1, level);
            }
        }
        line += 1;
        previous = current;
    }
    accessor.set_level(line, next | (accessor.level(line) & !FOLD_MASK));
}
