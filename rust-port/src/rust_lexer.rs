//! Rust source lexing and folding based on the original Lexilla Rust lexer.
//! See lexilla/License.txt for the upstream licensing terms.

use std::ffi::{CStr, c_char, c_void};

use crate::lexlib::{
    accessor::{Accessor, PropSet},
    document::{IDocument, Position},
    lexer::{Lexer as LexerObject, LexicalClass, into_raw},
    module::{Create, LexerModule, valid_range},
    option_set::OptionSet,
    word_list::WordList,
};

const DEFAULT: i32 = 0;
const BLOCK_COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const BLOCK_DOC: i32 = 3;
const LINE_DOC: i32 = 4;
const NUMBER: i32 = 5;
const WORD: i32 = 6;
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
/// `NUM_RUST_KEYWORD_LISTS`.
const KEYWORD_LISTS: usize = 7;

struct FoldOptions<'a> {
    flags: u32,
    /// The custom start and end markers, present only when both are set.
    markers: Option<(&'a [u8], &'a [u8])>,
}

/// The lexer's view of the document through Lexilla's `Accessor`.
#[derive(Clone, Copy)]
struct Document(*mut Accessor);

impl Document {
    fn byte(&self, position: isize) -> u8 {
        unsafe { (*self.0).safe_get_char_at(position, 0) }
    }

    /// Styles up to `end`, clamped to the document, when that is past the
    /// start of the current segment.
    fn colour(&self, end: isize, style: i32) {
        let accessor = unsafe { &mut *self.0 };
        let capped = end.min(accessor.length());
        if capped > accessor.get_start_segment() as isize {
            accessor.colour_to((capped - 1) as usize, style);
        }
    }

    fn line(&self, position: isize) -> isize {
        unsafe { (*self.0).get_line(position) }
    }

    fn line_start(&self, line: isize) -> isize {
        unsafe { (*self.0).line_start(line) }
    }

    fn line_end(&self, line: isize) -> isize {
        unsafe { (*self.0).line_end(line) }
    }

    fn length(&self) -> isize {
        unsafe { (*self.0).length() }
    }

    fn set_state(&self, line: isize, state: i32) {
        unsafe { (*self.0).set_line_state(line, state) };
    }

    fn end_state(&self, position: isize, state: i32) {
        let line = self.line(position);
        if self.line_end(line) == position {
            self.set_state(line, state);
        }
    }

    fn previous_state(&self, position: isize) -> i32 {
        unsafe { (*self.0).get_line_state(self.line(position) - 1) }
    }

    fn matches(&self, position: isize, text: &[u8]) -> bool {
        text.iter()
            .enumerate()
            .all(|(offset, &byte)| self.byte(position + offset as isize) == byte)
    }
}

struct Lexer<'a> {
    document: Document,
    end: isize,
    words: &'a [WordList],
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

impl Lexer<'_> {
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

    /// The keyword style of a NUL-terminated identifier.
    fn keyword(&self, text: &[u8]) -> i32 {
        for (index, words) in self.words.iter().enumerate().take(KEYWORD_LISTS) {
            if words.in_list_cstr(text) {
                return WORD + index as i32;
            }
        }
        IDENTIFIER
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
            self.keyword(&text)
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
        unsafe { (*self.0).style_index_at(pos) }
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { (*self.0).level_at(line) }
    }

    fn set_level(&self, line: isize, value: i32) {
        unsafe { (*self.0).set_level(line, value) };
    }

    fn fold_marker(&self, pos: isize, marker: &[u8]) -> bool {
        unsafe { (*self.0).matches(pos, marker) }
    }

    fn fold(&self, start: isize, end: isize, initial: i32, options: &FoldOptions) {
        let length = self.length();
        let syntax = options.flags & 1 != 0;
        let multiline = options.flags & 2 != 0;
        let explicit = options.flags & 4 != 0;
        let anywhere = options.flags & 8 != 0;
        let compact = options.flags & 16 != 0;
        let at_else = options.flags & 32 != 0;
        let mut line = self.line(start);
        let mut line_next = self.line_start(line + 1);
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
                let direction = match options.markers {
                    Some((start_marker, end_marker)) => {
                        if self.fold_marker(pos, start_marker) {
                            1
                        } else if self.fold_marker(pos, end_marker) {
                            -1
                        } else {
                            0
                        }
                    }
                    None if byte == b'/' && self.byte(pos + 1) == b'/' => match self.byte(pos + 2) {
                        b'{' => 1,
                        b'}' => -1,
                        _ => 0,
                    },
                    None => 0,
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
                line_next = self.line_start(line + 1);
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

const SCLEX_RUST: i32 = 111;

const WORD_LISTS: &[&CStr] = &[
    c"Primary keywords and identifiers",
    c"Built in types",
    c"Other keywords",
    c"Keywords 4",
    c"Keywords 5",
    c"Keywords 6",
    c"Keywords 7",
];

static LEXICAL_CLASSES: [LexicalClass; 26] = [
    LexicalClass::new(0, c"SCE_RUST_DEFAULT", c"default", c"White space"),
    LexicalClass::new(1, c"SCE_RUST_COMMENTBLOCK", c"comment", c"Comment"),
    LexicalClass::new(2, c"SCE_RUST_COMMENTLINE", c"comment line", c"Line comment"),
    LexicalClass::new(3, c"SCE_RUST_COMMENTBLOCKDOC", c"comment documentation", c"Doc comment"),
    LexicalClass::new(4, c"SCE_RUST_COMMENTLINEDOC", c"comment documentation line", c"Doc comment line"),
    LexicalClass::new(5, c"SCE_RUST_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(6, c"SCE_RUST_WORD", c"keyword", c"Keywords"),
    LexicalClass::new(7, c"SCE_RUST_WORD2", c"identifier", c"Keywords 2"),
    LexicalClass::new(8, c"SCE_RUST_WORD3", c"identifier", c"Keywords 3"),
    LexicalClass::new(9, c"SCE_RUST_WORD4", c"identifier", c"Keywords 4"),
    LexicalClass::new(10, c"SCE_RUST_WORD5", c"identifier", c"Keywords 5"),
    LexicalClass::new(11, c"SCE_RUST_WORD6", c"identifier", c"Keywords 6"),
    LexicalClass::new(12, c"SCE_RUST_WORD7", c"identifier", c"Keywords 7"),
    LexicalClass::new(13, c"SCE_RUST_STRING", c"literal string", c"Regular string"),
    LexicalClass::new(14, c"SCE_RUST_STRINGR", c"literal string raw", c"Raw string"),
    LexicalClass::new(15, c"SCE_RUST_CHARACTER", c"literal string character", c"Character"),
    LexicalClass::new(16, c"SCE_RUST_OPERATOR", c"operator", c"Operator"),
    LexicalClass::new(17, c"SCE_RUST_IDENTIFIER", c"identifier", c"Identifier"),
    LexicalClass::new(18, c"SCE_RUST_LIFETIME", c"annotation", c"Lifetime"),
    LexicalClass::new(19, c"SCE_RUST_MACRO", c"macro preprocessor", c"Macro"),
    LexicalClass::new(20, c"SCE_RUST_LEXERROR", c"error", c"Lexical error"),
    LexicalClass::new(21, c"SCE_RUST_BYTESTRING", c"literal string", c"Byte string"),
    LexicalClass::new(22, c"SCE_RUST_BYTESTRINGR", c"literal string raw", c"Raw byte string"),
    LexicalClass::new(23, c"SCE_RUST_BYTECHARACTER", c"literal string character", c"Byte character"),
    LexicalClass::new(24, c"SCE_RUST_CSTRING", c"literal string", c"C string"),
    LexicalClass::new(25, c"SCE_RUST_CSTRINGR", c"literal string raw", c"Raw C string"),
];

/// `OptionsRust`.
struct Options {
    fold: bool,
    fold_syntax_based: bool,
    fold_comment: bool,
    fold_comment_multiline: bool,
    fold_comment_explicit: bool,
    fold_explicit_start: Vec<u8>,
    fold_explicit_end: Vec<u8>,
    fold_explicit_anywhere: bool,
    fold_compact: bool,
    /// Defined as a property but not used.
    fold_at_else_int: i32,
    fold_at_else: bool,
}

/// Lexilla's `LexerRust`.
struct LexerRust {
    keywords: [WordList; KEYWORD_LISTS],
    options: Options,
    option_set: OptionSet<Options>,
}

impl LexerRust {
    fn new() -> Self {
        let mut set = OptionSet::new();
        set.define_bool("fold", |o: &mut Options| &mut o.fold, "");
        set.define_bool("fold.comment", |o: &mut Options| &mut o.fold_comment, "");
        set.define_bool("fold.compact", |o: &mut Options| &mut o.fold_compact, "");
        set.define_bool("fold.at.else", |o: &mut Options| &mut o.fold_at_else, "");
        set.define_bool("fold.rust.syntax.based", |o: &mut Options| &mut o.fold_syntax_based,
            "Set this property to 0 to disable syntax based folding.");
        set.define_bool("fold.rust.comment.multiline", |o: &mut Options| &mut o.fold_comment_multiline,
            "Set this property to 0 to disable folding multi-line comments when fold.comment=1.");
        set.define_bool("fold.rust.comment.explicit", |o: &mut Options| &mut o.fold_comment_explicit,
            "Set this property to 0 to disable folding explicit fold points when fold.comment=1.");
        set.define_str("fold.rust.explicit.start", |o: &mut Options| &mut o.fold_explicit_start,
            "The string to use for explicit fold start points, replacing the standard //{.");
        set.define_str("fold.rust.explicit.end", |o: &mut Options| &mut o.fold_explicit_end,
            "The string to use for explicit fold end points, replacing the standard //}.");
        set.define_bool("fold.rust.explicit.anywhere", |o: &mut Options| &mut o.fold_explicit_anywhere,
            "Set this property to 1 to enable explicit fold points anywhere, not just in line comments.");
        set.define_int("lexer.rust.fold.at.else", |o: &mut Options| &mut o.fold_at_else_int,
            "This option enables Rust folding on a \"} else {\" line of an if statement.");
        set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: std::array::from_fn(|_| WordList::default()),
            options: Options {
                fold: false,
                fold_syntax_based: true,
                fold_comment: false,
                fold_comment_multiline: true,
                fold_comment_explicit: true,
                fold_explicit_start: Vec::new(),
                fold_explicit_end: Vec::new(),
                fold_explicit_anywhere: false,
                fold_compact: true,
                fold_at_else_int: -1,
                fold_at_else: false,
            },
            option_set: set,
        }
    }
}

impl LexerObject for LexerRust {
    fn property_names(&mut self) -> *const c_char {
        self.option_set.property_names()
    }
    fn property_type(&mut self, name: &[u8]) -> i32 {
        self.option_set.property_type(name)
    }
    fn describe_property(&mut self, name: &[u8]) -> *const c_char {
        self.option_set.describe_property(name)
    }
    fn property_set(&mut self, key: &[u8], value: &[u8]) -> Position {
        if self.option_set.property_set(&mut self.options, key, value) { 0 } else { -1 }
    }
    fn property_get(&mut self, key: &[u8]) -> *const c_char {
        self.option_set.property_get(key)
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        self.option_set.describe_word_list_sets()
    }
    // The original has no lower bound on `n`; NoteX rejects negative lists.
    fn word_list_set(&mut self, n: i32, list: &[u8]) -> Position {
        let changed = usize::try_from(n)
            .ok()
            .and_then(|n| self.keywords.get_mut(n))
            .is_some_and(|words| words.set(list, false));
        if changed { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let properties = PropSet::default();
        let mut accessor = unsafe { Accessor::new(document, &properties) };
        if !valid_range(start, length, accessor.length()) {
            return;
        }
        accessor.start_at(start);
        accessor.start_segment(start);
        Lexer {
            document: Document(&mut accessor),
            end: start.wrapping_add(length as usize) as isize,
            words: &self.keywords,
        }
        .lex(start as isize, init_style);
        accessor.flush();
    }
    fn fold(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let o = &self.options;
        if !o.fold {
            return;
        }
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if !valid_range(start, length, accessor.length()) {
            return;
        }
        let flags = [
            o.fold_syntax_based,
            o.fold_comment && o.fold_comment_multiline,
            o.fold_comment && o.fold_comment_explicit,
            o.fold_explicit_anywhere,
            o.fold_compact,
            o.fold_at_else,
        ]
        .into_iter()
        .enumerate()
        .fold(0, |flags, (bit, set)| flags | (u32::from(set) << bit));
        let markers = (!o.fold_explicit_start.is_empty() && !o.fold_explicit_end.is_empty())
            .then(|| (&o.fold_explicit_start[..], &o.fold_explicit_end[..]));
        let end = start.wrapping_add(length as usize) as isize;
        Document(&mut accessor).fold(start as isize, end, init_style, &FoldOptions { flags, markers });
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"rust".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_RUST
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerRust::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_RUST,
    name: c"rust",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
