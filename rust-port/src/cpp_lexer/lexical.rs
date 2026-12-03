//! C-family style transitions derived from the Lexilla C++ lexer.
//! See lexilla/License.txt for the upstream licensing terms.

use std::ffi::c_void;

use super::state::{Conditional, Interpolation, RawLines, State, parse_macro};
use super::{
    BAD_DOC_KEYWORD, COMMENT, DOC_COMMENT, DOC_KEYWORD, DOC_LINE_COMMENT, Document, Evaluator,
    INACTIVE, LINE_COMMENT, OPERATOR, PREPROCESSOR, Symbols, primary_style,
};

const DEFAULT: i32 = 0;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const UUID: i32 = 8;
const IDENTIFIER: i32 = 11;
const STRING_EOL: i32 = 12;
const VERBATIM: i32 = 13;
const REGEX: i32 = 14;
const WORD2: i32 = 16;
const GLOBALCLASS: i32 = 19;
const STRING_RAW: i32 = 20;
const TRIPLE_VERBATIM: i32 = 21;
const HASH_QUOTED: i32 = 22;
const PREPROCESSOR_COMMENT: i32 = 23;
const PREPROCESSOR_DOC: i32 = 24;
const USER_LITERAL: i32 = 25;
const TASKMARKER: i32 = 26;
const ESCAPE: i32 = 27;

const CASE_SENSITIVE: u32 = 1;
pub(super) const WORD_DOLLAR: u32 = 2;
pub(super) const WORD_HASH: u32 = 4;
const PREPROCESSOR_STYLING: u32 = 8;
const ENABLE_PREPROCESSOR: u32 = 16;
const VERBATIM_ESCAPES: u32 = 32;
const TRIPLE_QUOTES: u32 = 64;
const HASH_QUOTES: u32 = 128;
const BACK_QUOTES: u32 = 256;
const TEMPLATE_LITERAL: u32 = 512;
const ESCAPE_SEQUENCE: u32 = 1024;
const CONTINUATION_ONLY_STRINGS: u32 = 2048;
pub(super) const DOLLAR_START: u32 = 4096;
pub(super) const HASH_START: u32 = 8192;
const TASK_MARKERS: u32 = 16384;
const TRACK_PREPROCESSOR: u32 = 32768;
const UPDATE_PREPROCESSOR: u32 = 65536;

#[repr(C)]
struct Cursor {
    position: isize,
    line: isize,
    line_end: isize,
    line_start_next: isize,
    width: isize,
    width_next: isize,
    state: i32,
    previous: i32,
    current: i32,
    next: i32,
    at_line_start: bool,
    at_line_end: bool,
    more: bool,
}

type WordLookup = unsafe extern "C-unwind" fn(*const c_void, i32, *const u8, usize) -> i32;

unsafe extern "C-unwind" {
    fn notex_cpp_read_bytes(accessor: *mut c_void, position: isize, length: isize, bytes: *mut u8);
    fn notex_cpp_character(accessor: *mut c_void, position: isize, width: *mut isize) -> i32;
    fn notex_cpp_colour_to(accessor: *mut c_void, position: isize, state: i32);
    fn notex_cpp_buffer_style(accessor: *mut c_void, position: isize) -> i32;
}

const INPUT_BLOCK: usize = 8192;

struct Input {
    bytes: [u8; INPUT_BLOCK],
    start: isize,
    end: isize,
    length: isize,
}

impl Input {
    fn character(&mut self, document: &Document, position: isize) -> (i32, isize) {
        // ASCII advances one byte in Scintilla's Unicode and legacy code pages.
        // Delegate other characters and the end-of-document sentinel to Scintilla.
        if (0..self.length).contains(&position) {
            if !(self.start..self.end).contains(&position) {
                self.start = position;
                self.end = self
                    .length
                    .min(position.saturating_add(INPUT_BLOCK as isize));
                unsafe {
                    notex_cpp_read_bytes(
                        document.0,
                        position,
                        self.end - position,
                        self.bytes.as_mut_ptr(),
                    );
                }
            }
            let byte = self.bytes[(position - self.start) as usize];
            if byte.is_ascii() {
                return (i32::from(byte), 1);
            }
        }
        let mut width = 1;
        let value = unsafe { notex_cpp_character(document.0, position, &mut width) };
        (value, width)
    }
}

struct Escape {
    outer: i32,
    digits: i32,
    octal: bool,
}

impl Escape {
    fn new(outer: i32, next: i32) -> Self {
        let octal = (i32::from(b'0')..=i32::from(b'7')).contains(&next);
        let digits = match byte(next) {
            b'U' => 9,
            b'u' | b'x' => 5,
            _ if octal => 3,
            _ => 0,
        };
        Self {
            outer,
            digits,
            octal,
        }
    }

    fn consume(&mut self, current: i32) -> bool {
        self.digits -= 1;
        self.digits <= 0
            || if self.octal {
                !matches!(byte(current), b'0'..=b'7')
            } else {
                !byte(current).is_ascii_hexdigit()
            }
    }
}

struct Lexer<'a> {
    document: Document,
    cursor: &'a mut Cursor,
    input: Input,
    end: isize,
    last_line: isize,
    segment: isize,
    persistent: &'a mut State,
    context: *const c_void,
    lookup: WordLookup,
    flags: u32,
    start_line: isize,
    line: isize,
    line_end: isize,
    activity: i32,
    conditional: Conditional,
    symbols: Symbols,
    definitions_changed: bool,
    raw_terminator: Vec<u8>,
    raw_lines: RawLines,
    previous_nonwhite: i32,
    visible: bool,
    last_word_uuid: bool,
    continuation: bool,
    include: bool,
    preprocessor_string: bool,
    regex_class: bool,
    doc_brace: bool,
    doc_state: i32,
    task_state: i32,
    interpolation: Vec<Interpolation>,
    escape: Escape,
}

impl Lexer<'_> {
    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    fn forward(&mut self, count: i32) {
        let cursor = &mut *self.cursor;
        for _ in 0..count {
            if !cursor.more {
                cursor.at_line_start = false;
                cursor.at_line_end = true;
                cursor.previous = i32::from(b' ');
                cursor.current = i32::from(b' ');
                cursor.next = i32::from(b' ');
                break;
            }
            cursor.at_line_start = cursor.at_line_end;
            if cursor.at_line_start {
                cursor.line += 1;
                cursor.line_end = self.document.line_end(cursor.line);
                cursor.line_start_next = self.document.line_start(cursor.line + 1);
            }
            cursor.position += cursor.width;
            cursor.previous = cursor.current;
            cursor.current = cursor.next;
            cursor.width = cursor.width_next;
            (cursor.next, cursor.width_next) = self
                .input
                .character(&self.document, cursor.position + cursor.width);
            cursor.at_line_end = cursor.position
                >= cursor.line_start_next - isize::from(cursor.line < self.last_line);
            cursor.more = cursor.position < self.end;
        }
    }

    fn state(&mut self, state: i32, paint: bool) {
        if paint {
            let end = self.cursor.position.min(self.input.length);
            if self.segment != end {
                unsafe {
                    notex_cpp_colour_to(self.document.0, self.cursor.position, self.cursor.state)
                };
                self.segment = end;
            }
        }
        self.cursor.state = state;
    }

    fn mode(&mut self, state: i32) {
        self.state(state | self.activity, true);
    }

    fn final_style(&mut self, state: i32) {
        self.state(state | self.activity, false);
    }

    fn forward_set(&mut self, state: i32) {
        self.forward(1);
        self.mode(state);
    }

    fn next_line(&mut self, update_raw: bool, update_interpolation: bool) {
        self.line += 1;
        self.line_end = self.document.line_end(self.line);
        self.persistent.set_conditional(self.line, self.conditional);
        if update_raw && !self.raw_terminator.is_empty() {
            self.raw_lines.set(self.line - 1, &self.raw_terminator);
        }
        if update_interpolation && !self.interpolation.is_empty() {
            self.persistent
                .interpolation
                .insert(self.cursor.line, self.interpolation.clone());
        }
    }

    fn matches(&self, text: &[u8]) -> bool {
        let [first, second @ ..] = text else {
            return false;
        };
        if self.cursor.current != i32::from(*first) {
            return false;
        }
        let [second, rest @ ..] = second else {
            return true;
        };
        self.cursor.next == i32::from(*second)
            && self.document.matches(self.cursor.position + 2, rest)
    }

    fn current_text(&self) -> Vec<u8> {
        let end = self.cursor.position.min(self.input.length);
        let mut text = vec![0; (end - self.segment).max(0) as usize];
        if !text.is_empty() {
            unsafe {
                notex_cpp_read_bytes(
                    self.document.0,
                    self.segment,
                    text.len() as isize,
                    text.as_mut_ptr(),
                )
            };
            if !self.has(CASE_SENSITIVE) {
                text.make_ascii_lowercase();
            }
        }
        if self.cursor.position > end {
            text.push(b' ');
        }
        text
    }

    fn cased(&self, byte: u8) -> u8 {
        if self.has(CASE_SENSITIVE) {
            byte
        } else {
            byte.to_ascii_lowercase()
        }
    }

    fn word(&self, list: i32, word: &[u8]) -> i32 {
        unsafe { (self.lookup)(self.context, list, word.as_ptr(), word.len()) }
    }

    fn word_character(&self, ch: i32) -> bool {
        let ascii = byte(ch);
        ch >= 0x80
            || ascii.is_ascii_alphanumeric()
            || matches!(ascii, b'.' | b'_')
            || ascii == b'$' && self.has(WORD_DOLLAR)
            || ascii == b'#' && self.has(WORD_HASH)
    }

    fn starts_word(&self, ch: i32) -> bool {
        let ascii = byte(ch);
        ch >= 0x80
            || ascii.is_ascii_alphabetic()
            || ascii == b'_'
            || ascii == b'$' && self.has(DOLLAR_START)
            || ascii == b'#' && self.has(HASH_START)
    }

    fn directive_text(&self, offset: isize, keep_spaces: bool) -> Vec<u8> {
        let mut text = Vec::new();
        let mut pos = self.cursor.position + offset;
        let mut line = self.document.line(pos);
        let mut end = self.document.line_end(line);
        while pos < end {
            let current = self.document.byte(pos);
            if current == b'\\' && pos + 1 == end {
                line += 1;
                pos = self.document.line_start(line);
                end = self.document.line_end(line);
            } else {
                if current == b'/' && matches!(self.document.byte(pos + 1), b'/' | b'*') {
                    break;
                }
                if keep_spaces || current != b' ' {
                    text.push(current);
                }
                pos += 1;
            }
        }
        text
    }

    fn evaluator(&self) -> Evaluator<'_> {
        Evaluator {
            flags: self.flags,
            symbols: &self.symbols,
        }
    }

    fn at_directive(&mut self) {
        if !self.has(TRACK_PREPROCESSOR) || !byte(self.cursor.current).is_ascii_alphanumeric() {
            return;
        }
        let is_ifdef = self.matches(b"ifdef");
        if is_ifdef || self.matches(b"ifndef") {
            let offset = if is_ifdef { 6 } else { 7 };
            let name = self.directive_text(offset, false);
            self.conditional
                .start(is_ifdef == self.symbols.contains_key(&name));
        } else if self.matches(b"if") {
            let active = self.evaluator().is_true(&self.directive_text(2, true));
            self.conditional.start(active);
        } else if self.matches(b"else") {
            self.other_branch(false);
        } else if self.matches(b"elif") {
            self.other_branch(true);
        } else if self.matches(b"endif") {
            self.conditional.end();
            self.activity = self.conditional.activity();
            self.final_style(PREPROCESSOR);
        } else if self.has(UPDATE_PREPROCESSOR) && self.conditional.activity() == 0 {
            if self.matches(b"define") {
                let text = self.directive_text(6, true);
                let (name, definition) = parse_macro(&text, b"( \t");
                self.persistent
                    .change_macro(self.line, name, Some(definition), &mut self.symbols);
                self.definitions_changed = true;
            } else if self.matches(b"undef") {
                let text = self.directive_text(5, false);
                if let Some(name) = self.evaluator().tokenize(&text).into_iter().next() {
                    self.persistent
                        .change_macro(self.line, name, None, &mut self.symbols);
                    self.definitions_changed = true;
                }
            }
        }
    }

    fn other_branch(&mut self, check_condition: bool) {
        if !self.conditional.valid() {
            return;
        }
        if self.conditional.taken() {
            if self.conditional.activity() == 0 {
                self.conditional.invert();
                self.activity = self.conditional.activity();
            }
        } else if !check_condition || self.evaluator().is_true(&self.directive_text(4, true)) {
            self.conditional.invert();
            self.activity = self.conditional.activity();
            if self.activity == 0 {
                self.final_style(PREPROCESSOR);
            }
        }
    }

    fn raw_terminator(&mut self, backquoted: bool) {
        self.raw_terminator.clear();
        if backquoted {
            self.raw_terminator.push(b'`');
        } else {
            self.raw_terminator.push(b')');
            self.raw_terminator.extend(
                (self.cursor.position + 1..self.document.length())
                    .map(|pos| self.document.byte(pos))
                    .take_while(|&b| b != b'('),
            );
            self.raw_terminator.push(b'"');
        }
    }

    fn task_marker(&mut self, original: i32) {
        self.task_state = original;
        if !self.has(TASK_MARKERS)
            || !operator_or_space(self.cursor.previous)
            || operator_or_space(self.cursor.current)
        {
            return;
        }
        let word: Vec<_> = (self.cursor.position..self.document.length())
            .map(|pos| self.document.byte(pos))
            .take_while(|&b| !operator_or_space(i32::from(b)))
            .map(|b| self.cased(b))
            .collect();
        if self.word(5, &word) != 0 {
            self.mode(TASKMARKER);
        }
    }

    fn document_keyword(&mut self, original: i32) {
        let ch = byte(self.cursor.current);
        let prev = byte(self.cursor.previous);
        let next = byte(self.cursor.next);
        let block = original == DOC_COMMENT;
        if block && ch == b'*' && next == b'/' {
            self.forward(1);
            self.forward_set(DEFAULT);
        } else if matches!(ch, b'@' | b'\\') {
            let delimiter = if block {
                prev == b'*'
            } else {
                matches!(prev, b'/' | b'!')
            };
            if (space(self.cursor.previous) || delimiter) && !space(self.cursor.next) {
                self.doc_state = original;
                self.mode(DOC_KEYWORD);
            }
        } else if ch == b'<' && next != b'/' && (!block || !space(self.cursor.next))
            || ch == b'/' && prev == b'<'
        {
            self.doc_state = original;
            self.forward_set(DOC_KEYWORD);
        }
    }

    fn finish_doc_keyword(&mut self) {
        let ch = byte(self.cursor.current);
        let next = byte(self.cursor.next);
        if self.doc_state == DOC_COMMENT && ch == b'*' && next == b'/' {
            self.state(BAD_DOC_KEYWORD, false);
            self.forward(1);
            self.forward_set(DEFAULT);
            self.doc_brace = false;
        } else if matches!(ch, b'[' | b'{') {
            self.doc_brace = true;
        } else {
            let name_character = ch.is_ascii_alphabetic()
                || b"$@\\&<>#{}[]".contains(&ch)
                || self.doc_brace && matches!(ch, b',' | b'.');
            if ch != b'>' && name_character {
                return;
            }
            if ch != b'>' && !(space(self.cursor.current) || self.cursor.current == 0) {
                self.final_style(BAD_DOC_KEYWORD);
            } else {
                let text = self.current_text();
                let suffix = text.get(1..).unwrap_or_default();
                if self.word(2, &text) == 0 && (ch == b'>' || self.word(2, suffix) == 0) {
                    let substyle = self.word(7, suffix);
                    self.final_style(if substyle >= 0 {
                        substyle
                    } else {
                        BAD_DOC_KEYWORD
                    });
                }
            }
            self.mode(self.doc_state);
            self.doc_brace = false;
        }
    }

    fn finish_identifier(&mut self) {
        let ch = byte(self.cursor.current);
        if !(self.cursor.at_line_start
            || self.cursor.at_line_end
            || !self.word_character(self.cursor.current)
            || ch == b'.')
        {
            return;
        }
        let token = self.current_text();
        if self.word(0, &token) != 0 {
            self.last_word_uuid = token == b"uuid";
            self.final_style(WORD);
        } else if self.word(1, &token) != 0 {
            self.final_style(WORD2);
        } else if self.word(3, &token) != 0 {
            self.final_style(GLOBALCLASS);
        } else {
            let substyle = self.word(6, &token);
            if substyle >= 0 {
                self.final_style(substyle);
            }
        }
        if !matches!(ch, b'"' | b'\'') {
            self.mode(DEFAULT);
            return;
        }
        let raw = ch == b'"'
            && self.cursor.previous == i32::from(b'R')
            && !b" )\\\t\x0b\x0c\n".contains(&byte(self.cursor.next));
        let prefix = if raw {
            token
                .get(..token.len().saturating_sub(1))
                .unwrap_or_default()
        } else {
            &token
        };
        if prefix.is_empty()
            || matches!(prefix, b"L" | b"u" | b"U")
            || ch == b'"' && prefix == b"u8"
        {
            if raw {
                self.final_style(STRING_RAW);
                self.mode(DEFAULT);
            } else {
                self.final_style(if ch == b'"' { STRING } else { CHARACTER });
            }
        } else {
            self.mode(DEFAULT);
        }
    }

    fn leave_state(&mut self) -> bool {
        let ch = byte(self.cursor.current);
        let next = byte(self.cursor.next);
        let old = primary_style(self.cursor.state);
        match old {
            OPERATOR => self.mode(DEFAULT),
            NUMBER => {
                if ch == b'_' {
                    self.final_style(USER_LITERAL);
                } else if !(self.word_character(self.cursor.current)
                    || ch == b'\''
                    || matches!(byte(self.cursor.previous), b'e' | b'E' | b'p' | b'P')
                        && matches!(ch, b'+' | b'-'))
                {
                    self.mode(DEFAULT);
                }
            }
            USER_LITERAL if !self.word_character(self.cursor.current) => self.mode(DEFAULT),
            IDENTIFIER => self.finish_identifier(),
            PREPROCESSOR => {
                if self.has(PREPROCESSOR_STYLING) {
                    if space(self.cursor.current) || ch == b'(' {
                        self.mode(DEFAULT);
                    }
                } else if self.preprocessor_string
                    && (matches!(ch, b'>' | b'"') || self.cursor.at_line_end)
                {
                    self.preprocessor_string = false;
                } else if !self.preprocessor_string {
                    if self.include && ch == b'<' || ch == b'"' {
                        self.preprocessor_string = true;
                    } else if ch == b'/' && next == b'*' {
                        self.mode(if self.matches(b"/**") || self.matches(b"/*!") {
                            PREPROCESSOR_DOC
                        } else {
                            PREPROCESSOR_COMMENT
                        });
                        self.forward(1);
                    } else if ch == b'/' && next == b'/' {
                        self.mode(DEFAULT);
                    }
                }
            }
            PREPROCESSOR_COMMENT | PREPROCESSOR_DOC if ch == b'*' && next == b'/' => {
                self.forward(1);
                self.forward_set(PREPROCESSOR);
                return true;
            }
            COMMENT => {
                if ch == b'*' && next == b'/' {
                    self.forward(1);
                    self.forward_set(DEFAULT);
                } else {
                    self.task_marker(COMMENT);
                }
            }
            DOC_COMMENT => self.document_keyword(DOC_COMMENT),
            LINE_COMMENT | DOC_LINE_COMMENT => {
                if self.cursor.at_line_start && !self.continuation {
                    self.mode(DEFAULT);
                } else if old == LINE_COMMENT {
                    self.task_marker(LINE_COMMENT);
                } else {
                    self.document_keyword(DOC_LINE_COMMENT);
                }
            }
            DOC_KEYWORD => self.finish_doc_keyword(),
            STRING => {
                if self.cursor.at_line_end {
                    self.final_style(STRING_EOL);
                } else if self.include {
                    if ch == b'>' {
                        self.forward_set(DEFAULT);
                        self.include = false;
                    }
                } else if ch == b'\\' {
                    self.string_escape();
                } else if ch == b'"' {
                    if next == b'_' {
                        self.final_style(USER_LITERAL);
                    } else {
                        self.forward_set(DEFAULT);
                    }
                }
            }
            ESCAPE => {
                if self.escape.consume(self.cursor.current) {
                    self.state(self.escape.outer, true);
                    return true;
                }
            }
            HASH_QUOTED => {
                if ch == b'\\' && matches!(next, b'"' | b'\'' | b'\\') {
                    self.forward(1);
                } else if ch == b'"' {
                    self.forward_set(DEFAULT);
                }
            }
            STRING_RAW => {
                let terminator = self
                    .raw_terminator
                    .split(|&b| b == 0)
                    .next()
                    .unwrap_or_default();
                if self.matches(terminator) {
                    self.forward(self.raw_terminator.len().min(i32::MAX as usize) as i32);
                    self.mode(DEFAULT);
                    if self.interpolation.is_empty() {
                        self.raw_terminator.clear();
                    }
                } else if self.has(TEMPLATE_LITERAL) {
                    if ch == b'\\' {
                        self.string_escape();
                    } else if ch == b'$' && next == b'{' {
                        self.interpolation.push(Interpolation {
                            state: self.cursor.state,
                            braces: 1,
                        });
                        self.mode(OPERATOR);
                        self.forward(1);
                    }
                }
            }
            CHARACTER => {
                if self.cursor.at_line_end {
                    self.final_style(STRING_EOL);
                } else if ch == b'\\' && matches!(next, b'"' | b'\'' | b'\\') {
                    self.forward(1);
                } else if ch == b'\'' {
                    if next == b'_' {
                        self.final_style(USER_LITERAL);
                    } else {
                        self.forward_set(DEFAULT);
                    }
                }
            }
            REGEX => {
                if self.cursor.at_line_start {
                    self.mode(DEFAULT);
                } else if ch == b'/' && !self.regex_class {
                    self.forward(1);
                    while byte(self.cursor.current).is_ascii_lowercase() {
                        self.forward(1);
                    }
                    self.mode(DEFAULT);
                } else if ch == b'\\' && self.cursor.position + 1 < self.line_end {
                    self.forward(1);
                } else if matches!(ch, b'[' | b']') {
                    self.regex_class = ch == b'[';
                }
            }
            STRING_EOL if self.cursor.at_line_start => self.mode(DEFAULT),
            VERBATIM => {
                if ch == b'\\' && self.has(VERBATIM_ESCAPES) {
                    self.forward(1);
                } else if ch == b'"' {
                    if next == b'"' {
                        self.forward(1);
                    } else {
                        self.forward_set(DEFAULT);
                    }
                }
            }
            TRIPLE_VERBATIM if self.matches(b"\"\"\"") => {
                while self.cursor.current == i32::from(b'"') {
                    self.forward(1);
                }
                self.mode(DEFAULT);
            }
            UUID if self.cursor.at_line_end || ch == b')' => self.mode(DEFAULT),
            TASKMARKER if operator_or_space(self.cursor.current) => {
                self.mode(self.task_state);
                self.task_state = DEFAULT;
            }
            _ => {}
        }
        false
    }

    fn string_escape(&mut self) {
        if self.has(ESCAPE_SEQUENCE) {
            self.escape = Escape::new(self.cursor.state, self.cursor.next);
            self.mode(ESCAPE);
        }
        self.forward(1);
    }

    fn regex_start(&self) -> bool {
        let previous = byte(self.previous_nonwhite);
        (b"([{=,:;!%^&*|?~+-> ".contains(&previous) || self.follows_return())
            && (!matches!(previous, b'+' | b'-') || !self.follows_postfix())
            && (self.cursor.position + 1..self.cursor.line_end)
                .any(|pos| self.document.byte(pos) == b'/')
    }

    fn follows_return(&self) -> bool {
        let start = self
            .document
            .line_start(self.document.line(self.cursor.position));
        let mut pos = self.cursor.position - 1;
        while pos > start && matches!(self.document.byte(pos), b' ' | b'\t') {
            pos -= 1;
        }
        b"nruter".iter().all(|&ch| {
            let matches = pos >= start && self.document.byte(pos) == ch;
            pos -= 1;
            matches
        })
    }

    fn follows_postfix(&self) -> bool {
        for pos in (1..self.cursor.position).rev() {
            let ch = self.document.byte(pos);
            if matches!(ch, b'+' | b'-') {
                return self.document.byte(pos - 1) == ch;
            }
        }
        false
    }

    fn enter_state(&mut self) -> bool {
        let ch = byte(self.cursor.current);
        let next = byte(self.cursor.next);
        if ch == b'@' && next == b'"' {
            self.mode(VERBATIM);
            self.forward(1);
        } else if self.has(TRIPLE_QUOTES) && self.matches(b"\"\"\"") {
            self.mode(TRIPLE_VERBATIM);
            self.forward(2);
        } else if self.has(HASH_QUOTES) && ch == b'#' && next == b'"' {
            self.mode(HASH_QUOTED);
            self.forward(1);
        } else if self.has(BACK_QUOTES) && ch == b'`' {
            self.mode(STRING_RAW);
            self.raw_terminator(true);
        } else if ch.is_ascii_digit() || ch == b'.' && next.is_ascii_digit() {
            self.mode(if self.last_word_uuid { UUID } else { NUMBER });
            self.last_word_uuid = false;
        } else if !self.cursor.at_line_end && (self.starts_word(self.cursor.current) || ch == b'@')
        {
            self.mode(if self.last_word_uuid {
                UUID
            } else {
                IDENTIFIER
            });
            self.last_word_uuid = false;
        } else if ch == b'/' && next == b'*' {
            self.mode(if self.matches(b"/**") || self.matches(b"/*!") {
                DOC_COMMENT
            } else {
                COMMENT
            });
            self.forward(1);
        } else if ch == b'/' && next == b'/' {
            self.mode(
                if self.matches(b"///") && !self.matches(b"////") || self.matches(b"//!") {
                    DOC_LINE_COMMENT
                } else {
                    LINE_COMMENT
                },
            );
        } else if ch == b'/' && self.regex_start() {
            self.mode(REGEX);
            self.regex_class = false;
        } else if ch == b'"' {
            if self.cursor.previous == i32::from(b'R')
                && primary_style(unsafe {
                    notex_cpp_buffer_style(self.document.0, self.cursor.position - 1)
                }) == STRING_RAW
            {
                self.mode(STRING_RAW);
                self.raw_terminator(false);
            } else {
                self.mode(STRING);
            }
            self.include = false;
        } else if self.include && ch == b'<' {
            self.mode(STRING);
        } else if ch == b'\'' {
            self.mode(CHARACTER);
        } else if ch == b'#' && !self.visible && self.has(ENABLE_PREPROCESSOR) {
            self.mode(PREPROCESSOR);
            self.forward(1);
            while matches!(byte(self.cursor.current), b' ' | b'\t') && self.cursor.more {
                self.forward(1);
            }
            if self.matches(b"include") {
                self.include = true;
            } else {
                self.at_directive();
            }
        } else if operator(self.cursor.current) {
            self.mode(OPERATOR);
            if let Some(interpolation) = self.interpolation.last_mut() {
                if ch == b'{' {
                    interpolation.braces += 1;
                } else if ch == b'}' {
                    interpolation.braces -= 1;
                    if interpolation.braces == 0 {
                        let interpolation = self.interpolation.pop().expect("active interpolation");
                        self.forward(1);
                        self.state(interpolation.state, true);
                        return true;
                    }
                }
            }
        }
        false
    }

    fn lex(mut self) -> bool {
        if self.cursor.position == 0 && self.matches(b"#!") {
            self.state(LINE_COMMENT, true);
            self.forward(1);
        }
        while self.cursor.more {
            if self.cursor.at_line_start {
                if matches!(self.cursor.state, STRING | CHARACTER) {
                    self.state(self.cursor.state, true);
                }
                if primary_style(self.cursor.state) == PREPROCESSOR && !self.continuation {
                    self.mode(DEFAULT);
                }
                self.visible = false;
                self.last_word_uuid = false;
                self.include = false;
                self.regex_class = false;
                if self.conditional.activity() != 0 {
                    self.activity = INACTIVE;
                    self.state(self.cursor.state | INACTIVE, true);
                }
            }
            if self.cursor.at_line_end {
                self.next_line(true, true);
            }
            if self.cursor.current == i32::from(b'\\')
                && self.cursor.position + 1 >= self.line_end
                && (!self.has(CONTINUATION_ONLY_STRINGS)
                    || matches!(self.cursor.state, STRING | CHARACTER | STRING_RAW))
            {
                self.next_line(true, false);
                self.forward(1);
                if self.cursor.current == i32::from(b'\r') && self.cursor.next == i32::from(b'\n') {
                    self.forward(1);
                }
                self.continuation = true;
                self.forward(1);
                continue;
            }
            let was_eol = self.cursor.at_line_end;
            if self.leave_state() {
                continue;
            }
            if self.cursor.at_line_end && !was_eol {
                self.next_line(false, false);
            }
            let was_eol = self.cursor.at_line_end;
            if primary_style(self.cursor.state) == DEFAULT && self.enter_state() {
                continue;
            }
            if self.cursor.at_line_end && !was_eol {
                self.next_line(false, false);
            }
            let mode = primary_style(self.cursor.state);
            if !space(self.cursor.current) && !space_equivalent(mode) {
                self.previous_nonwhite = self.cursor.current;
                self.visible = true;
            }
            self.continuation = false;
            self.forward(1);
        }
        let raw_changed = self
            .persistent
            .raw
            .merge(self.start_line, self.line, self.raw_lines);
        self.definitions_changed || raw_changed
    }
}

fn byte(ch: i32) -> u8 {
    u8::try_from(ch).unwrap_or(0)
}
fn space(ch: i32) -> bool {
    matches!(byte(ch), b' ' | b'\t'..=b'\r')
}
fn operator(ch: i32) -> bool {
    b"%^&*()-+=|{}[]:;<>,/?! .~".contains(&byte(ch)) && ch != 32
}
fn operator_or_space(ch: i32) -> bool {
    operator(ch) || space(ch)
}
fn space_equivalent(style: i32) -> bool {
    style <= DOC_COMMENT || matches!(style, DOC_LINE_COMMENT | DOC_KEYWORD | BAD_DOC_KEYWORD)
}

fn previous_nonwhite(document: &Document, start: isize) -> i32 {
    for pos in (1..start).rev() {
        let style = document.style(pos);
        if !space_equivalent(style) {
            if matches!(style, OPERATOR | NUMBER | IDENTIFIER | WORD | WORD2) {
                return i32::from(document.byte(pos));
            }
            break;
        }
    }
    i32::from(b' ')
}

fn continues_line(document: &Document, cursor: &Cursor, flags: u32) -> bool {
    if cursor.line == 0
        || !matches!(
            primary_style(cursor.state),
            PREPROCESSOR | LINE_COMMENT | DOC_LINE_COMMENT
        )
    {
        return false;
    }
    let previous_end = document.line_end(cursor.line - 1) - 1;
    previous_end >= 0
        && document.byte(previous_end) == b'\\'
        && (flags & CONTINUATION_ONLY_STRINGS == 0
            || matches!(
                document.raw_style(previous_end),
                STRING | CHARACTER | STRING_RAW
            ))
}

// The adapter owns the cursor and document and borrows the Rust lexer state.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_cpp_lex(
    persistent: *mut State,
    document: *mut c_void,
    cursor: *mut Cursor,
    end: isize,
    flags: u32,
    context: *const c_void,
    lookup: WordLookup,
) -> bool {
    let persistent = unsafe { &mut *persistent };
    let cursor = unsafe { &mut *cursor };
    let line = cursor.line;
    let line_end = cursor.line_end;
    let interpolation = if flags & TEMPLATE_LITERAL != 0 {
        let previous = persistent
            .interpolation
            .get(&(line - 1))
            .cloned()
            .unwrap_or_default();
        persistent.interpolation.split_off(&line);
        previous
    } else {
        Vec::new()
    };
    let (symbols, definitions_changed) =
        persistent.begin_macros(line, flags & UPDATE_PREPROCESSOR != 0);
    let raw_terminator = persistent.raw.at(line - 1);
    let conditional = persistent.conditional(line);
    let document = Document(document);
    let length = document.length();
    let last_line = document.line(length);
    let segment = cursor.position;
    let previous_nonwhite = previous_nonwhite(&document, cursor.position);
    let continuation = continues_line(&document, cursor, flags);
    Lexer {
        document,
        cursor,
        input: Input {
            bytes: [0; INPUT_BLOCK],
            start: 0,
            end: 0,
            length,
        },
        end: end + isize::from(end == length),
        last_line,
        segment,
        persistent,
        context,
        lookup,
        flags,
        start_line: line,
        line,
        line_end,
        activity: conditional.activity(),
        conditional,
        symbols,
        definitions_changed,
        raw_terminator,
        raw_lines: RawLines::default(),
        previous_nonwhite,
        visible: false,
        last_word_uuid: false,
        continuation,
        include: false,
        preprocessor_string: false,
        regex_class: false,
        doc_brace: false,
        doc_state: DEFAULT,
        task_state: DEFAULT,
        interpolation,
        escape: Escape::new(DEFAULT, 0),
    }
    .lex()
}
