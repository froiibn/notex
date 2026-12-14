//! Byte styling and folding for the vendored R, S and S-Plus lexer.
//! Ported from LexR.cxx, Copyright 1998-2002 by Neil Hodgson.
//! See lexilla/License.txt for license terms.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const CHUNK: usize = 4096;

// SciLexer.h defines these ABI style numbers.
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const KEYWORD_STYLES: [i32; 3] = [2, 3, 4];
const NUMBER: i32 = 5;
const STRING: i32 = 6;
const SINGLE_STRING: i32 = 7;
const OPERATOR: i32 = 8;
const IDENTIFIER: i32 = 9;
const INFIX: i32 = 10;
const INFIX_EOL: i32 = 11;
const BACKTICKS: i32 = 12;
const RAW_STRING: i32 = 13;
const RAW_SINGLE_STRING: i32 = 14;
const ESCAPE: i32 = 15;

const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

const LINE_START: i32 = 1;
const LINE_END: i32 = 2;
const MORE: i32 = 4;
const MATCH_LINE_END: i32 = 8;

#[repr(C)]
struct Cursor {
    position: usize,
    line: isize,
    current: i32,
    next: i32,
    style: i32,
    flags: i32,
}

impl Cursor {
    fn bytes(&self) -> [u8; 2] {
        [self.current, self.next].map(|character| {
            if character >= 0x80 {
                0x80
            } else {
                character.max(0) as u8
            }
        })
    }
}

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext`, `styler` an `Accessor` and `words` the keyword list array.
fn cursor_of(context: &StyleContext) -> Cursor {
    Cursor {
        position: context.current_pos,
        line: context.current_line,
        current: context.ch,
        next: context.ch_next,
        style: context.state,
        flags: if context.at_line_start { LINE_START } else { 0 }
            | if context.at_line_end { LINE_END } else { 0 }
            | if context.more() { MORE } else { 0 }
            | if context.match_line_end() { MATCH_LINE_END } else { 0 },
    }
}

#[inline]
unsafe fn accessor<'a>(styler: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *styler.cast::<Accessor>() }
}

unsafe fn notex_r_forward(context: *mut c_void, cursor: *mut Cursor, count: i32, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    context.forward_by(count as isize);
    if style >= 0 {
        context.set_state(style);
    }
    unsafe { *cursor = cursor_of(context) };
}

unsafe fn notex_r_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_r_keyword(context: *mut c_void, words: *const *mut c_void) -> i32 {
    let mut token = [0u8; 100];
    unsafe { (*context.cast::<StyleContext>()).get_current_into(token.as_mut_ptr(), token.len()) };
    for slot in 0..3 {
        if unsafe { &*(*words.add(slot)).cast::<WordList>() }.in_list_cstr(&token) {
            return slot as i32;
        }
    }
    -1
}

unsafe fn notex_r_byte(styler: *mut c_void, position: usize) -> u8 {
    unsafe { accessor(styler) }.safe_get_char_at(position as isize, b' ')
}

unsafe fn notex_r_line_state(styler: *mut c_void, line: isize) -> i32 {
    unsafe { accessor(styler) }.get_line_state(line)
}

unsafe fn notex_r_set_line_state(styler: *mut c_void, line: isize, state: i32) {
    unsafe { accessor(styler) }.set_line_state(line, state);
}

unsafe fn notex_r_read(styler: *mut c_void, start: usize, count: usize, text: *mut u8, styles: *mut u8) {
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
    for index in 0..count {
        unsafe { *styles.add(index) = styler.style_index_at(start.wrapping_add(index) as isize) as u8 };
    }
}

unsafe fn notex_r_line(styler: *mut c_void, position: usize) -> isize {
    unsafe { accessor(styler) }.get_line(position as isize)
}

unsafe fn notex_r_level(styler: *mut c_void, line: isize) -> i32 {
    unsafe { accessor(styler) }.level_at(line)
}

unsafe fn notex_r_set_level(styler: *mut c_void, line: isize, level: i32) {
    unsafe { accessor(styler) }.set_level(line, level);
}

fn lex_r(start: usize, length: isize, style: i32, words: Keywords, styler: &mut Accessor) {
    if valid_range(start, length, styler.length()) {
        let raw: *mut Accessor = styler;
        let mut context = unsafe { StyleContext::new(start, length as usize, style, raw) };
        let mut cursor = cursor_of(&context);
        let escape = unsafe { &*raw }.get_property_int(b"lexer.r.escape.sequence", 0);
        unsafe {
            notex_r_lex((&raw mut context).cast(), raw.cast(), &mut cursor, words_pointer(words).cast(), escape)
        };
        context.complete();
    }
}

fn fold_r(start: usize, length: isize, _: i32, _: Keywords, styler: &mut Accessor) {
    if valid_range(start, length, styler.length()) {
        let compact = styler.get_property_int(b"fold.compact", 1);
        let at_else = styler.get_property_int(b"fold.at.else", 0);
        let styler: *mut Accessor = styler;
        unsafe { notex_r_fold(styler.cast(), start, start + length as usize, compact, at_else) };
    }
}

pub static MODULE: LexerModule = LexerModule {
    language: 86, // SCLEX_R
    name: c"r",
    create: Create::Functions { lexer: lex_r, folder: Some(fold_r), classes: &[] },
    word_list_descriptions: Some(&[
        c"Language Keywords",
        c"Base / Default package function",
        c"Other Package Functions",
        c"Unused",
        c"Unused",
    ]),
};

#[derive(Default)]
struct Escape {
    outer: i32,
    digits: i32,
    hex: bool,
    brace: bool,
}

impl Escape {
    fn start(outer: i32, next: u8) -> Self {
        let (digits, hex) = match next {
            b'x' => (3, true),
            b'u' => (5, true),
            b'U' => (9, true),
            b'0'..=b'7' => (3, false),
            _ => (1, true),
        };
        Self {
            outer,
            digits,
            hex,
            brace: false,
        }
    }

    fn ends(&mut self, byte: u8) -> bool {
        self.digits -= 1;
        self.digits <= 0 || !(matches!(byte, b'0'..=b'7') || (self.hex && byte.is_ascii_hexdigit()))
    }
}

struct Lexer<'a> {
    context: *mut c_void,
    styler: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const *mut c_void,
    escape: Escape,
    style_escapes: bool,
    raw_delimiter: u8,
    raw_dashes: i32,
}

impl Lexer<'_> {
    fn forward(&mut self, count: i32, style: Option<i32>) {
        unsafe { notex_r_forward(self.context, self.cursor, count, style.unwrap_or(-1)) };
    }

    fn state(&mut self, style: i32, paint: bool) {
        unsafe { notex_r_state(self.context, style, paint) };
        self.cursor.style = style;
    }

    fn current_token(&mut self) {
        let [current, next] = self.cursor.bytes();
        match self.cursor.style {
            OPERATOR => self.state(DEFAULT, true),
            NUMBER => {
                if matches!(current, b'e' | b'E' | b'p' | b'P')
                    && (next.is_ascii_digit() || matches!(next, b'+' | b'-'))
                {
                    self.forward(1, None);
                } else if !(current.is_ascii_hexdigit()
                    || (current == b'.' && next.is_ascii_digit()))
                {
                    if matches!(current, b'L' | b'i') {
                        self.forward(1, None);
                    }
                    self.state(DEFAULT, true);
                }
            }
            IDENTIFIER if !word_start(current) && current != b'.' => {
                let slot = unsafe { notex_r_keyword(self.context, self.words) };
                if let Some(&style) = KEYWORD_STYLES.get(slot as usize) {
                    self.state(style, false);
                }
                self.state(DEFAULT, true);
            }
            COMMENT if self.cursor.flags & MATCH_LINE_END != 0 => self.state(DEFAULT, true),
            STRING | SINGLE_STRING | BACKTICKS => self.string(current, next),
            RAW_STRING | RAW_SINGLE_STRING => self.raw_string(),
            INFIX if current == b'%' => self.forward(1, Some(DEFAULT)),
            INFIX if self.cursor.flags & LINE_END != 0 => self.state(INFIX_EOL, false),
            INFIX_EOL if self.cursor.flags & LINE_START != 0 => self.state(DEFAULT, true),
            _ => {}
        }
    }

    fn string(&mut self, current: u8, next: u8) {
        if current == b'\\' {
            if self.style_escapes {
                self.escape = Escape::start(self.cursor.style, next);
                self.state(ESCAPE, true);
                self.forward(1, None);
                let [current, next] = self.cursor.bytes();
                if next == b'{' && matches!(current, b'u' | b'U') {
                    self.escape.brace = true;
                    self.forward(1, None);
                } else if self.cursor.flags & MATCH_LINE_END != 0 {
                    // The temporary escape state is lost on the next line.
                    self.state(self.escape.outer, true);
                }
            } else {
                self.forward(1, None);
            }
        } else if current == quote(self.cursor.style) {
            self.forward(1, Some(DEFAULT));
        }
    }

    fn raw_string(&mut self) {
        while self.cursor.bytes()[0] == self.raw_delimiter {
            self.forward(1, None);
            let mut count = self.raw_dashes;
            while count != 0 && self.cursor.bytes()[0] == b'-' {
                count -= 1;
                self.forward(1, None);
            }
            if count == 0 && self.cursor.bytes()[0] == quote(self.cursor.style) {
                self.raw_delimiter = 0;
                self.raw_dashes = 0;
                self.forward(1, Some(DEFAULT));
                break;
            }
        }
    }

    fn start_token(&mut self) {
        let [current, next] = self.cursor.bytes();
        if current.is_ascii_digit() || (current == b'.' && next.is_ascii_digit()) {
            self.state(NUMBER, true);
            if current == b'0' && matches!(next, b'x' | b'X') {
                self.forward(1, None);
            }
        } else if matches!(current, b'r' | b'R') && matches!(next, b'"' | b'\'') {
            self.start_raw_string(next);
        } else {
            let style = match current {
                byte if word_start(byte) => IDENTIFIER,
                b'#' => COMMENT,
                b'"' => STRING,
                b'%' => INFIX,
                b'\'' => SINGLE_STRING,
                b'\x60' => BACKTICKS,
                byte if b"-+!~?:*/^<>=&|$(){}[]".contains(&byte) => OPERATOR,
                _ => return,
            };
            self.state(style, true);
        }
    }

    fn start_raw_string(&mut self, quote: u8) {
        let mut position = self.cursor.position + 2;
        let mut dashes = 0;
        let mut delimiter = unsafe { notex_r_byte(self.styler, position) };
        while delimiter == b'-' {
            dashes += 1;
            position += 1;
            delimiter = unsafe { notex_r_byte(self.styler, position) };
        }
        self.raw_delimiter = match delimiter {
            b'(' => b')',
            b'[' => b']',
            b'{' => b'}',
            _ => 0,
        };
        if self.raw_delimiter != 0 {
            self.raw_dashes = dashes;
            let style = if quote == b'"' {
                RAW_STRING
            } else {
                RAW_SINGLE_STRING
            };
            self.state(style, true);
            self.forward(dashes + 2, None);
        } else {
            self.raw_dashes = 0;
            self.state(IDENTIFIER, true);
            let style = if quote == b'"' { STRING } else { SINGLE_STRING };
            self.forward(1, Some(style));
        }
    }
}

fn quote(style: i32) -> u8 {
    match style {
        STRING | RAW_STRING => b'"',
        SINGLE_STRING | RAW_SINGLE_STRING => b'\'',
        _ => b'\x60',
    }
}

fn word_start(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

unsafe fn notex_r_lex(
    context: *mut c_void,
    styler: *mut c_void,
    cursor: &mut Cursor,
    words: *const *mut c_void,
    escape: i32,
) {
    let previous_line = if cursor.line > 0 {
        unsafe { notex_r_line_state(styler, cursor.line - 1) }
    } else {
        0
    };
    let mut lexer = Lexer {
        context,
        styler,
        cursor,
        words,
        escape: Escape::default(),
        style_escapes: escape != 0,
        raw_delimiter: previous_line as u8,
        raw_dashes: previous_line >> 8,
    };
    while lexer.cursor.flags & MORE != 0 {
        let [current, _] = lexer.cursor.bytes();
        if lexer.cursor.style == ESCAPE && lexer.escape.ends(current) {
            if lexer.escape.brace && current == b'}' {
                lexer.forward(1, None);
            }
            lexer.state(lexer.escape.outer, true);
            continue;
        }

        lexer.current_token();
        if lexer.cursor.style == DEFAULT {
            lexer.start_token();
        }
        if lexer.cursor.flags & LINE_END != 0 {
            let state = i32::from(lexer.raw_delimiter) | (lexer.raw_dashes << 8);
            unsafe { notex_r_set_line_state(styler, lexer.cursor.line, state) };
        }
        lexer.forward(1, None);
    }
}

unsafe fn notex_r_fold(
    styler: *mut c_void,
    start: usize,
    end: usize,
    compact: i32,
    at_else: i32,
) {
    let mut line = unsafe { notex_r_line(styler, start) };
    let mut current_level = if line > 0 {
        (unsafe { notex_r_level(styler, line - 1) }) >> 16
    } else {
        FOLD_BASE
    };
    let mut minimum = current_level;
    let mut next_level = current_level;
    let mut visible = false;
    let mut bytes = [0; CHUNK + 1];
    let mut styles = [0; CHUNK];
    let mut position = start;
    while position < end {
        let count = (end - position).min(CHUNK);
        unsafe {
            notex_r_read(
                styler,
                position,
                count,
                bytes.as_mut_ptr(),
                styles.as_mut_ptr(),
            )
        };
        for (index, &byte) in bytes[..count].iter().enumerate() {
            if i32::from(styles[index]) == OPERATOR {
                if byte == b'{' {
                    minimum = minimum.min(next_level);
                    next_level += 1;
                } else if byte == b'}' {
                    next_level -= 1;
                }
            }
            let line_end = byte == b'\n' || (byte == b'\r' && bytes[index + 1] != b'\n');
            if line_end {
                let level = if at_else != 0 { minimum } else { current_level };
                let mut packed = level | next_level << 16;
                if !visible && compact != 0 {
                    packed |= FOLD_WHITE;
                }
                if level < next_level {
                    packed |= FOLD_HEADER;
                }
                if packed != unsafe { notex_r_level(styler, line) } {
                    unsafe { notex_r_set_level(styler, line, packed) };
                }
                line += 1;
                current_level = next_level;
                minimum = next_level;
                visible = false;
            }
            visible |= !matches!(byte, b' ' | b'\t'..=b'\r');
        }
        position += count;
    }
}
