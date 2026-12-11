//! Nim lexer and folding from LexNim.cxx by Jad Altahan.
//! Copyright Neil Hodgson and contributors. See ../../lexilla/License.txt.

use crate::lexlib::support;

use std::ffi::c_void;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_DOC: i32 = 2;
const COMMENT_LINE: i32 = 3;
const COMMENT_LINE_DOC: i32 = 4;
const NUMBER: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const WORD: i32 = 8;
const TRIPLE: i32 = 9;
const TRIPLE_DOUBLE: i32 = 10;
const BACKTICKS: i32 = 11;
const FUNCTION: i32 = 12;
const STRING_EOL: i32 = 13;
const NUMBER_ERROR: i32 = 14;
const OPERATOR: i32 = 15;
const IDENTIFIER: i32 = 16;
const FOLD_BASE: i32 = 0x400;
const FOLD_MASK: i32 = 0xfff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum NumberType {
    Binary,
    Octal,
    Exponent,
    Hexadecimal,
    Decimal,
    Error,
}

fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn hex(ch: i32) -> bool {
    digit(ch) || (65..=70).contains(&ch) || (97..=102).contains(&ch)
}
fn alphanumeric(ch: i32) -> bool {
    digit(ch) || letter(ch)
}
fn letter(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn word(ch: i32) -> bool {
    alphanumeric(ch) || matches!(ch, 46 | 95)
}
fn triple(style: i32) -> bool {
    matches!(style, TRIPLE | TRIPLE_DOUBLE)
}
fn comment(style: i32) -> bool {
    matches!(
        style,
        COMMENT | COMMENT_DOC | COMMENT_LINE | COMMENT_LINE_DOC
    )
}

fn number_state(sc: &mut Context, kind: &mut NumberType, decimals: &mut i32) {
    'number: {
        if sc.ch == 39 {
            if matches!(sc.ch_next, 105 | 73 | 117 | 85 | 102 | 70 | 100 | 68) {
                sc.forward(2);
            }
        } else if sc.ch == 46 {
            if digit(sc.ch_next) {
                sc.forward(1);
            } else if *kind <= NumberType::Exponent {
                sc.set_state(OPERATOR);
                break 'number;
            } else {
                *decimals += 1;
                if *kind == NumberType::Decimal {
                    if *decimals <= 1 && !word(sc.ch_next) {
                        break 'number;
                    }
                } else if *kind == NumberType::Hexadecimal {
                    if *decimals <= 1 && hex(sc.ch_next) {
                        break 'number;
                    }
                    sc.set_state(OPERATOR);
                    break 'number;
                }
            }
        } else if sc.ch == 95 {
            if digit(sc.ch_next) {
                sc.forward(1);
            }
        } else if *kind == NumberType::Decimal {
            if sc.ch_prev != 39 && matches!(sc.ch, 101 | 69) {
                *kind = NumberType::Exponent;
                if matches!(sc.ch_next, 43 | 45) {
                    sc.forward(1);
                }
                break 'number;
            }
            if digit(sc.ch) {
                break 'number;
            }
        } else if *kind == NumberType::Hexadecimal {
            if hex(sc.ch) {
                break 'number;
            }
        } else if digit(sc.ch) {
            if *kind == NumberType::Exponent
                || (*kind == NumberType::Octal && sc.ch <= 55)
                || (*kind == NumberType::Binary && sc.ch <= 49)
            {
                break 'number;
            }
            *kind = NumberType::Error;
            break 'number;
        }
        sc.change_state(if *kind == NumberType::Error {
            NUMBER_ERROR
        } else {
            NUMBER
        });
        sc.set_state(DEFAULT);
    }
}

unsafe fn notex_nim_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
    highlight_raw: bool,
) {
    let source = Source(raw);
    let init = if init == STRING_EOL { DEFAULT } else { init };
    let mut sc = Context::new(source, start, length, init);
    let mut line = source.line(start as isize);
    let mut nesting = if line > 0 {
        source.line_state(line - 1)
    } else {
        0
    };
    let mut number_type = NumberType::Decimal;
    let mut decimals = 0;
    let mut function = false;
    let mut raw_string = false;
    let mut raw_identifier = false;
    while sc.more {
        if sc.at_line_start {
            if sc.state == STRING {
                sc.set_state(STRING);
            }
            line = source.line(sc.current_pos as isize);
            source.set_line_state(line, nesting);
        }
        if sc.ch == 92
            && matches!(sc.ch_next, 10 | 13)
            && matches!(sc.state, STRING | CHARACTER)
            && !raw_string
        {
            sc.forward(1);
            if sc.ch == 13 && sc.ch_next == 10 {
                sc.forward(1);
            }
            sc.forward(1);
            continue;
        }
        match sc.state {
            OPERATOR => {
                function = false;
                sc.set_state(DEFAULT);
            }
            NUMBER => number_state(&mut sc, &mut number_type, &mut decimals),
            IDENTIFIER => {
                if sc.ch == 46 || !word(sc.ch) {
                    let token = sc.current(100, false);
                    let mut style = IDENTIFIER;
                    if keyword(words, 0, &token) && !function {
                        let before = source.segment() as isize - 1;
                        if before < 0 || source.byte(before, 0) != b'.' {
                            style = WORD;
                        }
                    } else if function {
                        style = FUNCTION;
                    }
                    sc.change_state(style);
                    sc.set_state(DEFAULT);
                    function = style == WORD
                        && matches!(
                            token.as_slice(),
                            b"proc"
                                | b"func"
                                | b"macro"
                                | b"method"
                                | b"template"
                                | b"iterator"
                                | b"converter"
                        );
                }
                if alphanumeric(sc.ch) && sc.ch_next == 34 {
                    raw_identifier = true;
                    if highlight_raw {
                        let style = if source.byte(sc.current_pos as isize + 2, b' ') == b'"'
                            && source.byte(sc.current_pos as isize + 3, b' ') == b'"'
                        {
                            TRIPLE_DOUBLE
                        } else {
                            STRING
                        };
                        sc.change_state(style);
                    }
                    sc.forward_set_state(DEFAULT);
                }
            }
            FUNCTION => {
                if sc.ch == 96 {
                    function = false;
                    sc.forward_set_state(DEFAULT);
                } else if sc.at_line_end {
                    function = false;
                    sc.change_state(STRING_EOL);
                    sc.forward_set_state(DEFAULT);
                }
            }
            COMMENT => {
                if sc.matches(b"]#") {
                    if nesting > 0 {
                        nesting -= 1;
                    }
                    line = source.line(sc.current_pos as isize);
                    source.set_line_state(line, nesting);
                    sc.forward(1);
                    if nesting == 0 {
                        sc.forward_set_state(DEFAULT);
                    }
                } else if sc.matches(b"#[") {
                    nesting += 1;
                    line = source.line(sc.current_pos as isize);
                    source.set_line_state(line, nesting);
                }
            }
            COMMENT_DOC => {
                if sc.matches(b"]##") {
                    if nesting > 0 {
                        nesting -= 1;
                    }
                    line = source.line(sc.current_pos as isize);
                    source.set_line_state(line, nesting);
                    sc.forward(2);
                    if nesting == 0 {
                        sc.forward_set_state(DEFAULT);
                    }
                } else if sc.matches(b"##[") {
                    nesting += 1;
                    line = source.line(sc.current_pos as isize);
                    source.set_line_state(line, nesting);
                }
            }
            COMMENT_LINE | COMMENT_LINE_DOC => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                }
            }
            STRING => {
                if !raw_identifier && !raw_string && sc.ch == 92 {
                    if matches!(sc.ch_next, 34 | 39 | 92) {
                        sc.forward(1);
                    }
                } else if raw_string && sc.ch == 34 && sc.ch_next == 34 {
                    sc.forward(1);
                } else if sc.ch == 34 {
                    sc.forward_set_state(DEFAULT);
                } else if sc.at_line_end {
                    sc.change_state(STRING_EOL);
                    sc.forward_set_state(DEFAULT);
                }
            }
            CHARACTER => {
                if sc.ch == 92 {
                    if matches!(sc.ch_next, 34 | 39 | 92) {
                        sc.forward(1);
                    }
                } else if sc.ch == 39 {
                    sc.forward_set_state(DEFAULT);
                } else if sc.at_line_end {
                    sc.change_state(STRING_EOL);
                    sc.forward_set_state(DEFAULT);
                }
            }
            BACKTICKS => {
                if sc.ch == 96 {
                    sc.forward_set_state(DEFAULT);
                } else if sc.at_line_end {
                    sc.change_state(STRING_EOL);
                    sc.forward_set_state(DEFAULT);
                }
            }
            TRIPLE_DOUBLE => {
                if sc.matches(b"\"\"\"") {
                    while sc.ch == 34 {
                        sc.forward(1);
                    }
                    sc.set_state(DEFAULT);
                }
            }
            TRIPLE
                if sc.matches(b"'''") => {
                    sc.forward(2);
                    sc.forward_set_state(DEFAULT);
                }
            _ => {}
        }
        if sc.state == DEFAULT {
            if digit(sc.ch) {
                sc.set_state(NUMBER);
                number_type = NumberType::Decimal;
                decimals = 0;
                if sc.ch == 48 {
                    number_type = if matches!(sc.ch_next, 120 | 88) {
                        NumberType::Hexadecimal
                    } else if matches!(sc.ch_next, 98 | 66) {
                        NumberType::Binary
                    } else if digit(sc.ch_next) || sc.ch_next == 111 {
                        NumberType::Octal
                    } else {
                        NumberType::Decimal
                    };
                    if number_type != NumberType::Decimal {
                        sc.forward(1);
                    }
                }
            } else if alphanumeric(sc.ch) && sc.ch_next == 34 {
                raw_string = true;
                let style = if source.byte(sc.current_pos as isize + 2, b' ') == b'"'
                    && source.byte(sc.current_pos as isize + 3, b' ') == b'"'
                {
                    TRIPLE_DOUBLE
                } else {
                    STRING
                };
                sc.set_state(style);
                if if highlight_raw {
                    letter(sc.ch)
                } else {
                    matches!(sc.ch, 114 | 82)
                } {
                    sc.forward(1);
                    if sc.state == TRIPLE_DOUBLE {
                        sc.forward(2);
                    }
                } else {
                    raw_identifier = true;
                    sc.set_state(IDENTIFIER);
                }
            } else if sc.ch == 34 {
                raw_string = false;
                if sc.matches(b"\"\"\"") {
                    sc.set_state(TRIPLE_DOUBLE);
                    while sc.ch == 34 {
                        sc.forward(1);
                        if sc.matches(b"\"\"\"") {
                            sc.forward(1);
                            break;
                        }
                    }
                } else {
                    sc.set_state(STRING);
                }
            } else if sc.ch == 39 {
                let style = if sc.matches(b"'''") {
                    TRIPLE
                } else {
                    CHARACTER
                };
                sc.set_state(style);
            } else if sc.ch == 96 {
                sc.set_state(if function { FUNCTION } else { BACKTICKS });
            } else if alphanumeric(sc.ch) || sc.ch == 95 {
                sc.set_state(IDENTIFIER);
            } else if sc.ch == 35 {
                if sc.matches(b"##[") || sc.matches(b"#[") {
                    nesting += 1;
                    line = source.line(sc.current_pos as isize);
                    source.set_line_state(line, nesting);
                }
                if sc.matches(b"##[") {
                    sc.set_state(COMMENT_DOC);
                    sc.forward(1);
                } else if sc.matches(b"#[") {
                    sc.set_state(COMMENT);
                    sc.forward(1);
                } else if sc.matches(b"##") {
                    sc.set_state(COMMENT_LINE_DOC);
                } else {
                    sc.set_state(COMMENT_LINE);
                }
            } else if sc.ch as u8 == 0 || b"()[]{}:=;-\\/&%$!+<>|^?,.*~@".contains(&(sc.ch as u8)) {
                sc.set_state(OPERATOR);
            }
        }
        if sc.at_line_end {
            function = false;
            raw_string = false;
            raw_identifier = false;
        }
        sc.forward(1);
    }
    sc.complete();
}

fn indent(source: Source, line: isize) -> i32 {
    let mut at = source.line_start(line);
    let end = source.line_start(line + 1) - 1;
    let mut ch = source.byte(at, 0);
    let mut style = source.style(at);
    let mut indent = 0;
    while (matches!(ch, b' ' | b'\t') || triple(style)) && at < end {
        indent = if ch == b'\t' {
            (indent / 8 + 1) * 8
        } else {
            indent + 1
        };
        at += 1;
        ch = source.byte(at, 0);
        style = source.style(at);
    }
    if !comment(style) {
        indent += FOLD_BASE;
    }
    if source.line_start(line) == source.length() as isize
        || matches!(ch, b' ' | b'\t' | b'\r' | b'\n')
        || comment(style)
    {
        indent | FOLD_WHITE
    } else {
        indent
    }
}

unsafe fn notex_nim_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    compact: bool,
) {
    let source = Source(raw);
    let doc_lines = source.line(source.length() as isize);
    let end = (start + length) as isize;
    let max_lines = source.line(if end == source.length() as isize {
        end
    } else {
        end - 1
    });
    let mut line = source.line(start as isize);
    let mut current_indent = indent(source, line);
    while line > 0 {
        line -= 1;
        current_indent = indent(source, line);
        if current_indent & FOLD_WHITE == 0 {
            break;
        }
    }
    let mut current_level = current_indent & FOLD_MASK;
    while line <= doc_lines && line <= max_lines {
        let mut next = line + 1;
        let mut next_indent = current_indent;
        let mut level = current_indent;
        if next <= doc_lines {
            next_indent = indent(source, next);
        }
        if next_indent & FOLD_WHITE != 0 {
            next_indent = FOLD_WHITE | current_level;
        }
        while next < doc_lines && next_indent & FOLD_WHITE != 0 {
            next += 1;
            next_indent = indent(source, next);
        }
        let next_level = next_indent & FOLD_MASK;
        let before = current_level.max(next_level);
        let mut skip = next;
        let mut skip_level = next_level;
        loop {
            skip -= 1;
            if skip <= line {
                break;
            }
            let skipped = indent(source, skip);
            if compact {
                if skipped & FOLD_MASK > next_level {
                    skip_level = before;
                }
                source.set_level(skip, skip_level | (skipped & FOLD_WHITE));
            } else {
                if skipped & FOLD_MASK > next_level && skipped & FOLD_WHITE == 0 {
                    skip_level = before;
                }
                source.set_level(skip, skip_level);
            }
        }
        if current_indent & FOLD_WHITE == 0 && current_indent & FOLD_MASK < next_indent & FOLD_MASK
        {
            level |= FOLD_HEADER;
        }
        source.set_level(line, if compact { level } else { level & !FOLD_WHITE });
        current_indent = next_indent;
        current_level = next_level;
        line = next;
    }
}

use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule},
    option_set::OptionSet,
    word_list::WordList,
};
use std::ffi::{CStr, c_char};

const SCLEX_NIM: i32 = 126;
const SC_LINE_END_TYPE_UNICODE: i32 = 1;

const WORD_LISTS: &[&CStr] = &[
    c"Keywords",
];

static LEXICAL_CLASSES: [LexicalClass; 17] = [
    LexicalClass::new(0, c"SCE_NIM_DEFAULT", c"default", c"White space"),
    LexicalClass::new(1, c"SCE_NIM_COMMENT", c"comment block", c"Block comment"),
    LexicalClass::new(2, c"SCE_NIM_COMMENTDOC", c"comment block doc", c"Block doc comment"),
    LexicalClass::new(3, c"SCE_NIM_COMMENTLINE", c"comment line", c"Line comment"),
    LexicalClass::new(4, c"SCE_NIM_COMMENTLINEDOC", c"comment doc", c"Line doc comment"),
    LexicalClass::new(5, c"SCE_NIM_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(6, c"SCE_NIM_STRING", c"literal string", c"String"),
    LexicalClass::new(7, c"SCE_NIM_CHARACTER", c"literal string", c"Single quoted string"),
    LexicalClass::new(8, c"SCE_NIM_WORD", c"keyword", c"Keyword"),
    LexicalClass::new(9, c"SCE_NIM_TRIPLE", c"literal string", c"Triple quotes"),
    LexicalClass::new(10, c"SCE_NIM_TRIPLEDOUBLE", c"literal string", c"Triple double quotes"),
    LexicalClass::new(11, c"SCE_NIM_BACKTICKS", c"operator definition", c"Identifiers"),
    LexicalClass::new(12, c"SCE_NIM_FUNCNAME", c"identifier", c"Function name definition"),
    LexicalClass::new(13, c"SCE_NIM_STRINGEOL", c"error literal string", c"String is not closed"),
    LexicalClass::new(14, c"SCE_NIM_NUMERROR", c"numeric error", c"Numeric format error"),
    LexicalClass::new(15, c"SCE_NIM_OPERATOR", c"operator", c"Operators"),
    LexicalClass::new(16, c"SCE_NIM_IDENTIFIER", c"identifier", c"Identifiers"),
];

struct Options {
    fold: bool,
    fold_compact: bool,
    highlight_raw_str_ident: bool,
}

/// Lexilla's `LexerNim`.
struct LexerNim {
    keywords: WordList,
    options: Options,
    option_set: OptionSet<Options>,
}

impl LexerNim {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("lexer.nim.raw.strings.highlight.ident", |options: &mut Options| &mut options.highlight_raw_str_ident, "Set to 1 to enable highlighting generalized raw string identifiers. Generalized raw string identifiers are anything other than r (or R).");
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: WordList::default(),
            options: Options {
                fold: true,
                fold_compact: true,
                highlight_raw_str_ident: false,
            },
            option_set,
        }
    }
}

impl Lexer for LexerNim {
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
    fn word_list_set(&mut self, n: i32, list: &[u8]) -> Position {
        if n != 0 {
            return -1;
        }
        let mut candidate = WordList::default();
        candidate.set(list, false);
        if self.keywords != candidate {
            self.keywords.set(list, false);
            return 0;
        }
        -1
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let words: [*const WordList; 1] = [&self.keywords];
        unsafe {
            notex_nim_lex(
                Source::of(&mut source).0,
                words.as_ptr().cast(),
                start,
                length as usize,
                init_style,
                self.options.highlight_raw_str_ident,
            )
        }
    }
    fn fold(&mut self, start: usize, length: Position, _init_style: i32, document: *mut IDocument) {
        if !self.options.fold {
            return;
        }
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        unsafe { notex_nim_fold(Source::of(&mut source).0, start, length as usize, self.options.fold_compact) }
    }
    fn line_end_types_supported(&mut self) -> i32 {
        SC_LINE_END_TYPE_UNICODE
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"nim".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_NIM
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerNim::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_NIM,
    name: c"nim",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
