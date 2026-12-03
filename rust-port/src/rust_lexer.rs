//! Rust source lexing and folding based on the original Lexilla Rust lexer.
//! See lexilla/License.txt for the upstream licensing terms.

use std::ffi::{c_char, c_void};

const DEFAULT: i32 = 0;
const BLOCK_COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const BLOCK_DOC: i32 = 3;
const LINE_DOC: i32 = 4;
const NUMBER: i32 = 5;
const STRING: i32 = 13;
const RAW_STRING: i32 = 14;
const CHARACTER: i32 = 15;
const OPERATOR: i32 = 16;
const IDENTIFIER: i32 = 17;
const LIFETIME: i32 = 18;
const MACRO: i32 = 19;
const ERROR: i32 = 20;
const BYTE_STRING: i32 = 21;
const RAW_BYTE_STRING: i32 = 22;
const BYTE_CHARACTER: i32 = 23;
const C_STRING: i32 = 24;
const RAW_C_STRING: i32 = 25;
const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
const MAX_IDENTIFIER: usize = 1023;

#[repr(C)]
struct FoldOptions {
    flags: u32,
    explicit_start: *const c_char,
    explicit_end: *const c_char,
}

unsafe extern "C-unwind" {
    fn notex_rust_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_rust_colour(accessor: *mut c_void, end: isize, style: i32);
    fn notex_rust_keyword(words: *const c_void, text: *const u8) -> i32;
    fn notex_rust_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_rust_line_start(accessor: *mut c_void, line: isize) -> isize;
    fn notex_rust_line_end(accessor: *mut c_void, line: isize) -> isize;
    fn notex_rust_line_state(accessor: *mut c_void, line: isize) -> i32;
    fn notex_rust_set_line_state(accessor: *mut c_void, line: isize, state: i32);
    fn notex_rust_style_at(accessor: *mut c_void, position: isize) -> i32;
    fn notex_rust_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_rust_set_level(accessor: *mut c_void, line: isize, level: i32);
    fn notex_rust_fold_marker(
        accessor: *mut c_void,
        position: isize,
        marker: *const c_char,
    ) -> bool;
    fn notex_rust_length(accessor: *mut c_void) -> isize;
}

struct Document(*mut c_void);

impl Document {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_rust_byte(self.0, position) }
    }

    fn colour(&self, end: isize, style: i32) {
        unsafe { notex_rust_colour(self.0, end, style) };
    }

    fn line(&self, position: isize) -> isize {
        unsafe { notex_rust_line(self.0, position) }
    }

    fn line_end(&self, line: isize) -> isize {
        unsafe { notex_rust_line_end(self.0, line) }
    }

    fn set_state(&self, line: isize, state: i32) {
        unsafe { notex_rust_set_line_state(self.0, line, state) };
    }

    fn end_state(&self, position: isize, state: i32) {
        let line = self.line(position);
        if self.line_end(line) == position {
            self.set_state(line, state);
        }
    }

    fn previous_state(&self, position: isize) -> i32 {
        unsafe { notex_rust_line_state(self.0, self.line(position) - 1) }
    }

    fn matches(&self, position: isize, text: &[u8]) -> bool {
        text.iter()
            .enumerate()
            .all(|(offset, &byte)| self.byte(position + offset as isize) == byte)
    }
}

struct Lexer {
    document: Document,
    end: isize,
    words: *const c_void,
}

#[derive(Clone, Copy)]
enum Comment {
    Unclassified,
    Ordinary,
    Documentation,
}

impl Comment {
    fn style(self, looks_documented: bool, block: bool) -> i32 {
        let documented = matches!(self, Self::Documentation)
            || matches!(self, Self::Unclassified) && looks_documented;
        match (block, documented) {
            (true, true) => BLOCK_DOC,
            (true, false) => BLOCK_COMMENT,
            (false, true) => LINE_DOC,
            (false, false) => LINE_COMMENT,
        }
    }
}

impl Lexer {
    fn lex(&self, mut pos: isize, initial: i32) {
        let doc = &self.document;
        match initial {
            BLOCK_COMMENT | BLOCK_DOC => {
                let comment = if initial == BLOCK_DOC {
                    Comment::Documentation
                } else {
                    Comment::Ordinary
                };
                let level = doc.previous_state(pos);
                self.block_comment(&mut pos, comment, level);
            }
            LINE_COMMENT | LINE_DOC => {
                let comment = if initial == LINE_DOC {
                    Comment::Documentation
                } else {
                    Comment::Ordinary
                };
                self.line_comment(&mut pos, comment);
            }
            STRING | BYTE_STRING => self.regular_string(&mut pos, initial),
            RAW_STRING | RAW_BYTE_STRING | C_STRING | RAW_C_STRING => {
                let hashes = doc.previous_state(pos);
                self.raw_contents(&mut pos, hashes, initial);
            }
            _ => {}
        }
        while pos < self.end {
            let current = doc.byte(pos);
            let next = doc.byte(pos + 1);
            let following = doc.byte(pos + 2);
            match (current, next, following) {
                (b'#', b'!', trailing) if pos == 0 && trailing != b'[' => {
                    pos += 2;
                    self.line_comment(&mut pos, Comment::Ordinary);
                }
                (byte, _, _) if lex_space(byte) => {
                    while pos < self.end && lex_space(doc.byte(pos)) {
                        doc.end_state(pos, 0);
                        pos += 1;
                    }
                    doc.colour(pos, DEFAULT);
                }
                (b'/', b'/', _) => {
                    pos += 2;
                    self.line_comment(&mut pos, Comment::Unclassified);
                }
                (b'/', b'*', _) => {
                    pos += 2;
                    self.block_comment(&mut pos, Comment::Unclassified, 1);
                }
                (b'r', b'#', byte) if identifier_start(byte) => {
                    pos += 2;
                    self.identifier(&mut pos, true);
                }
                (b'r', b'#' | b'"', _) => self.raw_string(&mut pos, RAW_STRING),
                (b'b', b'r', b'#' | b'"') => {
                    pos += 1;
                    self.raw_string(&mut pos, RAW_BYTE_STRING);
                }
                (b'c', b'r', b'#' | b'"') => {
                    pos += 1;
                    self.raw_string(&mut pos, RAW_C_STRING);
                }
                (b'b', b'"', _) => {
                    pos += 2;
                    self.regular_string(&mut pos, BYTE_STRING);
                }
                (b'c', b'"', _) => {
                    pos += 2;
                    self.regular_string(&mut pos, C_STRING);
                }
                (b'b', b'\'', _) => {
                    pos += 1;
                    self.character(&mut pos, true);
                }
                (byte, _, _) if identifier_start(byte) => self.identifier(&mut pos, false),
                (byte, _, _) if byte.is_ascii_digit() => self.number(&mut pos),
                (b'<', b'<', b'=') | (b'>', b'>', b'=') => {
                    pos += 3;
                    doc.colour(pos, OPERATOR);
                }
                (a, b, _) if operator_pair(a, b) => {
                    pos += 2;
                    doc.colour(pos, OPERATOR);
                }
                (byte, _, _) if operator_byte(byte) => {
                    pos += 1;
                    doc.colour(pos, OPERATOR);
                }
                (b'\'', _, _) => self.character(&mut pos, false),
                (b'"', _, _) => {
                    pos += 1;
                    self.regular_string(&mut pos, STRING);
                }
                _ => {
                    pos += 1;
                    doc.colour(pos, ERROR);
                }
            }
        }
        doc.colour(pos, DEFAULT);
    }

    fn identifier(&self, pos: &mut isize, raw: bool) {
        let doc = &self.document;
        let start = *pos;
        while identifier_continue(doc.byte(*pos)) {
            *pos += 1;
        }
        if !raw && doc.byte(*pos) == b'!' {
            *pos += 1;
            doc.colour(*pos, MACRO);
            return;
        }
        let mut text = [0; MAX_IDENTIFIER + 1];
        let length = ((*pos - start) as usize).min(MAX_IDENTIFIER);
        for (offset, byte) in text[..length].iter_mut().enumerate() {
            *byte = doc.byte(start + offset as isize);
        }
        let style = if raw {
            if matches!(&text[..length], b"crate" | b"self" | b"super" | b"Self") {
                ERROR
            } else {
                IDENTIFIER
            }
        } else {
            unsafe { notex_rust_keyword(self.words, text.as_ptr()) }
        };
        doc.colour(*pos, style);
    }

    fn digits(&self, pos: &mut isize, base: u32) -> bool {
        let start = *pos;
        loop {
            let byte = self.document.byte(*pos);
            if byte != b'_' && !char::from(byte).is_digit(base) {
                return *pos != start;
            }
            *pos += 1;
        }
    }

    fn number(&self, pos: &mut isize) {
        let doc = &self.document;
        let base = if doc.byte(*pos) == b'0' {
            match doc.byte(*pos + 1) {
                b'x' => 16,
                b'b' => 2,
                b'o' => 8,
                _ => 10,
            }
        } else {
            10
        };
        if base != 10 {
            *pos += 2;
        }
        let mut error = !self.digits(pos, base);
        let byte = doc.byte(*pos);
        if matches!(byte, b'u' | b'i') {
            *pos += 1;
            let suffixes: &[&[u8]] = &[b"8", b"16", b"32", b"64", b"128", b"size"];
            if let Some(suffix) = suffixes.iter().find(|suffix| doc.matches(*pos, suffix)) {
                *pos += suffix.len() as isize;
            } else {
                error = true;
            }
        } else if !error {
            let next = doc.byte(*pos + 1);
            if byte == b'.' && !identifier_start(next) && next != b'.' {
                error |= base != 10;
                *pos += 1;
                self.digits(pos, 10);
            }
            if matches!(doc.byte(*pos), b'e' | b'E') {
                error |= base != 10;
                *pos += 1;
                if matches!(doc.byte(*pos), b'-' | b'+') {
                    *pos += 1;
                }
                error |= !self.digits(pos, 10);
            }
            if doc.byte(*pos) == b'f' {
                error |= base != 10;
                *pos += 1;
                if doc.matches(*pos, b"32") || doc.matches(*pos, b"64") {
                    *pos += 2;
                } else {
                    error = true;
                }
            }
        }
        doc.colour(*pos, if error { ERROR } else { NUMBER });
    }

    fn hex_escape(&self, pos: &mut isize, digits: usize, stop_early: bool) -> bool {
        let start = *pos;
        while self.document.byte(*pos).is_ascii_hexdigit() {
            *pos += 1;
            if stop_early && *pos - start == digits as isize {
                return true;
            }
        }
        *pos - start == digits as isize
    }

    fn unicode_escape(&self, pos: &mut isize, stop_early: bool) -> bool {
        if self.document.byte(*pos) != b'{' {
            return self.hex_escape(pos, 4, stop_early);
        }
        *pos += 1;
        let start = *pos;
        while *pos - start < 6 && self.document.byte(*pos).is_ascii_hexdigit() {
            *pos += 1;
        }
        if *pos != start && self.document.byte(*pos) == b'}' {
            *pos += 1;
            true
        } else {
            false
        }
    }

    fn character(&self, pos: &mut isize, ascii: bool) {
        let doc = &self.document;
        *pos += 1;
        let mut first = true;
        let lifetime = !ascii && identifier_start(doc.byte(*pos));
        let valid = loop {
            let byte = doc.byte(*pos);
            match byte {
                b'\\' => {
                    let next = doc.byte(*pos + 1);
                    let valid = match next {
                        byte if character_escape(byte) => {
                            *pos += 2;
                            true
                        }
                        b'x' => {
                            *pos += 2;
                            self.hex_escape(pos, 2, false)
                        }
                        b'u' if !ascii => {
                            *pos += 2;
                            self.unicode_escape(pos, false)
                        }
                        b'U' if !ascii => {
                            *pos += 2;
                            self.hex_escape(pos, 8, false)
                        }
                        _ => false,
                    };
                    break valid;
                }
                b'\'' => break !first,
                b'\t' | b'\n' | b'\r' | 0 => break false,
                byte if ascii && !byte.is_ascii() => break false,
                byte if !identifier_continue(byte) && !first => break true,
                _ => {
                    *pos += 1;
                    first = false;
                }
            }
        };
        let closing = doc.byte(*pos) == b'\'';
        let style = if lifetime && !closing {
            LIFETIME
        } else if valid && closing {
            *pos += 1;
            if ascii { BYTE_CHARACTER } else { CHARACTER }
        } else {
            ERROR
        };
        doc.colour(*pos, style);
    }

    fn block_comment(&self, pos: &mut isize, comment: Comment, mut level: i32) {
        let doc = &self.document;
        let looks_documented = match doc.byte(*pos) {
            b'*' => !matches!(doc.byte(*pos + 1), b'*' | b'/'),
            b'!' => true,
            _ => false,
        };
        let style = comment.style(looks_documented, true);
        loop {
            let byte = doc.byte(*pos);
            let next = doc.byte(*pos + 1);
            doc.end_state(*pos, level);
            match (byte, next) {
                (b'*', b'/') => {
                    *pos += 2;
                    level = level.saturating_sub(1);
                    if level == 0 {
                        doc.set_state(doc.line(*pos), 0);
                        break;
                    }
                }
                (b'/', b'*') => {
                    *pos += 2;
                    level = level.saturating_add(1);
                }
                (b'*' | b'/', _) => *pos += 1,
                _ if *pos < self.end => *pos += 1,
                _ => {}
            }
            if *pos >= self.end {
                break;
            }
        }
        doc.colour(*pos, style);
    }

    fn line_comment(&self, pos: &mut isize, comment: Comment) {
        let doc = &self.document;
        let looks_documented = match doc.byte(*pos) {
            b'/' if *pos < self.end => {
                *pos += 1;
                doc.byte(*pos) != b'/'
            }
            b'!' => true,
            _ => false,
        };
        *pos = doc.line_end(doc.line(*pos));
        doc.set_state(doc.line(*pos), DEFAULT);
        doc.colour(*pos, comment.style(looks_documented, false));
    }

    fn regular_string(&self, pos: &mut isize, style: i32) {
        let doc = &self.document;
        while doc.byte(*pos) != b'"' {
            if *pos >= self.end {
                doc.colour(*pos, style);
                return;
            }
            doc.end_state(*pos, 0);
            let byte = doc.byte(*pos);
            if byte == b'\\' {
                let next = doc.byte(*pos + 1);
                let valid = match next {
                    byte if character_escape(byte) || matches!(byte, b'\r' | b'\n') => {
                        *pos += 2;
                        true
                    }
                    b'x' => {
                        *pos += 2;
                        self.hex_escape(pos, 2, true)
                    }
                    b'u' if style != BYTE_STRING => {
                        *pos += 2;
                        self.unicode_escape(pos, true)
                    }
                    b'U' if style != BYTE_STRING => {
                        *pos += 2;
                        self.hex_escape(pos, 8, true)
                    }
                    _ => {
                        *pos += 1;
                        false
                    }
                };
                if !valid {
                    doc.colour(*pos, style);
                    return;
                }
            } else if style == BYTE_STRING && !byte.is_ascii() {
                doc.colour(*pos, style);
                return;
            } else {
                *pos += 1;
            }
        }
        *pos += 1;
        doc.colour(*pos, style);
    }

    fn raw_string(&self, pos: &mut isize, style: i32) {
        let doc = &self.document;
        *pos += 1;
        let mut hashes = 0i32;
        while doc.byte(*pos) == b'#' {
            hashes = hashes.saturating_add(1);
            *pos += 1;
        }
        if doc.byte(*pos) == b'"' {
            *pos += 1;
            self.raw_contents(pos, hashes, style);
        } else {
            doc.colour(*pos, ERROR);
        }
    }

    fn raw_contents(&self, pos: &mut isize, hashes: i32, style: i32) {
        let doc = &self.document;
        loop {
            doc.end_state(*pos, hashes);
            let byte = doc.byte(*pos);
            if byte == b'"' {
                *pos += 1;
                let mut trailing = 0;
                while trailing < hashes && doc.byte(*pos) == b'#' {
                    trailing += 1;
                    *pos += 1;
                }
                if trailing == hashes {
                    doc.set_state(doc.line(*pos), 0);
                    break;
                }
            } else if *pos >= self.end || style == RAW_BYTE_STRING && !byte.is_ascii() {
                break;
            } else {
                *pos += 1;
            }
        }
        doc.colour(*pos, style);
    }
}

impl Document {
    fn style(&self, pos: isize) -> i32 {
        unsafe { notex_rust_style_at(self.0, pos) }
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { notex_rust_level(self.0, line) }
    }

    fn set_level(&self, line: isize, value: i32) {
        unsafe { notex_rust_set_level(self.0, line, value) };
    }

    fn fold(&self, start: isize, end: isize, initial: i32, options: &FoldOptions) {
        let length = unsafe { notex_rust_length(self.0) };
        let syntax = options.flags & 1 != 0;
        let multiline = options.flags & 2 != 0;
        let explicit = options.flags & 4 != 0;
        let anywhere = options.flags & 8 != 0;
        let compact = options.flags & 16 != 0;
        let at_else = options.flags & 32 != 0;
        let mut line = self.line(start);
        let mut line_next = unsafe { notex_rust_line_start(self.0, line + 1) };
        let mut current = if line > 0 {
            self.level(line - 1) >> 16
        } else {
            FOLD_BASE
        };
        let mut minimum = current;
        let mut next = current;
        let mut previous = initial;
        let mut visible = false;
        let mut line_comment = false;
        for pos in start..end {
            let byte = self.byte(pos);
            let style = self.style(pos);
            let following = self.style(pos + 1);
            let line_ending = pos == line_next - 1;
            line_comment |= matches!(style, LINE_COMMENT | LINE_DOC);
            if multiline && stream_comment(style) && !line_comment {
                if !stream_comment(previous) {
                    next = next.saturating_add(1);
                } else if !stream_comment(following) && !line_ending {
                    next = next.saturating_sub(1);
                }
            }
            if explicit && (style == LINE_COMMENT || anywhere) {
                let direction = if options.explicit_start.is_null() {
                    if byte == b'/' && self.byte(pos + 1) == b'/' {
                        match self.byte(pos + 2) {
                            b'{' => 1,
                            b'}' => -1,
                            _ => 0,
                        }
                    } else {
                        0
                    }
                } else if unsafe { notex_rust_fold_marker(self.0, pos, options.explicit_start) } {
                    1
                } else if unsafe { notex_rust_fold_marker(self.0, pos, options.explicit_end) } {
                    -1
                } else {
                    0
                };
                next = next.saturating_add(direction);
            }
            if syntax && style == OPERATOR {
                match byte {
                    b'{' => {
                        minimum = minimum.min(next);
                        next = next.saturating_add(1);
                    }
                    b'}' => next = next.saturating_sub(1),
                    _ => {}
                }
            }
            visible |= !matches!(byte, b' ' | b'\t'..=b'\r');
            if line_ending || pos == end - 1 {
                let level = if syntax && at_else { minimum } else { current };
                let mut packed = level | (next << 16);
                if !visible && compact {
                    packed |= FOLD_WHITE;
                }
                if level < next {
                    packed |= FOLD_HEADER;
                }
                if packed != self.level(line) {
                    self.set_level(line, packed);
                }
                line += 1;
                line_next = unsafe { notex_rust_line_start(self.0, line + 1) };
                current = next;
                minimum = next;
                if line_ending && pos == length - 1 {
                    self.set_level(line, (current | (current << 16)) | FOLD_WHITE);
                }
                visible = false;
                line_comment = false;
            }
            previous = style;
        }
    }
}

fn stream_comment(style: i32) -> bool {
    matches!(style, BLOCK_COMMENT | BLOCK_DOC)
}

// The native adapter owns the accessor, the input range and the keyword lists.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_rust_lex(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    initial: i32,
    words: *const c_void,
) {
    Lexer {
        document: Document(accessor),
        end,
        words,
    }
    .lex(start, initial);
}

// The options and any explicit marker strings remain live until folding ends.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_rust_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    initial: i32,
    options: *const FoldOptions,
) {
    Document(accessor).fold(start, end, initial, unsafe { &*options });
}

fn lex_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn identifier_start(byte: u8) -> bool {
    !byte.is_ascii() || byte.is_ascii_alphabetic() || byte == b'_'
}

fn identifier_continue(byte: u8) -> bool {
    identifier_start(byte) || byte.is_ascii_digit()
}

fn character_escape(byte: u8) -> bool {
    matches!(byte, b'n' | b'r' | b't' | b'\\' | b'\'' | b'"' | b'0')
}

fn operator_pair(first: u8, second: u8) -> bool {
    matches!(
        (first, second),
        (b'.', b'.')
            | (b':', b':')
            | (b'<', b'<')
            | (b'>', b'>')
            | (b'=' | b'-', b'>')
            | (b'&', b'&')
            | (b'|', b'|')
            | (
                b'!' | b'<' | b'>' | b'=' | b'-' | b'&' | b'|' | b'+' | b'*' | b'/' | b'^' | b'%',
                b'='
            )
    )
}

fn operator_byte(byte: u8) -> bool {
    matches!(
        byte,
        b';' | b','
            | b'('
            | b')'
            | b'{'
            | b'}'
            | b'['
            | b']'
            | b'@'
            | b'#'
            | b'~'
            | b'+'
            | b'*'
            | b'/'
            | b'^'
            | b'%'
            | b'.'
            | b':'
            | b'!'
            | b'<'
            | b'>'
            | b'='
            | b'-'
            | b'&'
            | b'|'
            | b'$'
            | b'?'
    )
}
