//! Julia lexing and folding from LexJulia.cxx by Bertrand Lacoste.
//! See ../../lexilla/License.txt for upstream licensing.

use crate::lexlib::support;
#[path = "julia_lexer_unicode.rs"]
mod unicode;

use std::ffi::c_void;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const KEYWORD1: i32 = 3;
const KEYWORD2: i32 = 4;
const KEYWORD3: i32 = 5;
const CHARACTER: i32 = 6;
const OPERATOR: i32 = 7;
const BRACKET: i32 = 8;
const IDENTIFIER: i32 = 9;
const STRING: i32 = 10;
const SYMBOL: i32 = 11;
const MACRO: i32 = 12;
const INTERPOLATION: i32 = 13;
const DOCSTRING: i32 = 14;
const STRING_LITERAL: i32 = 15;
const COMMAND: i32 = 16;
const COMMAND_LITERAL: i32 = 17;
const TYPE_ANNOTATION: i32 = 18;
const ERROR: i32 = 19;
const KEYWORD4: i32 = 20;
const TYPE_OPERATOR: i32 = 21;
const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

fn digit(ch: i32, base: i32) -> bool {
    if base <= 10 {
        ch >= 48 && ch < 48 + base
    } else {
        (48..=57).contains(&ch)
            || (65..65 + base - 10).contains(&ch)
            || (97..97 + base - 10).contains(&ch)
    }
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn exponent(ch: i32, base: i32) -> bool {
    (base == 10 && matches!(ch, 101 | 69 | 102)) || (base == 16 && matches!(ch, 112 | 80))
}

fn scan_digits(sc: &mut Context, base: i32, separators: bool) {
    while digit(sc.ch_next, base) || (separators && sc.ch_next == 95) {
        sc.forward(1);
    }
}

fn scan_hex(sc: &mut Context, max: usize) -> bool {
    sc.forward(1);
    if !digit(sc.ch, 16) {
        return true;
    }
    let mut count = 0;
    while digit(sc.ch, 16) && count < max {
        sc.forward(1);
        count += 1;
    }
    false
}

fn resume_character(sc: &mut Context, lexerror: bool) {
    let mut error = false;
    if sc.ch_prev == 39 && sc.ch == 39 && sc.ch_next == 39 {
        sc.forward(1);
        sc.forward_set_state(DEFAULT);
        return;
    } else if lexerror && sc.ch_prev == 39 && sc.ch == 39 {
        sc.change_state(ERROR);
        sc.forward_set_state(DEFAULT);
    } else if sc.ch == 92 {
        sc.forward(1);
        if matches!(sc.ch, 39 | 92 | 110 | 116 | 97 | 98 | 101 | 102 | 114 | 118) {
            sc.forward(1);
        } else if sc.ch == 120 {
            error |= scan_hex(sc, 2);
        } else if sc.ch == 117 {
            error |= scan_hex(sc, 4);
        } else if sc.ch == 85 {
            error |= scan_hex(sc, 8);
        } else if digit(sc.ch, 8) {
            let mut count = 1;
            sc.forward(1);
            while digit(sc.ch, 8) && count < 3 {
                sc.forward(1);
                count += 1;
            }
        }
        if lexerror {
            if sc.ch != 39 {
                error = true;
                while sc.more && !matches!(sc.ch, 39 | 13 | 10) {
                    sc.forward(1);
                }
            }
            if error {
                sc.change_state(ERROR);
                sc.forward_set_state(DEFAULT);
            }
        }
    } else if lexerror {
        if sc.ch < 0x20 || sc.ch > 0x10ffff {
            error = true;
        } else {
            sc.forward(1);
            if sc.ch != 39 {
                error = true;
                while sc.more && !matches!(sc.ch, 39 | 13 | 10) {
                    sc.forward(1);
                }
            }
        }
        if error {
            sc.change_state(ERROR);
            sc.forward_set_state(DEFAULT);
        }
    }
    if sc.ch == 39 {
        if sc.ch_next == 39 {
            sc.forward(1);
        } else {
            sc.forward_set_state(DEFAULT);
        }
    }
}

fn parenthesized_interpolation(sc: &mut Context) {
    let mut level = 0;
    let mut quoted = false;
    while sc.more {
        if sc.ch == 34 && sc.ch_prev != 92 {
            quoted = !quoted;
        } else if !quoted {
            let character = sc.ch_prev == 39 && sc.ch_next == 39;
            if sc.ch == 40 && !character {
                level += 1;
            } else if sc.ch == 41 && !character && level > 0 {
                level -= 1;
                if level == 0 {
                    return;
                }
            }
        }
        sc.forward(1);
    }
}

fn init_number(sc: &mut Context, base: &mut i32, dotted: &mut bool) {
    *base = 10;
    *dotted = false;
    sc.set_state(NUMBER);
    if sc.ch == 48 {
        match sc.ch_next {
            120 => {
                sc.forward(1);
                *base = 16;
                if sc.ch_next == 46 {
                    sc.forward(1);
                    *dotted = true;
                }
            }
            111 => {
                sc.forward(1);
                *base = 8;
            }
            98 => {
                sc.forward(1);
                *base = 2;
            }
            _ => {}
        }
    } else if sc.ch == 46 {
        *dotted = true;
    }
}

fn resume_string(sc: &mut Context, quote: i32, triple: bool, interpolation: bool) {
    let previous = sc.state;
    if sc.ch == 92 {
        if sc.ch_next == quote || matches!(sc.ch_next, 92 | 36) {
            sc.forward(1);
        }
    } else if interpolation && sc.ch == 36 {
        let mut check_current = false;
        if sc.ch_next == 40 {
            sc.set_state(INTERPOLATION);
            parenthesized_interpolation(sc);
            sc.forward_set_state(previous);
            check_current = true;
        } else if unicode::identifier_start(sc.ch_next) {
            sc.set_state(INTERPOLATION);
            sc.forward(2);
            while sc.more && unicode::identifier(sc.ch) {
                sc.forward(1);
            }
            sc.set_state(previous);
            check_current = true;
        }
        if check_current {
            resume_string(sc, quote, triple, interpolation);
        }
    } else if sc.ch == quote {
        if triple {
            if sc.ch_next == quote && sc.relative_character(2) == quote {
                let next = sc.current_pos + 2;
                while next > sc.current_pos && sc.more {
                    sc.forward(1);
                }
                sc.forward_set_state(DEFAULT);
            }
        } else {
            sc.forward_set_state(DEFAULT);
        }
    }
}

fn resume_number(sc: &mut Context, base: i32, dotted: &mut bool, lexerror: bool) {
    if exponent(sc.ch, base) {
        if digit(sc.ch_next, 10) || matches!(sc.ch_next, 43 | 45) {
            sc.forward(1);
            scan_digits(sc, 10, false);
            sc.forward(1);
        }
        sc.set_state(DEFAULT);
    } else if sc.ch == 46 && sc.ch_next == 46 {
        sc.set_state(OPERATOR);
        sc.forward(1);
        sc.forward_set_state(DEFAULT);
    } else if sc.ch == 46 && !*dotted {
        *dotted = true;
        scan_digits(sc, base, true);
    } else if digit(sc.ch, base) || sc.ch == 95 {
        scan_digits(sc, base, true);
    } else if digit(sc.ch, 10) && !digit(sc.ch, base) {
        if lexerror {
            sc.change_state(ERROR);
        }
        scan_digits(sc, 10, false);
        sc.forward_set_state(DEFAULT);
    } else {
        sc.set_state(DEFAULT);
    }
}

fn resume_operator(sc: &mut Context) {
    if sc.ch_next == 58
        && (matches!(sc.ch, 58 | 60) || (sc.ch == 62 && !matches!(sc.ch_prev, 45 | 61)))
    {
        sc.forward(1);
        sc.forward_set_state(DEFAULT);
    } else if matches!(sc.ch, 58 | 39)
        || (sc.ch == 46 && sc.ch_prev != 46)
        || unicode::identifier_start(sc.ch)
        || (!(sc.ch_prev == 46 && unicode::operator_start(sc.ch)) && !unicode::operator(sc.ch))
    {
        sc.set_state(DEFAULT);
    }
}

unsafe fn notex_julia_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
    flags: u32,
) {
    let source = Source(raw);
    source.start_at(start);
    source.start_segment(start);
    let initial_line = source.line(start as isize);
    let previous = if initial_line > 0 {
        source.line_state(initial_line - 1)
    } else {
        0
    };
    let mut transpose = previous & 1 != 0;
    let mut triple_documentation = previous & 2 != 0;
    let mut triple_command = previous & 4 != 0;
    let mut raw_string = previous & 8 != 0;
    let mut indexing = (previous >> 4) & 15;
    let mut comprehension = (previous >> 8) & 15;
    let mut depth = (previous >> 12) & 15;
    let mut base = 10;
    let mut dotted = false;
    let mut sc = Context::new(source, start, length, init);
    while sc.more {
        match sc.state {
            BRACKET | TYPE_OPERATOR => sc.set_state(DEFAULT),
            OPERATOR => resume_operator(&mut sc),
            TYPE_ANNOTATION => {
                if !unicode::identifier(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            IDENTIFIER => {
                if sc.ch == 34 {
                    raw_string = true;
                    sc.change_state(STRING_LITERAL);
                    sc.set_state(DEFAULT);
                } else if sc.ch == 96 {
                    raw_string = true;
                    sc.change_state(COMMAND_LITERAL);
                    sc.set_state(DEFAULT);
                } else if !unicode::identifier(sc.ch) {
                    let token = sc.current(1024, false);
                    if indexing > 0 && matches!(token.as_slice(), b"begin" | b"end") {
                        sc.change_state(NUMBER);
                        transpose = false;
                    } else if keyword(words, 0, &token) {
                        sc.change_state(KEYWORD1);
                        transpose = false;
                    } else if keyword(words, 1, &token) {
                        sc.change_state(KEYWORD2);
                        transpose = false;
                    } else if keyword(words, 2, &token) {
                        sc.change_state(KEYWORD3);
                        transpose = false;
                    } else if keyword(words, 3, &token) {
                        sc.change_state(KEYWORD4);
                    }
                    sc.set_state(DEFAULT);
                }
            }
            NUMBER => resume_number(&mut sc, base, &mut dotted, flags & 2 != 0),
            CHARACTER => resume_character(&mut sc, flags & 2 != 0),
            DOCSTRING | STRING => {
                let triple = sc.state == DOCSTRING;
                resume_string(&mut sc, 34, triple, !raw_string);
                if sc.state == DEFAULT && raw_string {
                    raw_string = false;
                }
            }
            COMMAND => resume_string(&mut sc, 96, triple_command, !raw_string),
            MACRO => {
                if space(sc.ch) || !unicode::identifier(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            SYMBOL => {
                if !unicode::identifier(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            COMMENT => {
                if depth > 0 {
                    if sc.matches(b"=#") {
                        depth -= 1;
                        sc.forward(1);
                        if depth == 0 {
                            sc.forward_set_state(DEFAULT);
                        }
                    } else if sc.matches(b"#=") {
                        depth += 1;
                        sc.forward(1);
                    }
                } else if sc.at_line_end || matches!(sc.ch, 13 | 10) {
                    sc.set_state(DEFAULT);
                    transpose = false;
                }
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            match sc.ch {
                35 => {
                    sc.set_state(COMMENT);
                    if sc.ch_next == 61 {
                        depth += 1;
                        sc.forward(1);
                    }
                }
                33 => {
                    sc.set_state(OPERATOR);
                    transpose = false;
                }
                39 => sc.set_state(if transpose { OPERATOR } else { CHARACTER }),
                34 => {
                    triple_documentation = sc.ch_next == 34 && sc.relative_character(2) == 34;
                    if triple_documentation {
                        sc.set_state(DOCSTRING);
                        let next = sc.current_pos + 2;
                        while next > sc.current_pos && sc.more {
                            sc.forward(1);
                        }
                    } else {
                        sc.set_state(STRING);
                    }
                }
                96 => {
                    triple_command = sc.ch_next == 96 && sc.relative_character(2) == 96;
                    sc.set_state(COMMAND);
                    if triple_command {
                        let next = sc.current_pos + 2;
                        while next > sc.current_pos && sc.more {
                            sc.forward(1);
                        }
                    }
                }
                ch if digit(ch, 10) || (ch == 46 && digit(sc.ch_next, 10)) => {
                    init_number(&mut sc, &mut base, &mut dotted)
                }
                ch if unicode::identifier_start(ch) => {
                    sc.set_state(IDENTIFIER);
                    transpose = true;
                }
                64 => {
                    sc.set_state(MACRO);
                    transpose = false;
                }
                ch if matches!(ch, 58 | 60 | 62) && sc.ch_next == 58 => {
                    sc.set_state(TYPE_OPERATOR);
                    sc.forward(1);
                    if flags & 1 != 0 && unicode::identifier_start(sc.ch_next) {
                        sc.forward_set_state(TYPE_ANNOTATION);
                    }
                }
                58 => {
                    let style = if unicode::identifier_start(sc.ch_next)
                        && !unicode::identifier(sc.ch_prev)
                        && !matches!(sc.ch_prev, 41 | 93)
                    {
                        SYMBOL
                    } else {
                        OPERATOR
                    };
                    sc.set_state(style);
                }
                ch if matches!(ch, 40 | 41 | 91 | 93 | 123 | 125) => {
                    match ch {
                        91 => {
                            comprehension += 1;
                            indexing += 1;
                        }
                        93 if indexing > 0 => {
                            comprehension -= 1;
                            indexing -= 1;
                        }
                        40 => comprehension += 1,
                        41 if comprehension > 0 => comprehension -= 1,
                        _ => {}
                    }
                    transpose = matches!(ch, 41 | 93 | 125);
                    sc.set_state(BRACKET);
                }
                ch if unicode::operator_start(ch) => {
                    transpose = false;
                    sc.set_state(OPERATOR);
                }
                _ => transpose = false,
            }
        }
        if sc.at_line_end {
            let state = i32::from(transpose)
                | (i32::from(triple_documentation) << 1)
                | (i32::from(triple_command) << 2)
                | (i32::from(raw_string) << 3)
                | ((indexing & 15) << 4)
                | ((comprehension & 15) << 8)
                | ((depth & 15) << 12);
            source.set_line_state(source.line(sc.current_pos as isize), state);
        }
        sc.forward(1);
    }
    sc.complete();
}

fn keyword_fold(token: &[u8]) -> i32 {
    match token {
        b"if" | b"for" | b"while" | b"try" | b"do" | b"begin" | b"let" | b"baremodule"
        | b"quote" | b"module" | b"struct" | b"type" | b"macro" | b"function" => 1,
        b"end" => -1,
        _ => 0,
    }
}

unsafe fn notex_julia_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    flags: u32,
) {
    let source = Source(raw);
    let end = start + length;
    let mut visible = 0;
    let mut line = source.line(start as isize);
    let mut current_level = FOLD_BASE;
    let mut previous_state = 0;
    if line > 0 {
        current_level = source.level(line - 1) >> 16;
        previous_state = source.line_state(line - 1);
    }
    let mut indexing = (previous_state >> 4) & 15;
    let mut comprehension = (previous_state >> 8) & 15;
    let mut next_line_start = source.line_start(line + 1);
    let mut next_level = current_level;
    let mut previous_style = source.style(start as isize - 1);
    let mut token = Vec::with_capacity(100);
    for pos in start..end {
        let ch = source.byte(pos as isize, 0);
        let next = source.byte(pos as isize + 1, b' ');
        let style = source.style(pos as isize);
        let next_style = source.style(pos as isize + 1);
        let eol = pos as isize == next_line_start - 1;
        if flags & 1 != 0 && style == COMMENT {
            if ch == b'#' && next == b'=' {
                next_level += 1;
            }
            if ch == b'=' && next == b'#' && next_level > 0 {
                next_level -= 1;
            }
        }
        if flags & 8 != 0 {
            if style == BRACKET {
                match ch {
                    b'[' => {
                        comprehension += 1;
                        indexing += 1;
                        next_level += 1;
                    }
                    b']' => {
                        comprehension -= 1;
                        indexing -= 1;
                        next_level -= 1;
                    }
                    b'(' => {
                        comprehension += 1;
                        next_level += 1;
                    }
                    b')' => {
                        comprehension -= 1;
                        next_level -= 1;
                    }
                    _ => {}
                }
                indexing = indexing.max(0);
                comprehension = comprehension.max(0);
            }
            if style == KEYWORD1 {
                token.push(ch);
                if token.len() == 100 {
                    token.clear();
                    token.push(0);
                }
                if next_style != KEYWORD1 {
                    if comprehension <= 0 && indexing <= 0 {
                        let length = token.iter().position(|&ch| ch == 0).unwrap_or(token.len());
                        next_level += keyword_fold(&token[..length]);
                    }
                    token.clear();
                }
            }
        }
        if flags & 4 != 0 {
            if previous_style != DOCSTRING && style == DOCSTRING {
                next_level += 1;
            } else if style == DOCSTRING && next_style != DOCSTRING {
                next_level -= 1;
            }
        }
        next_level = next_level.max(0);
        // The original fold code reads signed char and IsASpace only accepts ASCII.
        if !space(ch as i8 as i32) {
            visible += 1;
        }
        previous_style = style;
        if eol || pos + 1 == end {
            let mut level = current_level | (next_level << 16);
            if visible == 0 && flags & 2 != 0 {
                level |= FOLD_WHITE;
            }
            if current_level < next_level {
                level |= FOLD_HEADER;
            }
            if level != source.level(line) {
                source.set_level(line, level);
            }
            line += 1;
            next_line_start = source.line_start(line + 1);
            current_level = next_level;
            if eol && pos as isize == source.length() as isize - 1 {
                source.set_level(line, current_level | (current_level << 16) | FOLD_WHITE);
            }
            visible = 0;
        }
    }
}

use crate::lexlib::{
    accessor::{Accessor, PropSet},
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule},
    option_set::OptionSet,
    word_list::WordList,
};
use std::ffi::{CStr, c_char};

const SCLEX_JULIA: i32 = 133;

const WORD_LISTS: &[&CStr] = &[
    c"Primary keywords and identifiers",
    c"Built in types",
    c"Other keywords",
    c"Built in functions",
];

static LEXICAL_CLASSES: [LexicalClass; 22] = [
    LexicalClass::new(0, c"SCE_JULIA_DEFAULT", c"default", c"White space"),
    LexicalClass::new(1, c"SCE_JULIA_COMMENT", c"comment", c"Comment"),
    LexicalClass::new(2, c"SCE_JULIA_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(3, c"SCE_JULIA_KEYWORD1", c"keyword", c"Reserved keywords"),
    LexicalClass::new(4, c"SCE_JULIA_KEYWORD2", c"identifier", c"Builtin type names"),
    LexicalClass::new(5, c"SCE_JULIA_KEYWORD3", c"identifier", c"Constants"),
    LexicalClass::new(6, c"SCE_JULIA_CHAR", c"literal string character", c"Single quoted string"),
    LexicalClass::new(7, c"SCE_JULIA_OPERATOR", c"operator", c"Operator"),
    LexicalClass::new(8, c"SCE_JULIA_BRACKET", c"bracket operator", c"Bracket operator"),
    LexicalClass::new(9, c"SCE_JULIA_IDENTIFIER", c"identifier", c"Identifier"),
    LexicalClass::new(10, c"SCE_JULIA_STRING", c"literal string", c"Double quoted String"),
    LexicalClass::new(11, c"SCE_JULIA_SYMBOL", c"literal string symbol", c"Symbol"),
    LexicalClass::new(12, c"SCE_JULIA_MACRO", c"macro preprocessor", c"Macro"),
    LexicalClass::new(13, c"SCE_JULIA_STRINGINTERP", c"literal string interpolated", c"String interpolation"),
    LexicalClass::new(14, c"SCE_JULIA_DOCSTRING", c"literal string documentation", c"Docstring"),
    LexicalClass::new(15, c"SCE_JULIA_STRINGLITERAL", c"literal string", c"String literal prefix"),
    LexicalClass::new(16, c"SCE_JULIA_COMMAND", c"literal string command", c"Command"),
    LexicalClass::new(17, c"SCE_JULIA_COMMANDLITERAL", c"literal string command", c"Command literal prefix"),
    LexicalClass::new(18, c"SCE_JULIA_TYPEANNOT", c"identifier type", c"Type annotation identifier"),
    LexicalClass::new(19, c"SCE_JULIA_LEXERROR", c"lexer error", c"Lexing error"),
    LexicalClass::new(20, c"SCE_JULIA_KEYWORD4", c"identifier", c"Builtin function names"),
    LexicalClass::new(21, c"SCE_JULIA_TYPEOPERATOR", c"operator type", c"Type annotation operator"),
];

struct Options {
    fold: bool,
    fold_comment: bool,
    fold_compact: bool,
    fold_docstring: bool,
    fold_syntax_based: bool,
    highlight_typeannotation: bool,
    highlight_lexerror: bool,
}

/// Lexilla's `LexerJulia`. The word lists are keywords, identifiers2,
/// identifiers3 and identifiers4.
struct LexerJulia {
    keywords: [WordList; 4],
    options: Options,
    option_set: OptionSet<Options>,
}

impl LexerJulia {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_bool("fold.comment", |options: &mut Options| &mut options.fold_comment, "");
        option_set.define_bool("fold.julia.docstring", |options: &mut Options| &mut options.fold_docstring, "Fold multiline triple-doublequote strings, usually used to document a function or type above the definition.");
        option_set.define_bool("fold.julia.syntax.based", |options: &mut Options| &mut options.fold_syntax_based, "Set this property to 0 to disable syntax based folding.");
        option_set.define_bool("lexer.julia.highlight.typeannotation", |options: &mut Options| &mut options.highlight_typeannotation, "This option enables highlighting of the type identifier after `::`.");
        option_set.define_bool("lexer.julia.highlight.lexerror", |options: &mut Options| &mut options.highlight_lexerror, "This option enables highlighting of syntax error int character or number definition.");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: std::array::from_fn(|_| WordList::default()),
            options: Options {
                fold: true,
                fold_comment: true,
                fold_compact: false,
                fold_docstring: true,
                fold_syntax_based: true,
                highlight_typeannotation: false,
                highlight_lexerror: false,
            },
            option_set,
        }
    }
}

impl Lexer for LexerJulia {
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
        let changed = usize::try_from(n)
            .ok()
            .and_then(|n| self.keywords.get_mut(n))
            .is_some_and(|words| words.set(list, false));
        if changed { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let properties = PropSet::default();
        let mut source = unsafe { Accessor::new(document, &properties) };
        let words: [*const WordList; 4] = std::array::from_fn(|n| &self.keywords[n] as *const WordList);
        let flags = (if self.options.highlight_typeannotation { 1 } else { 0 })
            | (if self.options.highlight_lexerror { 2 } else { 0 });
        unsafe { notex_julia_lex(Source::of(&mut source).0, words.as_ptr().cast(), start, length as usize, init_style, flags) }
    }
    fn fold(&mut self, start: usize, length: Position, _init_style: i32, document: *mut IDocument) {
        if !self.options.fold {
            return;
        }
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let options = &self.options;
        let flags = (if options.fold_comment { 1 } else { 0 })
            | (if options.fold_compact { 2 } else { 0 })
            | (if options.fold_docstring { 4 } else { 0 })
            | (if options.fold_syntax_based { 8 } else { 0 });
        unsafe { notex_julia_fold(Source::of(&mut source).0, start, length as usize, flags) }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"julia".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_JULIA
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerJulia::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_JULIA,
    name: c"julia",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
