//! TAL and TACL styling based on the vendored Lexilla lexers by Laurent
//! le Tynevez, Simon Steele, Mathias Rauen, and Rod Falck.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor as Styler,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const COMMENT_DOC: i32 = 3;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const UUID: i32 = 8;
const PREPROCESSOR: i32 = 9;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const REGEX: i32 = 14;
const WORD2: i32 = 16;
const COMMENT_DOC_KEYWORD: i32 = 17;
const COMMENT_DOC_ERROR: i32 = 18;
const FOLD_BASE: i32 = 0x0400;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are an `Accessor` and the module's `WordList *` array.
unsafe fn accessor_of<'a>(accessor: *mut c_void) -> &'a mut Styler {
    unsafe { &mut *accessor.cast::<Styler>() }
}

unsafe fn notex_tal_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_tal_lead(accessor: *mut c_void, byte: u8) -> bool {
    unsafe { accessor_of(accessor) }.is_lead_byte(byte)
}

unsafe fn notex_tal_paint(accessor: *mut c_void, position: isize, style: i32) {
    unsafe { accessor_of(accessor) }.colour_to(position as usize, style);
}

unsafe fn notex_tal_word(words: *const c_void, index: i32, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &**words.cast::<*const WordList>().offset(index as isize) }.in_list_cstr(token)
}

unsafe fn notex_tal_style(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { accessor_of(accessor) }.style_at(position) as i8)
}

unsafe fn notex_tal_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_tal_line_state(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.get_line_state(line)
}

unsafe fn notex_tal_set_line_state(accessor: *mut c_void, line: isize, state: i32) {
    unsafe { accessor_of(accessor) }.set_line_state(line, state);
}

unsafe fn notex_tal_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_tal_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

#[derive(Clone, Copy)]
struct Dialect {
    tacl: bool,
}

impl Dialect {
    fn word_start(self, byte: u8) -> bool {
        byte.is_ascii_alphanumeric()
            || byte == b'_'
            || if self.tacl {
                matches!(byte, b'#' | b'|')
            } else {
                matches!(byte, b'$' | b'^')
            }
    }

    fn word_byte(self, byte: u8) -> bool {
        self.word_start(byte) || byte == b'.' || self.tacl && byte == b'^'
    }

    fn operator(self, byte: u8) -> bool {
        b"'%^&*()-+=|{}[]:;<>,/?!.~".contains(&byte) || !self.tacl && matches!(byte, b'@' | b'#')
    }

    fn comment(self, byte: u8, next: u8) -> Option<i32> {
        if self.tacl {
            match (byte, next) {
                (b'{', _) => Some(COMMENT),
                (b'=', b'=') => Some(COMMENT_LINE),
                _ => None,
            }
        } else {
            match (byte, next) {
                (b'!', b'*') => Some(COMMENT_DOC),
                (b'!', _) => Some(COMMENT),
                (b'-', b'-') => Some(COMMENT_LINE),
                _ => None,
            }
        }
    }
}

fn line_break(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}

fn line_end(byte: u8, next: u8) -> bool {
    byte == b'\n' || byte == b'\r' && next != b'\n'
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

fn stream_comment(style: i32) -> bool {
    matches!(
        style,
        COMMENT | COMMENT_DOC | COMMENT_DOC_KEYWORD | COMMENT_DOC_ERROR
    )
}

#[derive(Clone, Copy)]
struct Accessor(*mut c_void);

impl Accessor {
    fn byte(self, position: isize) -> u8 {
        unsafe { notex_tal_byte(self.0, position) }
    }

    fn line(self, position: isize) -> isize {
        unsafe { notex_tal_line(self.0, position) }
    }

    fn style(self, position: isize) -> i32 {
        unsafe { notex_tal_style(self.0, position) }
    }

    fn level(self, line: isize) -> i32 {
        unsafe { notex_tal_level(self.0, line) }
    }

    fn set_level(self, line: isize, level: i32) {
        unsafe { notex_tal_set_level(self.0, line, level) };
    }

    fn line_state(self, line: isize) -> i32 {
        unsafe { notex_tal_line_state(self.0, line) }
    }

    fn set_line_state(self, line: isize, state: i32) {
        unsafe { notex_tal_set_line_state(self.0, line, state) };
    }

    fn lower_word(self, start: isize, end: isize) -> [u8; 100] {
        let mut token = [0; 100];
        for (slot, position) in token[..99].iter_mut().zip(start..=end) {
            *slot = self.byte(position).to_ascii_lowercase();
        }
        token
    }

    fn matches(self, position: isize, token: &[u8]) -> bool {
        token
            .iter()
            .enumerate()
            .all(|(offset, byte)| self.byte(position + offset as isize) == *byte)
    }
}

struct Lexer {
    accessor: Accessor,
    words: *const c_void,
    dialect: Dialect,
    segment: isize,
    state: i32,
    in_asm: bool,
    in_class: bool,
}

impl Lexer {
    fn paint(&mut self, position: isize, style: i32, in_asm: bool) {
        let style = if in_asm && matches!(style, OPERATOR | NUMBER | DEFAULT | WORD | IDENTIFIER) {
            REGEX
        } else {
            style
        };
        unsafe { notex_tal_paint(self.accessor.0, position, style) };
        self.segment = position + 1;
    }

    fn classify(&mut self, position: isize) -> i32 {
        let token = self.accessor.lower_word(self.segment, position);
        let keyword = |slot| unsafe { notex_tal_word(self.words, slot, token.as_ptr()) };
        let word = token.split(|&byte| byte == 0).next().unwrap_or_default();
        let (style, change) = if token[0].is_ascii_digit() || token[0] == b'.' {
            (NUMBER, 0)
        } else if (self.dialect.tacl && token[0] == b'#') || keyword(0) {
            let change = match word {
                b"asm" => 2,
                b"end" => -1,
                _ => 0,
            };
            (WORD, change)
        } else if token[0] == if self.dialect.tacl { b'|' } else { b'$' } || keyword(1) {
            (WORD2, 0)
        } else if keyword(2) {
            (UUID, 0)
        } else if self.dialect.tacl && word == b"comment" {
            (COMMENT_LINE, 3)
        } else {
            (IDENTIFIER, 0)
        };
        self.paint(position, style, self.in_asm && change != -1);
        change
    }
}

unsafe fn notex_tal_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: isize,
    end: isize,
    length: isize,
    initial: i32,
    tacl: bool,
) {
    let accessor = Accessor(accessor);
    let dialect = Dialect { tacl };
    let mut line = accessor.line(start);
    let line_state = if line > 0 {
        accessor.line_state(line - 1)
    } else {
        0
    };
    accessor.set_line_state(line, line_state);
    let mut lexer = Lexer {
        accessor,
        words,
        dialect,
        segment: start,
        state: if matches!(initial, CHARACTER | REGEX) {
            DEFAULT
        } else {
            initial
        },
        in_asm: initial == REGEX,
        in_class: line_state == 1,
    };
    let mut position = start;
    let mut previous = b' ';
    let mut next = accessor.byte(start);
    let mut visible = false;
    while position < end {
        let byte = next;
        next = accessor.byte(position + 1);
        if line_end(byte, next) {
            if lexer.state == CHARACTER {
                lexer.paint(position, lexer.state, lexer.in_asm);
                lexer.state = DEFAULT;
            }
            visible = false;
            line += 1;
            accessor.set_line_state(line, i32::from(lexer.in_class));
        }
        if unsafe { notex_tal_lead(accessor.0, byte) } {
            next = accessor.byte(position + 2);
            previous = b' ';
            position += 2;
            continue;
        }
        match lexer.state {
            DEFAULT => {
                let state = if dialect.word_start(byte) {
                    Some(IDENTIFIER)
                } else if let Some(comment) = dialect.comment(byte, next) {
                    Some(comment)
                } else if byte == b'"' {
                    Some(STRING)
                } else if byte == b'?' && !visible {
                    Some(PREPROCESSOR)
                } else {
                    None
                };
                if let Some(state) = state {
                    lexer.paint(position - 1, DEFAULT, lexer.in_asm);
                    lexer.state = state;
                } else if dialect.operator(byte) {
                    lexer.paint(position - 1, DEFAULT, lexer.in_asm);
                    lexer.paint(position, OPERATOR, lexer.in_asm);
                }
            }
            IDENTIFIER if !dialect.word_byte(byte) => {
                let change = lexer.classify(position - 1);
                match change {
                    2 => lexer.in_asm = true,
                    -1 => {
                        accessor.set_line_state(line, 0);
                        lexer.in_class = false;
                        lexer.in_asm = false;
                    }
                    _ => {}
                }
                lexer.state = if change == 3 {
                    COMMENT_LINE
                } else if let Some(comment) = dialect.comment(byte, next) {
                    comment
                } else if byte == b'"' {
                    STRING
                } else {
                    if dialect.operator(byte) {
                        lexer.paint(position, OPERATOR, lexer.in_asm);
                    }
                    DEFAULT
                };
            }
            PREPROCESSOR if line_break(byte) && !matches!(previous, b'\\' | b'\r') => {
                lexer.paint(position - 1, PREPROCESSOR, lexer.in_asm);
                lexer.state = DEFAULT;
            }
            COMMENT | COMMENT_DOC if line_break(byte) || byte == if tacl { b'}' } else { b'!' } => {
                if lexer.state == COMMENT
                    || position - lexer.segment > 2
                    || initial == COMMENT_DOC && lexer.segment == start
                {
                    lexer.paint(position, lexer.state, lexer.in_asm);
                    lexer.state = DEFAULT;
                }
            }
            COMMENT_LINE if line_break(byte) => {
                lexer.paint(position - 1, COMMENT_LINE, lexer.in_asm);
                lexer.state = DEFAULT;
            }
            STRING if byte == b'"' || tacl && line_break(byte) => {
                lexer.paint(position, STRING, lexer.in_asm);
                lexer.state = DEFAULT;
            }
            _ => {}
        }
        visible |= !space(byte);
        previous = byte;
        position += 1;
    }
    if tacl && lexer.state == IDENTIFIER {
        lexer.classify(position.min(length) - 1);
    } else {
        lexer.paint(end - 1, lexer.state, lexer.in_asm);
    }
}

#[allow(clippy::too_many_arguments)] // The former C ABI entry point keeps its parameter list.
unsafe fn notex_tal_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    initial: i32,
    tacl: bool,
    comments: bool,
    preprocessor: bool,
    compact: bool,
) {
    let accessor = Accessor(accessor);
    let dialect = Dialect { tacl };
    let mut line = accessor.line(start);
    let mut previous_level = accessor.level(line) & FOLD_MASK;
    let mut level = previous_level;
    let mut visible = false;
    let mut section = false;
    let mut was_end = false;
    let mut word_start = 0;
    let mut previous_style = initial;
    let mut style = accessor.style(start);
    for position in start..end {
        let byte = accessor.byte(position);
        let next = accessor.byte(position + 1);
        let next_style = accessor.style(position + 1);
        let at_end = line_end(byte, next);
        let keyword = |style| matches!(style, WORD | PREPROCESSOR) || !tacl && style == UUID;
        if previous_style == DEFAULT && keyword(style) {
            word_start = position;
        }
        if keyword(previous_style) && dialect.word_byte(byte) && !dialect.word_byte(next) {
            let token = accessor.lower_word(word_start, position);
            let word = token.split(|&byte| byte == 0).next().unwrap_or_default();
            if previous_style == PREPROCESSOR {
                if word == b"?section" {
                    section = true;
                    level = 1;
                    previous_level = 0;
                }
            } else if tacl {
                level += match token[0] {
                    b'[' => 1,
                    b']' => -1,
                    _ => 0,
                };
            } else {
                level += match word {
                    b"begin" => 1,
                    b"block" if !was_end => 1,
                    b"end" => -1,
                    _ => 0,
                };
                was_end = word == b"end";
            }
        }
        if tacl && style == OPERATOR {
            level += match byte {
                b'[' => 1,
                b']' => -1,
                _ => 0,
            };
        }
        if comments && style == COMMENT_LINE && (byte, next) == (b'/', b'/') {
            level += match accessor.byte(position + 2) {
                b'{' => 1,
                b'}' => -1,
                _ => 0,
            };
        }
        if preprocessor && style == PREPROCESSOR && (byte, next) == (b'{', b'$') {
            let word = (position + 2..end)
                .find(|&offset| !matches!(accessor.byte(offset), b' ' | b'\t'))
                .unwrap_or(end);
            if accessor.matches(word, b"region") || accessor.matches(word, b"if") {
                level += 1;
            } else if accessor.matches(word, b"end") {
                level -= 1;
            }
        }
        if comments && stream_comment(style) {
            if !stream_comment(previous_style) {
                level += 1;
            } else if !stream_comment(next_style) && !at_end {
                level -= 1;
            }
        }
        if at_end {
            let mut fold = previous_level | FOLD_BASE;
            if !visible && compact {
                fold |= FOLD_WHITE;
            }
            if (level > previous_level || section) && visible {
                fold |= FOLD_HEADER;
            }
            if accessor.level(line) != fold {
                accessor.set_level(line, fold);
            }
            line += 1;
            previous_level = level;
            visible = false;
            section = false;
        }
        visible |= !space(byte);
        previous_style = style;
        style = next_style;
    }
    accessor.set_level(line, previous_level | (accessor.level(line) & !FOLD_MASK));
}

fn lex_tal_dialect(tacl: bool, start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    accessor.start_at(start);
    accessor.start_segment(start);
    let first = start as isize;
    let document_length = accessor.length();
    let accessor: *mut Styler = accessor;
    unsafe {
        notex_tal_lex(
            accessor.cast(),
            words_pointer(words),
            first,
            first + length,
            document_length,
            initial,
            tacl,
        )
    };
}

fn fold_tal_dialect(tacl: bool, start: usize, length: isize, initial: i32, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let comments = accessor.get_property_int(b"fold.comment", 0) != 0;
    let preprocessor = accessor.get_property_int(b"fold.preprocessor", 0) != 0;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Styler = accessor;
    unsafe {
        notex_tal_fold(accessor.cast(), first, first + length, initial, tacl, comments, preprocessor, compact)
    };
}

fn lex_tal(start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Styler) {
    lex_tal_dialect(false, start, length, initial, words, accessor);
}

fn fold_tal(start: usize, length: isize, initial: i32, _: Keywords, accessor: &mut Styler) {
    fold_tal_dialect(false, start, length, initial, accessor);
}

fn lex_tacl(start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Styler) {
    lex_tal_dialect(true, start, length, initial, words, accessor);
}

fn fold_tacl(start: usize, length: isize, initial: i32, _: Keywords, accessor: &mut Styler) {
    fold_tal_dialect(true, start, length, initial, accessor);
}

pub static MODULE_TAL: LexerModule = LexerModule {
    language: 91, // SCLEX_TAL
    name: c"TAL",
    create: Create::Functions {
        lexer: lex_tal,
        folder: Some(fold_tal),
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Keywords", c"Builtins"]),
};

pub static MODULE_TACL: LexerModule = LexerModule {
    language: 93, // SCLEX_TACL
    name: c"TACL",
    create: Create::Functions {
        lexer: lex_tacl,
        folder: Some(fold_tacl),
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Builtins", c"Labels", c"Commands"]),
};
