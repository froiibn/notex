//! Byte styling and folding for Lexilla's YAML lexer.
//! Ported from lexilla/lexers/LexYAML.cxx, Copyright 2003- by Sean O'Dell.
//! See lexilla/License.txt for license terms.

use crate::lexlib::{
    accessor::Accessor as Styler,
    module::{Create, Keywords, LexerModule, valid_range},
    word_list::WordList,
};
use std::ffi::{CStr, c_char, c_void};

const CHUNK: usize = 4096;
const FOLD_BASE: i32 = 0x400;
const FOLD_NUMBER: i32 = 0xfff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

const STATE_MASK: i32 = !0xffff;
const DOCUMENT: i32 = 1 << 16;
const VALUE: i32 = 2 << 16;
const COMMENT: i32 = 3 << 16;
const TEXT_PARENT: i32 = 4 << 16;
const TEXT: i32 = 5 << 16;

#[derive(Clone, Copy)]
#[repr(i32)]
enum Style {
    Default = 0,
    Comment = 1,
    Identifier = 2,
    Keyword = 3,
    Number = 4,
    Reference = 5,
    Document = 6,
    Text = 7,
    Error = 8,
    Operator = 9,
}

// The native adapter's callbacks over the Rust lexer runtime; `styler` is an
// `Accessor` (`Styler` here) and `keywords` a `WordList`.
#[inline]
unsafe fn accessor<'a>(styler: *mut c_void) -> &'a mut Styler {
    unsafe { &mut *styler.cast::<Styler>() }
}

unsafe fn notex_yaml_read(styler: *mut c_void, start: usize, count: usize, output: *mut u8) {
    let styler = unsafe { accessor(styler) };
    let has_next = start.wrapping_add(count) < styler.length() as usize;
    unsafe {
        styler.multi_byte_access().get_char_range(
            output,
            start as isize,
            count.wrapping_add(usize::from(has_next)) as isize,
        )
    };
    if !has_next {
        unsafe { *output.add(count) = 0 };
    }
}

unsafe fn notex_yaml_colour_to(styler: *mut c_void, end: usize, style: i32) {
    let styler = unsafe { accessor(styler) };
    if end > styler.get_start_segment() {
        styler.colour_to(end - 1, style);
    }
}

unsafe fn notex_yaml_in_words(keywords: *const c_void, word: *const c_char) -> i32 {
    let word = unsafe { CStr::from_ptr(word) }.to_bytes();
    i32::from(unsafe { &*keywords.cast::<WordList>() }.in_list_cstr(word))
}

unsafe fn notex_yaml_line(styler: *mut c_void, position: isize) -> isize {
    unsafe { accessor(styler) }.get_line(position)
}

unsafe fn notex_yaml_length(styler: *mut c_void) -> isize {
    unsafe { accessor(styler) }.length()
}

unsafe fn notex_yaml_line_state(styler: *mut c_void, line: isize) -> i32 {
    unsafe { accessor(styler) }.get_line_state(line)
}

unsafe fn notex_yaml_set_line_state(styler: *mut c_void, line: isize, state: i32) {
    unsafe { accessor(styler) }.set_line_state(line, state);
}

unsafe fn notex_yaml_indent(styler: *mut c_void, line: isize) -> i32 {
    let mut flags = 0;
    unsafe { accessor(styler) }.indent_amount(line, Some(&mut flags), None)
}

unsafe fn notex_yaml_comment(styler: *mut c_void, line: isize) -> i32 {
    let styler = unsafe { accessor(styler) };
    let start = styler.line_start(line);
    i32::from(styler.at(start) == b'#')
}

unsafe fn notex_yaml_set_level(styler: *mut c_void, line: isize, level: i32) {
    unsafe { accessor(styler) }.set_level(line, level);
}

fn lex_yaml(start: usize, length: isize, _: i32, keywords: Keywords, styler: &mut Styler) {
    if valid_range(start, length, styler.length()) {
        styler.start_at(start);
        styler.start_segment(start);
        let words: *const WordList = keywords[0];
        let styler: *mut Styler = styler;
        unsafe { notex_yaml_lex(styler.cast(), words.cast(), start, start + length as usize) };
    }
}

fn fold_yaml(start: usize, length: isize, _: i32, _: Keywords, styler: &mut Styler) {
    if valid_range(start, length, styler.length()) {
        let fold_comments = styler.get_property_int(b"fold.comment.yaml", 0);
        let styler: *mut Styler = styler;
        unsafe { notex_yaml_fold(styler.cast(), start as isize, start as isize + length, fold_comments) };
    }
}

pub static MODULE: LexerModule = LexerModule {
    language: 48, // SCLEX_YAML
    name: c"yaml",
    create: Create::Functions { lexer: lex_yaml, folder: Some(fold_yaml), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords"]),
};

#[derive(Clone, Copy)]
struct Document(*mut c_void);

impl Document {
    fn line(self, position: isize) -> isize {
        unsafe { notex_yaml_line(self.0, position) }
    }

    fn indent(self, line: isize) -> i32 {
        unsafe { notex_yaml_indent(self.0, line) }
    }

    fn is_comment(self, line: isize) -> bool {
        unsafe { notex_yaml_comment(self.0, line) != 0 }
    }

    fn set_level(self, line: isize, level: i32) {
        unsafe { notex_yaml_set_level(self.0, line, level) };
    }

    fn line_state(self, line: isize) -> i32 {
        unsafe { notex_yaml_line_state(self.0, line) }
    }

    fn set_line_state(self, line: isize, state: i32) {
        unsafe { notex_yaml_set_line_state(self.0, line, state) };
    }

    fn colour_to(self, end: usize, style: Style) {
        unsafe { notex_yaml_colour_to(self.0, end, style as i32) };
    }
}

fn ascii_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}

fn empty_line(text: &[u8]) -> bool {
    text.iter()
        .take_while(|&&byte| byte != 0)
        .all(|&byte| matches!(byte, b'\n' | b'\r'))
}

fn in_keywords(keywords: *const c_void, mut value: &[u8]) -> bool {
    while let [prefix @ .., b' '] = value {
        value = prefix;
    }
    let mut word = [0; 100];
    if value.len() >= word.len() {
        return false;
    }
    word[..value.len()].copy_from_slice(value);
    unsafe { notex_yaml_in_words(keywords, word.as_ptr().cast()) != 0 }
}

fn first_comment(text: &[u8], start: usize, end: usize) -> usize {
    let mut quoted = false;
    for index in start..end {
        match text[index] {
            b'\'' | b'"' => quoted = !quoted,
            b'#' if !quoted && ascii_space(text[index - 1]) => return index,
            _ => {}
        }
    }
    end
}

struct Line {
    document: Document,
    keywords: *const c_void,
    number: isize,
    start: usize,
}

impl Line {
    fn state(&self, state: i32) {
        self.document.set_line_state(self.number, state);
    }

    fn colour(&self, end: usize, style: Style) {
        self.document.colour_to(self.start + end, style);
    }

    fn value(&self, text: &mut [u8], length: usize, mut start: usize, indent: i32) {
        while start < length && ascii_space(text[start]) {
            start += 1;
        }
        let mut end = length;
        while end > start && ascii_space(text[end - 1]) {
            end -= 1;
        }
        text[end] = 0;

        if matches!(text[start], b'|' | b'>') {
            let mut next = start + 1;
            if matches!(text[next], b'+' | b'-') {
                next += 1;
            }
            while next < length && ascii_space(text[next]) {
                next += 1;
            }
            match text[next] {
                0 => {
                    self.state(TEXT_PARENT | indent);
                    self.colour(length, Style::Default);
                }
                b'#' => {
                    self.state(TEXT_PARENT | indent);
                    self.colour(next, Style::Default);
                    self.colour(length, Style::Comment);
                }
                _ => self.colour(length, Style::Error),
            }
            return;
        }
        if text[start] == b'#' {
            self.colour(start, Style::Default);
            self.colour(length, Style::Comment);
            return;
        }

        let comment = first_comment(text, start, length);
        let value = &text[start..comment];
        self.state(VALUE);
        let style = if matches!(text[start], b'&' | b'*') {
            Style::Reference
        } else if !value.is_empty() && in_keywords(self.keywords, value) {
            Style::Keyword
        } else if value.first().is_none_or(|&byte| byte == 0) {
            self.colour(length, Style::Default);
            return;
        } else if value
            .iter()
            .copied()
            .take_while(|&byte| byte != 0)
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'-' | b'.' | b',' | b' '))
        {
            Style::Number
        } else {
            Style::Default
        };
        self.colour(comment, style);
        if comment < length {
            self.colour(length, Style::Comment);
        }
    }

    fn style(&self, text: &mut Vec<u8>) {
        let length = text.len();
        text.push(0);
        let indent = text.iter().take_while(|&&byte| byte == b' ').count();
        if self.number > 0 {
            let parent = self.document.line_state(self.number - 1);
            let parent_indent = parent & !STATE_MASK;
            if matches!(parent & STATE_MASK, TEXT | TEXT_PARENT)
                && (indent > parent_indent as usize || empty_line(text))
            {
                self.state(TEXT | parent_indent);
                self.colour(length, Style::Text);
                return;
            }
        }

        self.state(0);
        if text.starts_with(b"---") || text.starts_with(b"...") {
            self.state(DOCUMENT);
            self.colour(length, Style::Document);
            return;
        }
        match text[indent] {
            b'\t' => {
                self.colour(length, Style::Error);
                return;
            }
            b'#' => {
                self.state(COMMENT);
                self.colour(length, Style::Comment);
                return;
            }
            _ => {}
        }

        let mut quoted = false;
        for index in indent..length {
            match text[index] {
                b'\'' | b'"' => quoted = !quoted,
                b'#' if !quoted && ascii_space(text[index - 1]) => {
                    self.colour(index, Style::Default);
                    self.colour(length, Style::Comment);
                    return;
                }
                b':' if !quoted
                    && (matches!(text[index + 1], b' ' | b'\t' | b'\n' | b'\r')
                        || index + 1 == length) =>
                {
                    self.colour(index, Style::Identifier);
                    self.colour(index + 1, Style::Operator);
                    self.value(text, length, index + 1, indent as i32);
                    return;
                }
                _ => {}
            }
        }
        self.colour(length, Style::Default);
    }
}

unsafe fn notex_yaml_lex(
    styler: *mut c_void,
    keywords: *const c_void,
    start: usize,
    end: usize,
) {
    let document = Document(styler);
    let mut line = Line {
        document,
        keywords,
        number: document.line(start as isize),
        start,
    };
    let mut text = [0; CHUNK + 1];
    let mut bytes = Vec::new();
    let mut position = start;
    while position < end {
        let count = (end - position).min(CHUNK);
        unsafe { notex_yaml_read(styler, position, count, text.as_mut_ptr()) };
        for (offset, pair) in text[..=count].windows(2).enumerate() {
            bytes.push(pair[0]);
            if pair[0] == b'\n' || (pair[0] == b'\r' && pair[1] != b'\n') {
                line.style(&mut bytes);
                bytes.clear();
                line.start = position + offset + 1;
                line.number += 1;
            }
        }
        position += count;
    }
    if !bytes.is_empty() {
        line.style(&mut bytes);
    }
}

unsafe fn notex_yaml_fold(
    styler: *mut c_void,
    start: isize,
    end: isize,
    fold_comments: i32,
) {
    let document = Document(styler);
    let last_requested = document.line(end - 1);
    let last_document = document.line(unsafe { notex_yaml_length(styler) } - 1);
    let mut line = document.line(start);
    let mut indent = document.indent(line);
    // Revisit a preceding significant line because the edit may change its fold.
    while line > 0 {
        line -= 1;
        indent = document.indent(line);
        if indent & FOLD_WHITE == 0 && !document.is_comment(line) {
            break;
        }
    }
    let mut current_level = indent & FOLD_NUMBER;
    let mut previous_comment = line >= 1 && fold_comments != 0 && document.is_comment(line - 1);
    while line <= last_document && (line <= last_requested || previous_comment) {
        let mut level = indent;
        let mut next = line + 1;
        let mut next_indent = if next <= last_document {
            document.indent(next)
        } else {
            indent
        };
        let comment = fold_comments != 0 && document.is_comment(line);
        let comment_start = comment
            && !previous_comment
            && next <= last_document
            && document.is_comment(next)
            && level > FOLD_BASE;
        let comment_continue = comment && previous_comment;
        if !comment {
            current_level = indent & FOLD_NUMBER;
        }
        if next_indent & FOLD_WHITE != 0 {
            next_indent = FOLD_WHITE | current_level;
        }
        if comment_start {
            level |= FOLD_HEADER;
        } else if comment_continue {
            level += 1;
        }

        // Blank lines and column-zero comments inherit the surrounding folds.
        while next < last_document && (next_indent & FOLD_WHITE != 0 || document.is_comment(next)) {
            next += 1;
            next_indent = document.indent(next);
        }
        let after = next_indent & FOLD_NUMBER;
        let before = current_level.max(after);
        let mut skipped_level = after;
        for skipped in (line + 1..next).rev() {
            let skipped_indent = document.indent(skipped);
            if skipped_indent & FOLD_NUMBER > after {
                skipped_level = before;
            }
            document.set_level(skipped, skipped_level | (skipped_indent & FOLD_WHITE));
        }
        if !comment && indent & FOLD_WHITE == 0 && indent & FOLD_NUMBER < after {
            level |= FOLD_HEADER;
        }

        previous_comment = comment_start || comment_continue;
        document.set_level(line, level);
        indent = next_indent;
        line = next;
    }
}
