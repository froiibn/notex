//! MSSQL styling based on Filip Yaghob's vendored Lexilla lexer.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor as Styler,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const NUMBER: i32 = 3;
const STRING: i32 = 4;
const OPERATOR: i32 = 5;
const IDENTIFIER: i32 = 6;
const VARIABLE: i32 = 7;
const COLUMN_NAME: i32 = 8;
const STATEMENT: i32 = 9;
const DATATYPE: i32 = 10;
const SYSTEM_TABLE: i32 = 11;
const GLOBAL: i32 = 12;
const FUNCTION: i32 = 13;
const PROCEDURE: i32 = 14;
const PREFER_DATATYPE: i32 = 15;
const BRACKET_COLUMN: i32 = 16;
const WORD_STYLES: [i32; 7] = [
    STATEMENT,
    DATATYPE,
    SYSTEM_TABLE,
    GLOBAL,
    FUNCTION,
    PROCEDURE,
    OPERATOR,
];
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

// The native adapter's callbacks over the Rust lexer runtime; `accessor` is a
// runtime `Accessor` (`Styler` here) and `words` the keyword list array.
#[inline]
unsafe fn styler<'a>(accessor: *mut c_void) -> &'a mut Styler {
    unsafe { &mut *accessor.cast::<Styler>() }
}

unsafe fn notex_mssql_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_mssql_lead(accessor: *mut c_void, byte: u8) -> bool {
    unsafe { styler(accessor) }.is_lead_byte(byte)
}

unsafe fn notex_mssql_paint(accessor: *mut c_void, position: isize, style: i32) {
    unsafe { styler(accessor) }.colour_to(position as usize, style);
}

unsafe fn notex_mssql_word(words: *const c_void, index: usize, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &**words.cast::<*const WordList>().add(index) }.in_list_cstr(token)
}

unsafe fn notex_mssql_style(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a char.
    i32::from(unsafe { styler(accessor) }.style_at(position) as i8)
}

unsafe fn notex_mssql_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_mssql_line_start(accessor: *mut c_void, line: isize) -> isize {
    unsafe { styler(accessor) }.line_start(line)
}

unsafe fn notex_mssql_line_state(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.get_line_state(line)
}

unsafe fn notex_mssql_set_line_state(accessor: *mut c_void, line: isize, state: i32) {
    unsafe { styler(accessor) }.set_line_state(line, state);
}

unsafe fn notex_mssql_indent(accessor: *mut c_void, line: isize) -> i32 {
    let mut flags = 0;
    unsafe { styler(accessor) }.indent_amount(line, Some(&mut flags), None)
}

unsafe fn notex_mssql_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_mssql_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

fn lex_mssql(start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    accessor.start_at(start);
    accessor.start_segment(start);
    let first = start as isize;
    let fold = accessor.get_property_int(b"fold", 0) != 0;
    let accessor: *mut Styler = accessor;
    unsafe { notex_mssql_lex(accessor.cast(), words_pointer(words), first, first + length, initial, fold) };
}

fn fold_mssql(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let comment = accessor.get_property_int(b"fold.comment", 0) != 0;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Styler = accessor;
    unsafe { notex_mssql_fold(accessor.cast(), first, first + length, comment, compact) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 55, // SCLEX_MSSQL
    name: c"mssql",
    create: Create::Functions { lexer: lex_mssql, folder: Some(fold_mssql), classes: &[] },
    word_list_descriptions: Some(&[
        c"Statements",
        c"Data Types",
        c"System tables",
        c"Global variables",
        c"Functions",
        c"System Stored Procedures",
        c"Operators",
    ]),
};

fn word_start(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn word_byte(byte: u8) -> bool {
    word_start(byte) || byte == b'.'
}

fn line_end(byte: u8, next: u8) -> bool {
    byte == b'\n' || byte == b'\r' && next != b'\n'
}

#[derive(Clone, Copy)]
struct Accessor(*mut c_void);

impl Accessor {
    fn byte(self, position: isize) -> u8 {
        unsafe { notex_mssql_byte(self.0, position) }
    }

    fn line(self, position: isize) -> isize {
        unsafe { notex_mssql_line(self.0, position) }
    }

    fn style(self, position: isize) -> i32 {
        unsafe { notex_mssql_style(self.0, position) }
    }

    fn set_level(self, line: isize, level: i32) {
        unsafe { notex_mssql_set_level(self.0, line, level) };
    }

    fn level(self, line: isize) -> i32 {
        unsafe { notex_mssql_level(self.0, line) }
    }

    fn indent(self, line: isize) -> i32 {
        unsafe { notex_mssql_indent(self.0, line) }
    }
}

struct Lexer {
    accessor: Accessor,
    words: *const c_void,
    segment: isize,
    state: i32,
    previous_state: i32,
    nesting: i32,
}

impl Lexer {
    fn paint(&mut self, end: isize, style: i32) {
        unsafe { notex_mssql_paint(self.accessor.0, end, style) };
        self.segment = end + 1;
    }

    fn change(&mut self, state: i32) {
        self.previous_state = self.state;
        self.state = state;
    }

    fn classify(&mut self, end: isize) -> i32 {
        let mut token = [0; 129];
        for (slot, position) in token[..128].iter_mut().zip(self.segment..=end) {
            *slot = self.accessor.byte(position).to_ascii_lowercase();
        }
        let keyword =
            |index, token: &[u8]| unsafe { notex_mssql_word(self.words, index, token.as_ptr()) };
        let style = if self.state == GLOBAL {
            if keyword(3, &token[2..]) {
                GLOBAL
            } else {
                IDENTIFIER
            }
        } else if token[0].is_ascii_digit() || token[0] == b'.' {
            NUMBER
        } else {
            let precedence = if self.previous_state == PREFER_DATATYPE {
                [1, 6, 0, 2, 4, 5]
            } else {
                [6, 0, 2, 4, 5, 1]
            };
            precedence
                .into_iter()
                .find(|&index| keyword(index, &token))
                .map_or(IDENTIFIER, |index| WORD_STYLES[index])
        };
        self.paint(end, style);
        style
    }
}

unsafe fn notex_mssql_lex(
    handle: *mut c_void,
    words: *const c_void,
    start: isize,
    end: isize,
    initial: i32,
    fold: bool,
) {
    let accessor = Accessor(handle);
    let mut line = accessor.line(start);
    let nesting = if line > 0 {
        unsafe { notex_mssql_line_state(handle, line - 1) }
    } else {
        0
    };
    let mut lexer = Lexer {
        accessor,
        words,
        segment: start,
        state: initial,
        previous_state: initial,
        nesting,
    };
    let mut position = start;
    let mut previous = b' ';
    let mut next = accessor.byte(start);
    while position < end {
        let line_start_next = unsafe { notex_mssql_line_start(handle, line + 1) };
        let last_in_line = position == line_start_next - 1;
        let mut byte = next;
        next = accessor.byte(position + 1);
        if fold && line_end(byte, next) {
            let mut indent = accessor.indent(line);
            if indent & FOLD_WHITE == 0 && indent < accessor.indent(line + 1) & !FOLD_WHITE {
                indent |= FOLD_HEADER;
            }
            accessor.set_level(line, indent);
        }
        if unsafe { notex_mssql_lead(handle, byte) } {
            next = accessor.byte(position + 2);
            previous = b' ';
            position += 2;
            continue;
        }
        match lexer.state {
            IDENTIFIER | PROCEDURE | DATATYPE | FUNCTION | VARIABLE if !word_byte(byte) => {
                let style = if lexer.state == VARIABLE {
                    lexer.paint(position - 1, VARIABLE);
                    VARIABLE
                } else {
                    lexer.classify(position - 1)
                };
                lexer.change(if matches!(style, IDENTIFIER | VARIABLE) {
                    PREFER_DATATYPE
                } else {
                    DEFAULT
                });
            }
            LINE_COMMENT if matches!(byte, b'\r' | b'\n') => {
                lexer.paint(position - 1, LINE_COMMENT);
                lexer.change(DEFAULT);
            }
            GLOBAL if byte != b'@' && !word_byte(byte) => {
                lexer.classify(position - 1);
                lexer.change(DEFAULT);
            }
            _ => {}
        }
        match lexer.state {
            DEFAULT | PREFER_DATATYPE => {
                let old_style = lexer.state;
                let transition = if word_start(byte) {
                    Some((old_style, IDENTIFIER))
                } else {
                    match (byte, next) {
                        (b'/', b'*') => Some((DEFAULT, COMMENT)),
                        (b'-', b'-') => Some((old_style, LINE_COMMENT)),
                        (b'\'', _) => Some((DEFAULT, STRING)),
                        (b'"', _) => Some((DEFAULT, COLUMN_NAME)),
                        (b'[', _) => Some((DEFAULT, BRACKET_COLUMN)),
                        (b'@', b'@') => Some((DEFAULT, GLOBAL)),
                        (b'@', _) => Some((DEFAULT, VARIABLE)),
                        (byte, _) if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&byte) => {
                            lexer.paint(position - 1, old_style);
                            lexer.paint(position, OPERATOR);
                            lexer.change(DEFAULT);
                            None
                        }
                        _ => None,
                    }
                };
                if let Some((paint, state)) = transition {
                    lexer.paint(position - 1, paint);
                    lexer.change(state);
                }
            }
            COMMENT if (byte, next) == (b'/', b'*') => {
                lexer.nesting = lexer.nesting.saturating_add(1);
            }
            COMMENT if byte == b'/' && previous == b'*' => {
                if lexer.nesting > 0 {
                    lexer.nesting -= 1;
                } else if position - lexer.segment > 2
                    || initial == COMMENT && lexer.segment == start
                {
                    lexer.paint(position, COMMENT);
                    lexer.change(DEFAULT);
                }
            }
            STRING | COLUMN_NAME => {
                let quote = if lexer.state == STRING { b'\'' } else { b'"' };
                if byte == quote {
                    if next == quote {
                        position += 1;
                        byte = next;
                        next = accessor.byte(position + 1);
                    } else {
                        let style = lexer.state;
                        lexer.paint(position, style);
                        lexer.change(if style == STRING {
                            DEFAULT
                        } else {
                            PREFER_DATATYPE
                        });
                    }
                }
            }
            BRACKET_COLUMN if byte == b']' => {
                lexer.paint(position, BRACKET_COLUMN);
                lexer.change(PREFER_DATATYPE);
            }
            _ => {}
        }
        if last_in_line {
            let state = if lexer.state == COMMENT {
                lexer.nesting
            } else {
                0
            };
            unsafe { notex_mssql_set_line_state(handle, line, state) };
            line += 1;
        }
        previous = byte;
        position += 1;
    }
    lexer.paint(end - 1, lexer.state);
}

unsafe fn notex_mssql_fold(
    handle: *mut c_void,
    start: isize,
    end: isize,
    comments: bool,
    compact: bool,
) {
    let accessor = Accessor(handle);
    let mut line = accessor.line(start);
    let mut previous = accessor.level(line) & FOLD_MASK;
    let mut level = previous;
    let mut visible = false;
    let mut in_comment = accessor.style(start - 1) == COMMENT;
    for position in start..end {
        let byte = accessor.byte(position);
        let style = accessor.style(position);
        if comments {
            let comment = style == COMMENT;
            level += i32::from(comment) - i32::from(in_comment);
            in_comment = comment;
        }
        if style == STATEMENT && matches!(byte.to_ascii_lowercase(), b'b' | b'c' | b'e') {
            let mut token = [0; 5];
            let mut length = 0;
            for (index, slot) in token.iter_mut().enumerate() {
                let byte = accessor.byte(position + index as isize);
                if !word_byte(byte) {
                    break;
                }
                *slot = byte.to_ascii_lowercase();
                length += 1;
            }
            level += match &token[..length] {
                b"begin" | b"case" => 1,
                b"end" => -1,
                _ => 0,
            };
        }
        if line_end(byte, accessor.byte(position + 1)) {
            let mut fold = previous;
            if !visible && compact {
                fold |= FOLD_WHITE;
            }
            if visible && level > previous {
                fold |= FOLD_HEADER;
            }
            if fold != accessor.level(line) {
                accessor.set_level(line, fold);
            }
            line += 1;
            previous = level;
            visible = false;
        }
        visible |= !matches!(byte, b'\t'..=b'\r' | b' ');
    }
    accessor.set_level(line, previous | (accessor.level(line) & !FOLD_MASK));
}
