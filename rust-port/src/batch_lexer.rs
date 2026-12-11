// Port of the Batch lexer from Lexilla (LexBatch.cxx).
// Copyright 1998-2001 by Neil Hodgson. See ../../lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    document::IDocument,
    lexer::{Lexer as LexerTrait, LexicalClass, into_raw},
    module::{Create, LexerModule},
    word_list::WordList,
};
use std::ffi::{c_char, c_int, c_uint, c_void};

const DEFAULT: c_int = 0;
const COMMENT: c_int = 1;
const WORD: c_int = 2;
const LABEL: c_int = 3;
const HIDE: c_int = 4;
const COMMAND: c_int = 5;
const IDENTIFIER: c_int = 6;
const OPERATOR: c_int = 7;
const AFTER_LABEL: c_int = 8;
const READ_SIZE: usize = 4096;

// The native adapter's callbacks over the Rust lexer runtime; `styler` is an
// `Accessor` used as a `LexAccessor` and `words` the lexer's two word lists.
#[inline]
unsafe fn accessor<'a>(styler: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *styler.cast::<Accessor>() }
}

unsafe fn notex_batch_read(styler: *mut c_void, start: usize, count: usize, text: *mut u8) {
    let styler = unsafe { accessor(styler) };
    let has_next = start.wrapping_add(count) < styler.length() as usize;
    unsafe {
        styler.multi_byte_access().get_char_range(
            text,
            start as isize,
            count.wrapping_add(usize::from(has_next)) as isize,
        )
    };
    if !has_next {
        unsafe { *text.add(count) = 0 };
    }
}

unsafe fn notex_batch_byte(styler: *mut c_void, position: usize) -> u8 {
    unsafe { accessor(styler) }.safe_get_char_at(position as isize, b' ')
}

unsafe fn notex_batch_line(styler: *mut c_void, position: usize) -> isize {
    unsafe { accessor(styler) }.get_line(position as isize)
}

unsafe fn notex_batch_line_start(styler: *mut c_void, line: isize) -> usize {
    unsafe { accessor(styler) }.line_start(line) as usize
}

unsafe fn notex_batch_start(styler: *mut c_void, position: usize) {
    let styler = unsafe { accessor(styler) };
    styler.start_at(position);
    styler.start_segment(position);
}

unsafe fn notex_batch_colour_to(styler: *mut c_void, end: usize, style: c_int) {
    let styler = unsafe { accessor(styler) };
    if end > styler.get_start_segment() {
        styler.colour_to(end - 1, style);
    }
}

unsafe fn notex_batch_in_words(words: *const c_void, slot: c_uint, word: *const u8, length: usize) -> bool {
    let word = unsafe { std::slice::from_raw_parts(word, length) };
    unsafe { &*words.cast::<WordList>().add(slot as usize) }.in_list(word)
}

unsafe fn notex_batch_has_external(words: *const c_void) -> bool {
    !unsafe { &*words.cast::<WordList>().add(1) }.is_empty()
}

const LEXICAL_CLASSES: &[LexicalClass] = &[
    LexicalClass { value: 0, name: c"SCE_BAT_DEFAULT", tags: c"default", description: c"White space" },
    LexicalClass { value: 1, name: c"SCE_BAT_COMMENT", tags: c"comment", description: c"Line comment" },
    LexicalClass { value: 2, name: c"SCE_BAT_WORD", tags: c"keyword", description: c"Keyword" },
    LexicalClass { value: 3, name: c"SCE_BAT_LABEL", tags: c"label", description: c"Label" },
    LexicalClass { value: 4, name: c"SCE_BAT_HIDE", tags: c"preprocessor", description: c"Hide line @" },
    LexicalClass { value: 5, name: c"SCE_BAT_COMMAND", tags: c"identifier", description: c"Command" },
    LexicalClass { value: 6, name: c"SCE_BAT_IDENTIFIER", tags: c"identifier", description: c"Identifier" },
    LexicalClass { value: 7, name: c"SCE_BAT_OPERATOR", tags: c"operator", description: c"Operator" },
    LexicalClass { value: 8, name: c"SCE_BAT_AFTER_LABEL", tags: c"comment", description: c"After label" },
];

/// The native `BatchLexer`: a `DefaultLexer` with two word lists.
#[derive(Default)]
struct BatchLexer {
    words: [WordList; 2],
}

impl LexerTrait for BatchLexer {
    fn describe_word_list_sets(&mut self) -> *const c_char {
        c"Internal Commands\nExternal Commands".as_ptr()
    }
    fn word_list_set(&mut self, slot: i32, value: &[u8]) -> isize {
        let changed = usize::try_from(slot)
            .ok()
            .and_then(|slot| self.words.get_mut(slot))
            .is_some_and(|words| words.set(value, false));
        if changed { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: isize, _: i32, document: *mut IDocument) {
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let size = styler.length() as usize;
        if start <= size && length >= 0 && length as usize <= size - start {
            let words: *const WordList = self.words.as_ptr();
            unsafe { notex_batch_lex((&raw mut styler).cast(), words.cast(), start, start + length as usize) };
            styler.flush();
        }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"batch".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        12 // SCLEX_BATCH
    }
}

unsafe extern "C" fn create_batch_lexer() -> *mut c_void {
    into_raw(Box::new(BatchLexer::default()))
}

pub static MODULE: LexerModule = LexerModule {
    language: 12, // SCLEX_BATCH
    name: c"batch",
    create: Create::Factory(create_batch_lexer),
    word_list_descriptions: Some(&[c"Internal Commands", c"External Commands"]),
};

struct Lexer {
    styler: *mut c_void,
    words: *const c_void,
    has_external: bool,
    process_commands: bool,
    assignment_pending: bool,
}

impl Lexer {
    fn colour(&self, end: usize, style: c_int) {
        unsafe { notex_batch_colour_to(self.styler, end, style) }
    }

    fn contains(&self, slot: c_uint, word: &[u8]) -> bool {
        unsafe { notex_batch_in_words(self.words, slot, word.as_ptr(), word.len()) }
    }

    fn external_style(&self, word: &[u8]) -> c_int {
        if !self.has_external || self.contains(1, word) {
            COMMAND
        } else {
            DEFAULT
        }
    }

    fn backtrack(&self, mut start: usize) -> usize {
        if start == 0 {
            return 0;
        }
        let mut line = unsafe { notex_batch_line(self.styler, start) };
        let before = |position: usize, distance: usize| {
            position
                .checked_sub(distance)
                .map_or(b' ', |pos| unsafe { notex_batch_byte(self.styler, pos) })
        };
        while start > 0 {
            let second = before(start, 2);
            if second != b'^'
                && !(second == b'\r' && before(start, 3) == b'^' && before(start, 1) == b'\n')
            {
                break;
            }
            line -= 1;
            let previous = unsafe { notex_batch_line_start(self.styler, line) };
            if previous >= start {
                break;
            }
            start = previous;
        }
        start
    }

    fn lex_line(&mut self, start: usize, line: &[u8]) {
        let mut offset = skip(line, 0, space);
        let mut command = offset;
        self.colour(start + offset, DEFAULT);

        match byte(line, offset) {
            b':' => {
                if byte(line, offset + 1) == b':' {
                    self.colour(start + line.len(), COMMENT);
                } else {
                    let label = skip(line, offset + 1, |ch| matches!(ch, b' ' | b'\t'));
                    let label = if label == line.len() { 0 } else { label };
                    let end = skip(line, label, |ch| !b"\t &+:<>|".contains(&ch));
                    self.colour(start + end, LABEL);
                    self.colour(start + line.len(), AFTER_LABEL);
                }
                return;
            }
            ch if ch.is_ascii_alphabetic()
                && byte(line, offset + 1) == b':'
                && (space(byte(line, offset + 2))
                    || byte(line, offset + 2) == b'\\' && space(byte(line, offset + 3))) =>
            {
                self.colour(start + line.len(), WORD);
                return;
            }
            b'@' => {
                offset += 1;
                self.colour(start + offset, HIDE);
            }
            _ => {}
        }

        offset = skip(line, offset, space);
        while offset < line.len() {
            let first = line[offset];
            let word_start = offset;
            let absolute = start + word_start;
            // Lexilla's whitespace test compares the line-relative offset to the document position.
            if offset > start {
                self.colour(absolute, DEFAULT);
            }
            offset = skip(line, offset, |ch| !space(ch));
            let word = &line[word_start..offset];
            let prefix = &line[..word_start];
            if self.process_commands
                && (word == b"rem" || word.starts_with(b"::"))
                && !quoted(prefix)
            {
                self.colour(absolute, DEFAULT);
                self.colour(start + line.len(), COMMENT);
                return;
            }

            if separator(first) {
                offset = word_start + 1;
                let style = if command == word_start && matches!(first, b':' | b'\\' | b'.') {
                    command = offset;
                    self.external_style(word)
                } else {
                    DEFAULT
                };
                self.colour(start + offset, style);
            } else if self.process_commands && self.contains(0, word) {
                match word {
                    b"echo" | b"goto" | b"prompt" => self.process_commands = false,
                    b"set" => {
                        self.process_commands = false;
                        self.assignment_pending = true;
                    }
                    b"errorlevel" | b"exist" => {
                        command = skip(line, offset, space);
                        command = skip(line, command, |ch| !space(ch));
                        command = skip(line, command, space);
                    }
                    b"call" | b"do" | b"loadhigh" | b"lh" => {
                        command = skip(line, offset, space);
                        if byte(line, command) == b':' && word == b"call" {
                            self.process_commands = false;
                        }
                    }
                    _ => {}
                }
                self.colour(start + offset, WORD);
            } else if !end_word(first) && self.process_commands {
                let special = (2..word.len().min(7)).find(|&width| {
                    let keyword = &word[..width];
                    self.contains(0, keyword)
                        && (punctuation(word[width])
                            || word[width] == b':'
                                && matches!(keyword, b"call" | b"echo" | b"goto"))
                });
                if let Some(width) = special {
                    offset = word_start + width;
                    if &word[..width] == b"echo" {
                        self.process_commands = false;
                    }
                    self.colour(start + offset, WORD);
                } else {
                    offset = word_start + word_length(word);
                    let style = if command == word_start {
                        command = offset;
                        if word == b"choice" {
                            self.process_commands = false;
                        } else if word == b"start" {
                            command = skip(line, command, space);
                            if byte(line, command) == b'/' {
                                command = skip(line, command, |ch| !space(ch));
                                command = skip(line, command, space);
                            }
                        }
                        self.external_style(word)
                    } else {
                        DEFAULT
                    };
                    self.colour(start + offset, style);
                }
            } else if first == b'%' {
                self.colour(absolute, DEFAULT);
                if let Some(variable) = percent_variable(word) {
                    if command == word_start {
                        command += variable.command_width;
                    }
                    offset = word_start + variable.width;
                    self.colour(start + offset, variable.style);
                }
            } else if first == b'!' {
                self.colour(absolute, DEFAULT);
                let end = skip(word, 1, |ch| ch != b'!');
                if end < word.len() {
                    offset = word_start + end + 1;
                    if command == word_start {
                        command = offset;
                    }
                    self.colour(start + offset, IDENTIFIER);
                }
            } else if operator(first) {
                self.colour(absolute, DEFAULT);
                let style = if word.starts_with(b"==") {
                    command = skip(line, offset, space);
                    offset = word_start + 2;
                    if self.process_commands {
                        OPERATOR
                    } else {
                        DEFAULT
                    }
                } else {
                    let literal = escaped(prefix) || quoted(prefix);
                    offset = word_start + 1;
                    if first == b'|' && !literal {
                        command = skip(line, offset, space);
                        self.process_commands = true;
                        OPERATOR
                    } else {
                        if matches!(first, b'>' | b')' | b'(' | b'&')
                            && (self.process_commands || !literal)
                        {
                            self.process_commands = true;
                            self.assignment_pending = false;
                        }
                        let active = !matches!(first, b')' | b'(')
                            && !literal
                            && (first != b'=' || self.assignment_pending);
                        if first == b'=' {
                            self.assignment_pending = false;
                        }
                        if active { OPERATOR } else { DEFAULT }
                    }
                };
                self.colour(start + offset, style);
            } else {
                offset = word_start + word_length(word);
                self.colour(start + offset, DEFAULT);
            }
            offset = skip(line, offset, space);
        }
        self.colour(start + line.len(), DEFAULT);
    }
}

struct Variable {
    width: usize,
    command_width: usize,
    style: c_int,
}

impl Variable {
    fn identifier(width: usize) -> Self {
        Self {
            width,
            command_width: width,
            style: IDENTIFIER,
        }
    }
}

fn percent_variable(word: &[u8]) -> Option<Variable> {
    let closing = skip(word, 1, |ch| ch != b'%');
    let second = byte(word, 1);
    let third = byte(word, 2);
    if (second.is_ascii_digit() || second == b'*') && closing == word.len() {
        Some(Variable::identifier(2))
    } else if second == b'~' {
        let digit = skip(word, 2, |ch| !ch.is_ascii_digit());
        let (width, style) = if digit < word.len() {
            (digit + 1, IDENTIFIER)
        } else {
            (closing, DEFAULT)
        };
        Some(Variable {
            width,
            command_width: closing,
            style,
        })
    } else if second == b'%' && third == b'~' {
        let width = skip(word, 3, |ch| !(punctuation(ch) || ch == b'%'));
        let style = if width > 3 { IDENTIFIER } else { DEFAULT };
        Some(Variable {
            width,
            command_width: closing,
            style,
        })
    } else if second != b'%' && closing < word.len() {
        Some(Variable::identifier(closing + 1))
    } else if word.len() > 2 && second == b'%' && third != b'%' && !punctuation(third) {
        Some(Variable::identifier(3))
    } else if second == b'%' {
        Some(Variable {
            width: 2,
            command_width: 0,
            style: DEFAULT,
        })
    } else {
        None
    }
}

fn byte(bytes: &[u8], index: usize) -> u8 {
    bytes.get(index).copied().unwrap_or(0)
}

fn skip(bytes: &[u8], start: usize, predicate: impl Fn(u8) -> bool) -> usize {
    start
        + bytes[start..]
            .iter()
            .take_while(|&&ch| predicate(ch))
            .count()
}

fn space(ch: u8) -> bool {
    matches!(ch, b' ' | b'\t'..=b'\r')
}

fn operator(ch: u8) -> bool {
    b"=+><|?*&()".contains(&ch)
}

fn separator(ch: u8) -> bool {
    b"\\.;\"'/".contains(&ch)
}

fn punctuation(ch: u8) -> bool {
    operator(ch) || separator(ch)
}

fn end_word(ch: u8) -> bool {
    punctuation(ch) || matches!(ch, b'%' | b'!')
}

fn word_length(word: &[u8]) -> usize {
    skip(word, 0, |ch| !end_word(ch))
}

fn escaped(prefix: &[u8]) -> bool {
    !prefix
        .iter()
        .rev()
        .take_while(|&&ch| ch == b'^')
        .count()
        .is_multiple_of(2)
}

fn quoted(prefix: &[u8]) -> bool {
    let mut single = false;
    let mut double = false;
    for (index, &ch) in prefix.iter().enumerate() {
        match ch {
            b'\'' if !escaped(&prefix[..index]) => single = !single,
            b'"' if !escaped(&prefix[..index]) => double = !double,
            _ => {}
        }
    }
    single || double
}

fn continuation(line: &[u8]) -> bool {
    if line.len() <= 1 || line == b"\r\n" {
        return false;
    }
    let crlf = line[line.len() - 2] == b'\r';
    let caret = line.len() - if crlf { 3 } else { 2 };
    line[caret] == b'^' && !escaped(&line[..caret]) && !quoted(&line[..caret])
}

/// # Safety
/// The pointers must address the live Lexilla accessor and its two word lists.
/// The range must be within that accessor's document.
unsafe fn notex_batch_lex(
    styler: *mut c_void,
    words: *const c_void,
    start: usize,
    end: usize,
) {
    let mut lexer = Lexer {
        styler,
        words,
        has_external: unsafe { notex_batch_has_external(words) },
        process_commands: true,
        assignment_pending: false,
    };
    let start = lexer.backtrack(start);
    unsafe { notex_batch_start(styler, start) }

    let mut start_line = start;
    let mut line = Vec::new();
    let mut buffer = [0; READ_SIZE + 1];
    let mut position = start;
    while position < end {
        let count = (end - position).min(READ_SIZE);
        unsafe { notex_batch_read(styler, position, count, buffer.as_mut_ptr()) }
        for pair in buffer[..=count].windows(2) {
            let ch = pair[0];
            line.push(ch.to_ascii_lowercase());
            position += 1;
            if ch == b'\n' || ch == b'\r' && pair[1] != b'\n' || position == end {
                lexer.lex_line(start_line, &line);
                if position < end && !lexer.process_commands {
                    lexer.process_commands = !continuation(&line);
                }
                line.clear();
                start_line = position;
            }
        }
    }
}
