//! Styling and folding for Lexilla's CMake lexer.
//! Based on lexilla/lexers/LexCmake.cxx, Copyright 2007 by Cristian Adam.
//! See lexilla/License.txt for license terms.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range},
    word_list::WordList,
};
use std::ffi::{CStr, c_char, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const STRING_DOUBLE: i32 = 2;
const STRING_BACKTICK: i32 = 3;
const STRING_SINGLE: i32 = 4;
const COMMAND: i32 = 5;
const PARAMETER: i32 = 6;
const VARIABLE: i32 = 7;
const USER_DEFINED: i32 = 8;
const WHILE: i32 = 9;
const FOREACH: i32 = 10;
const IF: i32 = 11;
const MACRO: i32 = 12;
const STRING_VARIABLE: i32 = 13;
const NUMBER: i32 = 14;

const FOLD_BASE: i32 = 0x400;
const FOLD_HEADER: i32 = 0x2000;
const CACHE_SIZE: usize = 4096;

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are an `Accessor` and a `WordList`.
unsafe fn accessor_of<'a>(styler: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *styler.cast::<Accessor>() }
}

unsafe fn notex_cmake_read(styler: *mut c_void, start: usize, count: usize, text: *mut u8) {
    unsafe {
        accessor_of(styler)
            .multi_byte_access()
            .get_char_range(text, start as isize, count as isize)
    };
}

unsafe fn notex_cmake_word(words: *const c_void, word: *const c_char) -> i32 {
    let word = unsafe { CStr::from_ptr(word) }.to_bytes();
    i32::from(unsafe { &*words.cast::<WordList>() }.in_list_cstr(word))
}

unsafe fn notex_cmake_colour_to(styler: *mut c_void, end: usize, style: i32) {
    unsafe { accessor_of(styler) }.colour_to(end.wrapping_sub(1), style);
}

unsafe fn notex_cmake_line(styler: *mut c_void, position: usize) -> isize {
    unsafe { accessor_of(styler) }.get_line(position as isize)
}

unsafe fn notex_cmake_line_start(styler: *mut c_void, line: isize) -> usize {
    unsafe { accessor_of(styler) }.line_start(line) as usize
}

unsafe fn notex_cmake_level(styler: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(styler) }.level_at(line)
}

unsafe fn notex_cmake_set_level(styler: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(styler) }.set_level(line, level);
}

struct Document {
    styler: *mut c_void,
    length: usize,
    first: usize,
    count: usize,
    bytes: [u8; CACHE_SIZE],
}

impl Document {
    fn new(styler: *mut c_void, length: usize) -> Self {
        Self {
            styler,
            length,
            first: 0,
            count: 0,
            bytes: [0; CACHE_SIZE],
        }
    }

    fn byte(&mut self, position: usize) -> u8 {
        if position >= self.length {
            return b' ';
        }
        if position.wrapping_sub(self.first) >= self.count {
            // Keep some overlap for lookbehind and backward line scans.
            self.first = position.saturating_sub(128);
            self.count = (self.length - self.first).min(CACHE_SIZE);
            unsafe {
                notex_cmake_read(self.styler, self.first, self.count, self.bytes.as_mut_ptr())
            };
        }
        self.bytes[position - self.first]
    }

    fn line(&self, position: usize) -> isize {
        unsafe { notex_cmake_line(self.styler, position) }
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { notex_cmake_level(self.styler, line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        if level != self.level(line) {
            unsafe { notex_cmake_set_level(self.styler, line, level) };
        }
    }

    fn next_line_has_else(&mut self, start: usize, end: usize) -> bool {
        let Some(line_end) = (start..end).find(|&position| self.byte(position) == b'\n') else {
            return false;
        };
        let Some(first) =
            (line_end + 1..end).find(|&position| !matches!(self.byte(position), b' ' | b'\t'))
        else {
            return false;
        };
        let word = std::array::from_fn(|offset| self.byte(first + offset));
        matches!(&word, b"else" | b"ELSE")
    }
}

fn word_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_')
}

fn line_end(byte: u8) -> bool {
    matches!(byte, b'\n' | b'\r')
}

fn space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn quote(byte: u8) -> Option<i32> {
    match byte {
        b'"' => Some(STRING_DOUBLE),
        b'`' => Some(STRING_BACKTICK),
        b'\'' => Some(STRING_SINGLE),
        _ => None,
    }
}

fn is_string(style: i32) -> bool {
    matches!(style, STRING_DOUBLE | STRING_BACKTICK | STRING_SINGLE)
}

struct Lexer {
    document: Document,
    words: [*const c_void; 3],
    segment: usize,
    style: i32,
    variable_in_string: bool,
    classic_variable: bool,
}

impl Lexer {
    fn paint(&mut self, end: usize, style: i32) {
        if end > self.segment {
            unsafe { notex_cmake_colour_to(self.document.styler, end, style) };
            self.segment = end;
        }
    }

    fn classify(&mut self, end: usize) -> i32 {
        let length = end.saturating_sub(self.segment).min(99);
        let mut word = [0; 100];
        let mut lower = [0; 100];
        for index in 0..length {
            word[index] = self.document.byte(self.segment + index);
            lower[index] = word[index].to_ascii_lowercase();
        }
        let c_length = word.iter().position(|&byte| byte == 0).unwrap_or(length);
        match &lower[..c_length] {
            b"macro" | b"endmacro" => return MACRO,
            b"if" | b"endif" | b"elseif" | b"else" => return IF,
            b"while" | b"endwhile" => return WHILE,
            b"foreach" | b"endforeach" => return FOREACH,
            _ => {}
        }
        for (list, value, style) in [
            (self.words[0], &lower, COMMAND),
            (self.words[1], &word, PARAMETER),
            (self.words[2], &word, USER_DEFINED),
        ] {
            if unsafe { notex_cmake_word(list, value.as_ptr().cast()) } != 0 {
                return style;
            }
        }
        if c_length > 3 && word[1] == b'{' && word[c_length - 1] == b'}' {
            return VARIABLE;
        }
        if word[0].is_ascii_digit() && word[..length].iter().all(u8::is_ascii_digit) {
            return NUMBER;
        }
        DEFAULT
    }

    fn begin_string(&mut self, style: i32) {
        self.style = style;
        self.variable_in_string = false;
        self.classic_variable = false;
    }

    fn string(&mut self, position: usize, current: u8, next: u8) {
        if self.document.byte(position.wrapping_sub(1)) == b'\\'
            && self.document.byte(position.wrapping_sub(2)) == b'$'
        {
            return;
        }
        if quote(current) == Some(self.style) {
            self.paint(position + 1, self.style);
            self.style = DEFAULT;
        } else if line_end(next) {
            let line = self.document.line(position + 1);
            let mut continued = false;
            for back in (1..=position).rev() {
                if self.document.line(back) != line {
                    break;
                }
                let byte = self.document.byte(back);
                if byte == b'\\' {
                    continued = true;
                    break;
                }
                if !space(byte) {
                    break;
                }
            }
            if continued {
                self.paint(position + 2, self.style);
            } else {
                self.paint(position + 1, self.style);
                self.style = DEFAULT;
            }
        }
    }

    fn variable(&mut self, position: usize, current: u8, next: u8) {
        if current == b'$' || (current == b'\\' && matches!(next, b'n' | b'r' | b't')) {
            self.style = DEFAULT;
        } else if (word_character(current) && !word_character(next) && next != b'}')
            || current == b'}'
        {
            let style = self.classify(position + 1);
            self.paint(position + 1, style);
            self.style = DEFAULT;
        } else if !word_character(current) && current != b'{' {
            if self.classify(position) == NUMBER {
                self.paint(position, NUMBER);
            }
            self.style = DEFAULT;
            if let Some(style) = quote(current) {
                self.begin_string(style);
            } else if current == b'#' {
                self.style = COMMENT;
            }
        }
    }

    fn string_variables(&mut self, position: usize, current: u8, next: u8) {
        let mut ignore_dollar = false;
        if self.variable_in_string && current == b'$' {
            self.variable_in_string = false;
            ignore_dollar = true;
        } else if self.variable_in_string
            && current == b'\\'
            && matches!(next, b'n' | b'r' | b't' | b'"' | b'`' | b'\'')
        {
            self.paint(position + 2, STRING_VARIABLE);
            self.variable_in_string = false;
        } else if self.variable_in_string && !word_character(next) {
            if self.classify(position + 1) == VARIABLE {
                self.paint(position + 1, STRING_VARIABLE);
            }
            self.variable_in_string = false;
        } else if self.classic_variable && next == b'}' {
            self.paint(position + 2, STRING_VARIABLE);
            self.classic_variable = false;
        }

        if !ignore_dollar && current == b'$' {
            self.paint(position, self.style);
            self.classic_variable = next == b'{';
            self.variable_in_string = !self.classic_variable;
        }
    }

    fn advance(&mut self, position: usize) {
        let current = self.document.byte(position);
        let next = self.document.byte(position + 1);
        match self.style {
            DEFAULT => {
                if current == b'#' {
                    self.paint(position, DEFAULT);
                    self.style = COMMENT;
                } else if let Some(style) = quote(current) {
                    self.paint(position, DEFAULT);
                    self.begin_string(style);
                } else if current == b'$' || word_character(current) {
                    self.paint(position, DEFAULT);
                    self.style = VARIABLE;
                    if current.is_ascii_digit() && space(next) {
                        self.paint(position + 1, NUMBER);
                    }
                }
            }
            COMMENT if line_end(current) => {
                if self.document.byte(position.wrapping_sub(1)) == b'\\' {
                    self.paint(position.saturating_sub(1), COMMENT);
                    self.paint(position, DEFAULT);
                } else {
                    self.paint(position, COMMENT);
                    self.style = DEFAULT;
                }
            }
            STRING_DOUBLE | STRING_BACKTICK | STRING_SINGLE => self.string(position, current, next),
            VARIABLE => self.variable(position, current, next),
            _ => {}
        }
        if is_string(self.style) {
            self.string_variables(position, current, next);
        }
    }
}

#[allow(clippy::too_many_arguments)] // The former C ABI entry point keeps its parameter list.
unsafe fn notex_cmake_lex(
    styler: *mut c_void,
    start: usize,
    end: usize,
    document_end: usize,
    style: i32,
    commands: *const c_void,
    parameters: *const c_void,
    user: *const c_void,
) {
    let mut lexer = Lexer {
        document: Document::new(styler, document_end),
        words: [commands, parameters, user],
        segment: start,
        style,
        variable_in_string: false,
        classic_variable: false,
    };
    for position in start..end {
        lexer.advance(position);
    }
    lexer.paint(end, lexer.style);
}

fn fold_delta(document: &mut Document, start: usize, end: usize, fold_else: bool) -> i32 {
    let length = end - start;
    if length > 21 {
        return 0;
    }
    let mut word = [0; 19];
    let count = length.min(word.len());
    for (offset, byte) in word[..count].iter_mut().enumerate() {
        *byte = document.byte(start + offset).to_ascii_lowercase();
    }
    match &word[..count] {
        b"if" | b"while" | b"macro" | b"foreach" | b"function" => 1,
        b"endif" | b"endwhile" | b"endmacro" | b"endforeach" | b"endfunction" => -1,
        b"elseif" | b"else" if fold_else => 1,
        _ => 0,
    }
}

fn fold_level(current: i32, next: i32) -> i32 {
    current | next.wrapping_shl(16) | if current < next { FOLD_HEADER } else { 0 }
}

unsafe fn notex_cmake_fold(
    styler: *mut c_void,
    start: usize,
    end: usize,
    document_end: usize,
    fold_else: i32,
) {
    let mut document = Document::new(styler, document_end);
    let mut line = document.line(start);
    let safe_start = unsafe { notex_cmake_line_start(styler, line) };
    let mut current = if line > 0 {
        document.level(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut next = current;
    let mut first_word = true;
    let mut word_start = None;
    for position in safe_start..end {
        let byte = document.byte(position);
        if first_word {
            if byte.is_ascii_alphabetic() {
                word_start.get_or_insert(position);
            } else if let Some(word_start) = word_start {
                let delta = fold_delta(&mut document, word_start, position, fold_else != 0);
                if delta != 0 {
                    next = next.wrapping_add(delta);
                } else if fold_else != 0 && document.next_line_has_else(position, end) {
                    next = next.wrapping_sub(1);
                }
                first_word = false;
            }
        }
        if byte == b'\n' {
            if first_word && fold_else != 0 && document.next_line_has_else(position, end) {
                next = next.wrapping_sub(1);
            }
            document.set_level(line, fold_level(current, next));
            line += 1;
            current = next;
            first_word = true;
            word_start = None;
        }
    }
    document.set_level(line, fold_level(current, next));
}

fn lex_cmake(start: usize, length: isize, _: i32, keywords: Keywords, styler: &mut Accessor) {
    let size = styler.length() as usize;
    if valid_range(start, length, styler.length()) {
        // `StyleAt` returns a `char`.
        let style = if start > 0 { i32::from(styler.style_at(start as isize - 1) as i8) } else { DEFAULT };
        styler.start_at(start);
        styler.get_line(start as isize);
        styler.start_segment(start);
        let lists: [*const WordList; 3] = [keywords[0], keywords[1], keywords[2]];
        let styler: *mut Accessor = styler;
        unsafe {
            notex_cmake_lex(
                styler.cast(),
                start,
                start.wrapping_add(length as usize),
                size,
                style,
                lists[0].cast(),
                lists[1].cast(),
                lists[2].cast(),
            )
        };
    }
}

fn fold_cmake(start: usize, length: isize, _: i32, _: Keywords, styler: &mut Accessor) {
    let size = styler.length() as usize;
    if valid_range(start, length, styler.length()) && styler.get_property_int(b"fold", 0) != 0 {
        let at_else = i32::from(styler.get_property_int(b"fold.at.else", 0) == 1);
        let styler: *mut Accessor = styler;
        unsafe { notex_cmake_fold(styler.cast(), start, start.wrapping_add(length as usize), size, at_else) };
    }
}

pub static MODULE: LexerModule = LexerModule {
    language: 80, // SCLEX_CMAKE
    name: c"cmake",
    create: Create::Functions {
        lexer: lex_cmake,
        folder: Some(fold_cmake),
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Commands", c"Parameters", c"UserDefined"]),
};
