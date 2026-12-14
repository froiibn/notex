//! Dart lexical/folding logic ported from LexDart.cxx.
//! Based on Zufu Liu's Dart lexer, adapted by Jiri Techet. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT_LINE: i32 = 1;
const COMMENT_DOC_LINE: i32 = 2;
const COMMENT_BLOCK: i32 = 3;
const COMMENT_DOC_BLOCK: i32 = 4;
const STRING_SQ: i32 = 5;
const STRING_DQ: i32 = 6;
const TRIPLE_SQ: i32 = 7;
const TRIPLE_DQ: i32 = 8;
const RAW_SQ: i32 = 9;
const RAW_DQ: i32 = 10;
const TRIPLE_RAW_SQ: i32 = 11;
const TRIPLE_RAW_DQ: i32 = 12;
const ESCAPE: i32 = 13;
const IDENTIFIER: i32 = 14;
const STRING_IDENTIFIER: i32 = 15;
const OPERATOR: i32 = 16;
const STRING_OPERATOR: i32 = 17;
const SYMBOL_ID: i32 = 18;
const SYMBOL_OP: i32 = 19;
const NUMBER: i32 = 20;
const KEY: i32 = 21;
const METADATA: i32 = 22;
const STRING_EOL: i32 = 27;
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn id_char(ch: i32) -> bool {
    alpha(ch) || digit(ch) || matches!(ch, 95 | 36)
}
fn id_start(ch: i32) -> bool {
    alpha(ch) || matches!(ch, 95 | 36)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn equiv(style: i32) -> bool {
    (0..=4).contains(&style)
}
fn triple(style: i32) -> bool {
    matches!(style, TRIPLE_SQ | TRIPLE_DQ | TRIPLE_RAW_SQ | TRIPLE_RAW_DQ)
}
fn raw(style: i32) -> bool {
    (9..=12).contains(&style)
}
fn double(style: i32) -> bool {
    matches!(style, STRING_DQ | TRIPLE_DQ | RAW_DQ | TRIPLE_RAW_DQ)
}
fn definable(ch: i32) -> bool {
    matches!(
        ch,
        43 | 45 | 42 | 47 | 37 | 126 | 38 | 124 | 94 | 60 | 62 | 61 | 91 | 93
    )
}
unsafe fn notex_dart_lex(
    accessor: *mut c_void,
    words: *const c_void,
    mut start: usize,
    length: usize,
    mut initial: i32,
) {
    let source = Source(accessor);
    let end = start + length;
    let mut line_type = 0;
    let mut comment_level = 0;
    let mut stack: Vec<(i32, i32)> = Vec::new();
    let mut visible = 0;
    let mut before = 0;
    let mut prev_nonwhite = 0;
    let mut escape_outer = 0;
    let mut escape_digits = 0;
    let mut escape_brace = false;
    if initial == STRING_EOL {
        initial = DEFAULT
    }
    if start != 0 {
        let current = source.line(start as isize);
        if current != 0 {
            let mut line = current - 1;
            let mut state = source.line_state(line);
            while state & 4 != 0 && line != 0 {
                line -= 1;
                state = source.line_state(line)
            }
            if state & 4 == 0 {
                line += 1
            }
            if line != current {
                start = if line == 0 {
                    0
                } else {
                    source.line_start(line) as usize
                };
                initial = if start == 0 {
                    0
                } else {
                    source.style(start as isize - 1)
                }
            }
        }
    }
    let mut sc = Context::new(source, start, end - start, initial);
    if sc.current_line > 0 {
        comment_level = source.line_state(sc.current_line - 1) >> 4
    }
    if start == 0 {
        if sc.matches(b"#!") {
            sc.set_state(COMMENT_LINE);
            sc.forward(1);
            line_type = 1
        }
    } else if equiv(initial) {
        let mut pos = start;
        loop {
            pos -= 1;
            let style = source.style(pos as isize);
            if !equiv(style) {
                prev_nonwhite = i32::from(source.byte(pos as isize, b' '));
                break;
            }
            if pos == 0 {
                break;
            }
        }
        before = prev_nonwhite
    }
    while sc.more {
        match sc.state {
            OPERATOR | STRING_OPERATOR => sc.set_state(DEFAULT),
            NUMBER => {
                if !(alpha(sc.ch)
                    || digit(sc.ch)
                    || sc.ch == 95
                    || matches!(sc.ch, 43 | 45) && matches!(sc.ch_prev, 69 | 101)
                    || sc.ch == 46 && sc.ch_next != 46)
                {
                    sc.set_state(DEFAULT)
                }
            }
            IDENTIFIER | STRING_IDENTIFIER | METADATA | SYMBOL_ID => {
                if !id_char(sc.ch) || sc.ch == 36 && sc.state == STRING_IDENTIFIER {
                    if matches!(sc.state, METADATA | SYMBOL_ID) {
                        if sc.ch == 46 {
                            let state = sc.state;
                            sc.set_state(OPERATOR);
                            sc.forward_set_state(state);
                            continue;
                        }
                    } else {
                        let text = sc.current(64, false);
                        let state = sc.state;
                        if state == STRING_IDENTIFIER {
                            sc.set_state(escape_outer);
                            continue;
                        } else {
                            let mut found = false;
                            for slot in 0..4 {
                                if keyword(words, slot, &text) {
                                    sc.change_state(23 + slot as i32);
                                    if slot == 0
                                        && matches!(text.as_slice(), b"import" | b"part")
                                        && visible == sc.length_current()
                                    {
                                        line_type = 2
                                    }
                                    found = true;
                                    break;
                                }
                            }
                            if !found
                                && state == IDENTIFIER
                                && sc.ch == 58
                                && matches!(before, 44 | 123 | 40)
                            {
                                sc.change_state(KEY)
                            }
                        }
                    }
                    sc.set_state(DEFAULT)
                }
            }
            SYMBOL_OP => {
                if !definable(sc.ch) {
                    sc.set_state(DEFAULT)
                }
            }
            COMMENT_LINE | COMMENT_DOC_LINE => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT)
                }
            }
            COMMENT_BLOCK | COMMENT_DOC_BLOCK => {
                if sc.matches(b"*/") {
                    sc.forward(1);
                    comment_level -= 1;
                    if comment_level == 0 {
                        sc.forward_set_state(DEFAULT)
                    }
                } else if sc.matches(b"/*") {
                    sc.forward(1);
                    comment_level += 1
                }
            }
            STRING_SQ | STRING_DQ | TRIPLE_SQ | TRIPLE_DQ | RAW_SQ | RAW_DQ | TRIPLE_RAW_SQ
            | TRIPLE_RAW_DQ => {
                if sc.at_line_start && !triple(sc.state) {
                    sc.set_state(DEFAULT)
                } else if sc.at_line_end && !triple(sc.state) {
                    sc.change_state(STRING_EOL)
                } else if sc.ch == 92 && !raw(sc.state) {
                    if !matches!(sc.ch_next, 10 | 13) {
                        escape_outer = sc.state;
                        escape_brace = false;
                        escape_digits = if sc.ch_next == 120 {
                            3
                        } else if sc.ch_next == 117 {
                            5
                        } else {
                            1
                        };
                        sc.set_state(ESCAPE);
                        sc.forward(1);
                        if sc.matches(b"u{") {
                            escape_brace = true;
                            escape_digits = 7;
                            sc.forward(1)
                        }
                    }
                } else if sc.ch == 36 && !raw(sc.state) {
                    escape_outer = sc.state;
                    sc.set_state(STRING_OPERATOR);
                    sc.forward(1);
                    if sc.ch == 123 {
                        stack.push((escape_outer, 1))
                    } else if sc.ch != 36 && id_start(sc.ch) {
                        sc.set_state(STRING_IDENTIFIER)
                    } else {
                        sc.set_state(escape_outer);
                        continue;
                    }
                } else if sc.ch == if double(sc.state) { 34 } else { 39 }
                    && (!triple(sc.state)
                        || sc.matches(if double(sc.state) { b"\"\"\"" } else { b"'''" }))
                {
                    if triple(sc.state) {
                        sc.forward(2)
                    }
                    sc.forward(1);
                    sc.set_state(DEFAULT)
                }
            }
            STRING_EOL => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT)
                }
            }
            ESCAPE => {
                escape_digits -= 1;
                if escape_digits <= 0
                    || !(0..128).contains(&sc.ch)
                    || !(sc.ch as u8).is_ascii_hexdigit()
                {
                    if escape_brace && sc.ch == 125 {
                        sc.forward(1)
                    }
                    sc.set_state(escape_outer);
                    continue;
                }
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.ch == 47 && matches!(sc.ch_next, 47 | 42) {
                let next = sc.ch_next;
                sc.set_state(if next == 47 {
                    COMMENT_LINE
                } else {
                    COMMENT_BLOCK
                });
                sc.forward(2);
                if sc.ch == next && sc.ch_next != next {
                    sc.change_state(if sc.state == COMMENT_LINE {
                        COMMENT_DOC_LINE
                    } else {
                        COMMENT_DOC_BLOCK
                    })
                }
                if next == 47 {
                    if visible == 0 {
                        line_type = 1
                    }
                } else {
                    comment_level = 1
                }
                continue;
            }
            if sc.ch == 114 && matches!(sc.ch_next, 39 | 34) {
                sc.set_state(if sc.ch_next == 39 { RAW_SQ } else { RAW_DQ });
                sc.forward(2);
                if sc.ch_prev == 39 && sc.matches(b"''") {
                    sc.change_state(TRIPLE_RAW_SQ);
                    sc.forward(2)
                } else if sc.ch_prev == 34 && sc.matches(b"\"\"") {
                    sc.change_state(TRIPLE_RAW_DQ);
                    sc.forward(2)
                }
                continue;
            }
            if matches!(sc.ch, 34 | 39) {
                let dq = sc.ch == 34;
                if sc.matches(if dq { b"\"\"\"" } else { b"'''" }) {
                    sc.set_state(if dq { TRIPLE_DQ } else { TRIPLE_SQ });
                    sc.forward(2)
                } else {
                    before = prev_nonwhite;
                    sc.set_state(if dq { STRING_DQ } else { STRING_SQ })
                }
            } else if digit(sc.ch) || sc.ch == 46 && digit(sc.ch_next) {
                sc.set_state(NUMBER)
            } else if matches!(sc.ch, 64 | 35) && id_start(sc.ch_next) {
                sc.set_state(if sc.ch == 64 { METADATA } else { SYMBOL_ID })
            } else if id_start(sc.ch) {
                before = prev_nonwhite;
                sc.set_state(IDENTIFIER)
            } else if sc.ch == 35 && definable(sc.ch_next) {
                sc.set_state(SYMBOL_OP)
            } else if (33..=126).contains(&sc.ch) {
                sc.set_state(OPERATOR);
                if matches!(sc.ch, 123 | 125) && !stack.is_empty() {
                    let current = stack.last_mut().unwrap();
                    if sc.ch == 123 {
                        current.1 += 1
                    } else {
                        current.1 -= 1;
                        if current.1 == 0 {
                            let state = current.0;
                            sc.change_state(STRING_OPERATOR);
                            sc.forward_set_state(state);
                            stack.pop();
                            continue;
                        }
                    }
                }
            }
        }
        if !space(sc.ch) {
            visible += 1;
            if !equiv(sc.state) {
                prev_nonwhite = sc.ch
            }
        }
        if sc.at_line_end {
            source.set_line_state(
                sc.current_line,
                (comment_level << 4) | line_type | if !stack.is_empty() { 4 } else { 0 },
            );
            line_type = 0;
            visible = 0
        }
        sc.forward(1)
    }
    sc.complete();
}
fn fold_parts(state: i32) -> (i32, i32) {
    (state & 1, (state >> 1) & 1)
}
unsafe fn notex_dart_fold(
    accessor: *mut c_void,
    mut start: usize,
    length: usize,
    mut initial: i32,
) {
    let source = Source(accessor);
    let end = start + length;
    let mut line = source.line(start as isize);
    while line > 0 {
        line -= 1;
        start = source.line_start(line) as usize;
        initial = if start > 0 {
            source.style(start as isize)
        } else {
            0
        };
        if !matches!(
            initial,
            COMMENT_DOC_BLOCK
                | COMMENT_BLOCK
                | TRIPLE_RAW_SQ
                | TRIPLE_RAW_DQ
                | TRIPLE_SQ
                | TRIPLE_DQ
        ) {
            break;
        }
    }
    let mut current = 0x400;
    let mut previous = (0, 0);
    if line > 0 {
        current = source.level(line - 1) >> 16;
        previous = fold_parts(source.line_state(line - 1))
    }
    let mut next = current;
    let mut fold = fold_parts(source.line_state(line));
    let mut line_end = (source.line_start(line + 1) as usize).min(end);
    let mut style = initial;
    while start < end {
        let ch = source.byte(start as isize, b' ');
        let old = style;
        style = source.style(start as isize);
        start += 1;
        let following = source.byte(start as isize, b' ');
        let mut next_style = source.style(start as isize);
        match style {
            COMMENT_BLOCK | COMMENT_DOC_BLOCK => {
                let delta = if ch == b'/' && following == b'*' {
                    1
                } else if ch == b'*' && following == b'/' {
                    -1
                } else {
                    0
                };
                if delta != 0 {
                    next += delta;
                    start += 1;
                    next_style = source.style(start as isize)
                }
            }
            TRIPLE_RAW_SQ | TRIPLE_RAW_DQ | TRIPLE_SQ | TRIPLE_DQ => {
                if style != old && !matches!(old, ESCAPE | STRING_OPERATOR | STRING_IDENTIFIER) {
                    next += 1
                }
                if style != next_style
                    && !matches!(next_style, ESCAPE | STRING_OPERATOR | STRING_IDENTIFIER)
                {
                    next -= 1
                }
            }
            OPERATOR | STRING_OPERATOR => {
                if matches!(ch, b'{' | b'[' | b'(') {
                    next += 1
                } else if matches!(ch, b'}' | b']' | b')') {
                    next -= 1
                }
            }
            _ => {}
        }
        if start == line_end {
            let following_fold = fold_parts(source.line_state(line + 1));
            next = next.max(0x400);
            if fold.0 != 0 {
                next += following_fold.0 - previous.0
            } else if fold.1 != 0 {
                next += following_fold.1 - previous.1
            }
            source.set_level(
                line,
                current | (next << 16) | if current < next { 0x2000 } else { 0 },
            );
            line += 1;
            line_end = (source.line_start(line + 1) as usize).min(end);
            current = next;
            previous = fold;
            fold = following_fold
        }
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

const SCLEX_DART: i32 = 138;

const WORD_LISTS: &[&CStr] = &[
    c"Primary keywords",
    c"Secondary keywords",
    c"Tertiary keywords",
    c"Global type definitions",
];

static LEXICAL_CLASSES: [LexicalClass; 28] = [
    LexicalClass::new(0, c"SCE_DART_DEFAULT", c"default", c"White space"),
    LexicalClass::new(1, c"SCE_DART_COMMENTLINE", c"comment line", c"Comment: //"),
    LexicalClass::new(2, c"SCE_DART_COMMENTLINEDOC", c"comment line documentation", c"Comment: ///"),
    LexicalClass::new(3, c"SCE_DART_COMMENTBLOCK", c"comment", c"Comment: /* */"),
    LexicalClass::new(4, c"SCE_DART_COMMENTBLOCKDOC", c"comment documentation", c"Comment: /** */"),
    LexicalClass::new(5, c"SCE_DART_STRING_SQ", c"literal string", c"Single quoted string"),
    LexicalClass::new(6, c"SCE_DART_STRING_DQ", c"literal string", c"Double quoted string"),
    LexicalClass::new(7, c"SCE_DART_TRIPLE_STRING_SQ", c"literal string multiline", c"Single quoted multiline string"),
    LexicalClass::new(8, c"SCE_DART_TRIPLE_STRING_DQ", c"literal string multiline", c"Double quoted multiline string"),
    LexicalClass::new(9, c"SCE_DART_RAWSTRING_SQ", c"literal string raw", c"Single quoted raw string"),
    LexicalClass::new(10, c"SCE_DART_RAWSTRING_DQ", c"literal string raw", c"Double quoted raw string"),
    LexicalClass::new(11, c"SCE_DART_TRIPLE_RAWSTRING_SQ", c"literal string multiline raw", c"Single quoted multiline raw string"),
    LexicalClass::new(12, c"SCE_DART_TRIPLE_RAWSTRING_DQ", c"literal string multiline raw", c"Double quoted multiline raw string"),
    LexicalClass::new(13, c"SCE_DART_ESCAPECHAR", c"literal string escapesequence", c"Escape sequence"),
    LexicalClass::new(14, c"SCE_DART_IDENTIFIER", c"identifier", c"Identifier"),
    LexicalClass::new(15, c"SCE_DART_IDENTIFIER_STRING", c"identifier interpolated", c"Identifier following $ inside strings"),
    LexicalClass::new(16, c"SCE_DART_OPERATOR", c"operator", c"Operator"),
    LexicalClass::new(17, c"SCE_DART_OPERATOR_STRING", c"operator interpolated", c"Braces following $ inside string"),
    LexicalClass::new(18, c"SCE_DART_SYMBOL_IDENTIFIER", c"identifier symbol", c"Symbol name introduced by #"),
    LexicalClass::new(19, c"SCE_DART_SYMBOL_OPERATOR", c"operator symbol", c"Operator introduced by #"),
    LexicalClass::new(20, c"SCE_DART_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(21, c"SCE_DART_KEY", c"key", c"Keys preceding ':' and named parameters"),
    LexicalClass::new(22, c"SCE_DART_METADATA", c"preprocessor", c"Metadata introduced by @"),
    LexicalClass::new(23, c"SCE_DART_KW_PRIMARY", c"keyword", c"Primary keywords"),
    LexicalClass::new(24, c"SCE_DART_KW_SECONDARY", c"identifier", c"Secondary keywords"),
    LexicalClass::new(25, c"SCE_DART_KW_TERTIARY", c"identifier", c"Tertiary keywords"),
    LexicalClass::new(26, c"SCE_DART_KW_TYPE", c"identifier", c"Global types"),
    LexicalClass::new(27, c"SCE_DART_STRINGEOL", c"error literal string", c"End of line where string is not closed"),
];

struct Options {
    fold: bool,
}

/// Lexilla's `LexerDart`.
struct LexerDart {
    keywords: [WordList; 4],
    options: Options,
    option_set: OptionSet<Options>,
}

impl LexerDart {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: std::array::from_fn(|_| WordList::default()),
            options: Options { fold: false },
            option_set,
        }
    }
}

impl Lexer for LexerDart {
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
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let words: [*const WordList; 4] = std::array::from_fn(|n| &self.keywords[n] as *const WordList);
        unsafe { notex_dart_lex(Source::of(&mut styler).0, words.as_ptr().cast(), start, length as usize, init_style) }
    }
    fn fold(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        if !self.options.fold {
            return;
        }
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        unsafe { notex_dart_fold(Source::of(&mut styler).0, start, length as usize, init_style) }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"dart".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_DART
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerDart::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_DART,
    name: c"dart",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
