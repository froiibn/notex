// Port of the Lexilla Inno Setup lexer by Friedrich Vedder and Michael Heath.
// See ../../lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    word_list::WordList,
};
use std::ffi::{c_int, c_uint, c_void};

const DEFAULT: c_int = 0;
const COMMENT: c_int = 1;
const KEYWORD: c_int = 2;
const PARAMETER: c_int = 3;
const SECTION: c_int = 4;
const PREPROCESSOR: c_int = 5;
const INLINE_EXPANSION: c_int = 6;
const PASCAL_COMMENT: c_int = 7;
const PASCAL_KEYWORD: c_int = 8;
const USER_KEYWORD: c_int = 9;
const DOUBLE_STRING: c_int = 10;
const SINGLE_STRING: c_int = 11;

const CODE: c_int = 1;
const MESSAGES: c_int = 2;
const CURLY_COMMENT: c_int = 4;
const ROUND_COMMENT: c_int = 8;
const FOLD_BASE: c_int = 0x400;
const FOLD_HEADER: c_int = 0x2000;
const FOLD_NUMBER_MASK: c_int = 0x0fff;
const READ_SIZE: usize = 4096;

// The native adapter's callbacks over the Rust lexer runtime; `styler` is an
// `Accessor` and `words` the keyword list array.
#[inline]
unsafe fn accessor<'a>(styler: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *styler.cast::<Accessor>() }
}

unsafe fn notex_inno_read(styler: *mut c_void, start: usize, count: usize, text: *mut u8) {
    unsafe {
        accessor(styler)
            .multi_byte_access()
            .get_char_range(text, start as isize, count as isize)
    };
}

unsafe fn notex_inno_lead(styler: *mut c_void, ch: u8) -> bool {
    unsafe { accessor(styler) }.is_lead_byte(ch)
}

unsafe fn notex_inno_colour(styler: *mut c_void, end: usize, style: c_int) {
    let styler = unsafe { accessor(styler) };
    if end > styler.get_start_segment() {
        styler.colour_to(end - 1, style);
    }
}

unsafe fn notex_inno_in_words(words: *const c_void, slot: c_uint, word: *const u8, length: usize) -> bool {
    let word = unsafe { std::slice::from_raw_parts(word, length) };
    unsafe { &**words.cast::<*const WordList>().add(slot as usize) }.in_list(word)
}

unsafe fn notex_inno_style_at(styler: *mut c_void, pos: usize) -> c_int {
    // `StyleAt` returns a char.
    c_int::from(unsafe { accessor(styler) }.style_at(pos as isize) as i8)
}

unsafe fn notex_inno_line(styler: *mut c_void, pos: usize) -> isize {
    unsafe { accessor(styler) }.get_line(pos as isize)
}

unsafe fn notex_inno_line_state(styler: *mut c_void, line: isize) -> c_int {
    unsafe { accessor(styler) }.get_line_state(line)
}

unsafe fn notex_inno_set_line_state(styler: *mut c_void, line: isize, state: c_int) {
    unsafe { accessor(styler) }.set_line_state(line, state);
}

unsafe fn notex_inno_level(styler: *mut c_void, line: isize) -> c_int {
    unsafe { accessor(styler) }.level_at(line)
}

unsafe fn notex_inno_set_level(styler: *mut c_void, line: isize, level: c_int) {
    unsafe { accessor(styler) }.set_level(line, level);
}

fn lex_inno(start: usize, length: isize, _: i32, words: Keywords, styler: &mut Accessor) {
    let size = styler.length() as usize;
    if valid_range(start, length, size as isize) {
        styler.start_at(start);
        styler.start_segment(start);
        let styler: *mut Accessor = styler;
        unsafe { notex_inno_lex(styler.cast(), words_pointer(words), start, start + length as usize, size) };
    }
}

fn fold_inno(start: usize, length: isize, _: i32, _: Keywords, styler: &mut Accessor) {
    let size = styler.length() as usize;
    if valid_range(start, length, size as isize) {
        let styler: *mut Accessor = styler;
        unsafe { notex_inno_fold(styler.cast(), start, start + length as usize, size) };
    }
}

pub static MODULE: LexerModule = LexerModule {
    language: 76, // SCLEX_INNOSETUP
    name: c"inno",
    create: Create::Functions { lexer: lex_inno, folder: Some(fold_inno), classes: &[] },
    word_list_descriptions: Some(&[
        c"Sections",
        c"Keywords",
        c"Parameters",
        c"Preprocessor directives",
        c"Pascal keywords",
        c"User defined keywords",
    ]),
};

struct Source {
    styler: *mut c_void,
    size: usize,
    block_start: usize,
    buffer: [u8; READ_SIZE],
}

impl Source {
    fn new(styler: *mut c_void, size: usize) -> Self {
        Self {
            styler,
            size,
            block_start: usize::MAX,
            buffer: [0; READ_SIZE],
        }
    }

    fn byte(&mut self, pos: usize) -> u8 {
        if pos >= self.size {
            return b' ';
        }
        if pos < self.block_start || pos - self.block_start >= READ_SIZE {
            self.block_start = pos / READ_SIZE * READ_SIZE;
            let count = (self.size - self.block_start).min(READ_SIZE);
            unsafe {
                notex_inno_read(
                    self.styler,
                    self.block_start,
                    count,
                    self.buffer.as_mut_ptr(),
                );
            }
        }
        self.buffer[pos - self.block_start]
    }

    fn next_not_blank_is(&mut self, mut pos: usize, needle: u8) -> bool {
        while pos < self.size {
            let ch = self.byte(pos);
            if !blank(ch) {
                return ch == needle;
            }
            pos += 1;
        }
        false
    }
}

#[derive(Clone, Copy)]
enum State {
    Default,
    Identifier,
    Section,
    Preprocessor,
    Expansion,
    String { quote: u8, style: c_int },
    LineComment(c_int),
    PascalComment,
}

struct Lexer {
    source: Source,
    words: *const c_void,
    token: Vec<u8>,
    line_state: c_int,
    state: State,
    line_prefix: bool,
}

impl Lexer {
    fn colour(&self, end: usize, style: c_int) {
        unsafe { notex_inno_colour(self.source.styler, end, style) };
    }

    fn contains(&self, slot: c_uint) -> bool {
        unsafe { notex_inno_in_words(self.words, slot, self.token.as_ptr(), self.token.len()) }
    }

    fn start_token(&mut self, state: State, first: Option<u8>) {
        self.state = state;
        self.token.clear();
        self.token.extend(first.map(|ch| ch.to_ascii_lowercase()));
    }

    fn code(&self) -> bool {
        self.line_state & CODE != 0
    }

    fn lex_default(&mut self, position: usize, prev: u8, ch: u8, next: u8) {
        let end = position + 1;
        match ch {
            b';' if !self.code() && self.line_prefix => {
                self.state = State::LineComment(COMMENT);
                self.colour(end, COMMENT);
            }
            b'[' if self.line_prefix => self.start_token(State::Section, None),
            b'#' if self.line_prefix => self.state = State::Preprocessor,
            b'{' if !self.code() && prev != b'{' && next != b'{' => {
                self.state = State::Expansion;
            }
            b'{' if self.code() => {
                self.state = State::PascalComment;
                self.line_state |= CURLY_COMMENT;
                self.colour(end, PASCAL_COMMENT);
            }
            b'(' if self.code() && next == b'*' => {
                self.state = State::PascalComment;
                self.line_state |= ROUND_COMMENT;
                self.colour(end + 1, PASCAL_COMMENT);
            }
            b'/' if self.code() && next == b'/' => {
                self.state = State::LineComment(PASCAL_COMMENT);
                self.colour(end + 1, PASCAL_COMMENT);
            }
            b'"' | b'\'' if self.line_state & MESSAGES == 0 => {
                let style = if ch == b'"' {
                    DOUBLE_STRING
                } else {
                    SINGLE_STRING
                };
                self.state = State::String { quote: ch, style };
                self.colour(end, style);
            }
            ch if self.line_state & MESSAGES == 0 && (ch.is_ascii_alphabetic() || ch == b'_') => {
                self.start_token(State::Identifier, Some(ch));
            }
            _ => self.colour(end, DEFAULT),
        }
    }

    fn identifier_style(&mut self, position: usize) -> c_int {
        if self.code() {
            return if self.contains(4) {
                PASCAL_KEYWORD
            } else {
                DEFAULT
            };
        }
        if self.contains(1) && self.source.next_not_blank_is(position, b'=') {
            KEYWORD
        } else if self.contains(2) && self.source.next_not_blank_is(position, b':') {
            PARAMETER
        } else if self.contains(5) {
            USER_KEYWORD
        } else {
            DEFAULT
        }
    }

    fn lex_byte(&mut self, position: usize, prev: u8, ch: u8, next: u8) -> bool {
        let end = position + 1;
        let eol = matches!(ch, b'\r' | b'\n');
        let bol = matches!(prev, 0 | b'\n') || prev == b'\r' && ch != b'\n';
        self.line_prefix = bol || self.line_prefix && blank(prev);
        if line_ends(ch, next) {
            unsafe {
                let line = notex_inno_line(self.source.styler, position);
                notex_inno_set_line_state(self.source.styler, line, self.line_state);
            }
        }

        match self.state {
            State::Default => self.lex_default(position, prev, ch, next),
            State::LineComment(style) => {
                if eol {
                    self.state = State::Default;
                    self.colour(position, style);
                    self.colour(end, DEFAULT);
                } else {
                    self.colour(end, style);
                }
            }
            State::Identifier => {
                if identifier(ch) {
                    self.token.push(ch.to_ascii_lowercase());
                } else {
                    self.state = State::Default;
                    let style = self.identifier_style(position);
                    self.colour(position, style);
                    return false;
                }
            }
            State::Section => {
                if ch == b']' {
                    self.state = State::Default;
                    if self.contains(0) {
                        self.colour(end, SECTION);
                        self.line_state &= !(CODE | MESSAGES);
                        self.line_state |= match self.token.as_slice() {
                            b"code" => CODE,
                            b"custommessages" | b"messages" => MESSAGES,
                            _ => 0,
                        };
                    } else {
                        self.colour(end, DEFAULT);
                    }
                } else if identifier(ch) {
                    self.token.push(ch.to_ascii_lowercase());
                } else {
                    self.state = State::Default;
                    self.colour(end, DEFAULT);
                }
            }
            State::Preprocessor => {
                if blank(ch) || eol {
                    if prev.is_ascii_alphabetic() {
                        self.state = State::Default;
                        self.colour(
                            position,
                            if self.contains(3) {
                                PREPROCESSOR
                            } else {
                                DEFAULT
                            },
                        );
                        return false;
                    }
                } else if ch.is_ascii_alphabetic() {
                    if prev == b'#' || blank(prev) {
                        self.token.clear();
                    }
                    self.token.push(ch.to_ascii_lowercase());
                }
            }
            State::String { quote, style } => {
                if eol {
                    self.state = State::Default;
                    self.colour(position, style);
                    self.colour(end, DEFAULT);
                } else {
                    if ch == quote {
                        self.state = State::Default;
                    }
                    self.colour(end, style);
                }
            }
            State::Expansion => {
                if ch == b'}' || eol {
                    self.state = State::Default;
                    self.colour(end, if eol { DEFAULT } else { INLINE_EXPANSION });
                }
            }
            State::PascalComment => {
                if self.line_state & CURLY_COMMENT != 0 {
                    if ch == b'}' {
                        self.state = State::Default;
                        self.line_state &= !CURLY_COMMENT;
                    }
                } else if ch == b')' && prev == b'*' {
                    self.state = State::Default;
                    self.line_state &= !ROUND_COMMENT;
                }
                self.colour(end, PASCAL_COMMENT);
            }
        }
        true
    }
}

fn blank(ch: u8) -> bool {
    matches!(ch, b' ' | b'\t')
}

fn identifier(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}

fn line_ends(ch: u8, next: u8) -> bool {
    ch == b'\n' || ch == b'\r' && next != b'\n'
}

/// # Safety
/// The pointers must address the live Lexilla accessor and its word lists.
/// The range must be within the accessor's document of length `size`.
unsafe fn notex_inno_lex(
    styler: *mut c_void,
    words: *const c_void,
    start: usize,
    end: usize,
    size: usize,
) {
    let line = unsafe { notex_inno_line(styler, start) };
    let line_state = if line > 0 {
        unsafe { notex_inno_line_state(styler, line - 1) }
    } else {
        0
    };
    let mut lexer = Lexer {
        source: Source::new(styler, size),
        words,
        token: Vec::new(),
        line_state: line_state & (CODE | MESSAGES | CURLY_COMMENT | ROUND_COMMENT),
        state: if line_state & (CURLY_COMMENT | ROUND_COMMENT) == 0 {
            State::Default
        } else {
            State::PascalComment
        },
        line_prefix: false,
    };
    let mut previous = 0;
    let mut pos = start;
    while pos < end {
        let ch = lexer.source.byte(pos);
        if ch >= 128 && unsafe { notex_inno_lead(styler, ch) } {
            pos += 2;
            previous = ch;
            continue;
        }
        let next = lexer.source.byte(pos + 1);
        if lexer.lex_byte(pos, previous, ch, next) {
            previous = ch;
            pos += 1;
        }
    }
}

/// # Safety
/// The pointer must address a live Lexilla accessor.
/// The range must be within the accessor's document of length `size`.
unsafe fn notex_inno_fold(
    styler: *mut c_void,
    start: usize,
    end: usize,
    size: usize,
) {
    let mut source = Source::new(styler, size);
    let mut line = unsafe { notex_inno_line(styler, start) };
    let mut previous = if line > 0 {
        unsafe { notex_inno_level(styler, line - 1) }
    } else {
        FOLD_BASE
    };
    let mut section = false;
    for pos in start..end {
        let ch = source.byte(pos);
        let next = source.byte(pos + 1);
        section |= unsafe { notex_inno_style_at(styler, pos) } == SECTION;
        if line_ends(ch, next) || pos + 1 == end {
            let level = if section {
                let level = FOLD_BASE | FOLD_HEADER;
                if level == previous {
                    unsafe { notex_inno_set_level(styler, line - 1, previous & !FOLD_HEADER) };
                }
                level
            } else {
                (previous & FOLD_NUMBER_MASK) + c_int::from(previous & FOLD_HEADER != 0)
            };
            unsafe { notex_inno_set_level(styler, line, level) };
            previous = level;
            line += 1;
            section = false;
        }
    }
}
