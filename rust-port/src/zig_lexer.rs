//! Zig lexer and folding ported from Lexilla's LexZig.cxx.
//! Based on Zufu Liu's lexer and Jiri Techet's Scintilla adaptation.
//! See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const DOC_COMMENT: i32 = 2;
const TOP_COMMENT: i32 = 3;
const NUMBER: i32 = 4;
const OPERATOR: i32 = 5;
const CHARACTER: i32 = 6;
const STRING: i32 = 7;
const MULTISTRING: i32 = 8;
const ESCAPE: i32 = 9;
const IDENTIFIER: i32 = 10;
const FUNCTION: i32 = 11;
const BUILTIN: i32 = 12;
const PRIMARY: i32 = 13;
const SECONDARY: i32 = 14;
const TERTIARY: i32 = 15;
const TYPE: i32 = 16;
const IDENTIFIER_STRING: i32 = 17;
const STRING_EOL: i32 = 18;
const FOLD_BASE: i32 = 0x400;
const FOLD_HEADER: i32 = 0x2000;

fn identifier_start(ch: i32) -> bool {
    ch >= 0x80 || ch == 95 || (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn identifier(ch: i32) -> bool {
    identifier_start(ch) || (48..=57).contains(&ch)
}
fn decimal(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn hex(ch: i32) -> bool {
    decimal(ch) || (65..=70).contains(&ch) || (97..=102).contains(&ch)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}

unsafe fn notex_zig_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(accessor);
    let mut sc = Context::new(
        source,
        start,
        length,
        if init == STRING_EOL { DEFAULT } else { init },
    );
    let mut keyword_type = DEFAULT;
    let mut visible_chars = 0;
    let mut line_state = 0;
    let mut escape_outer = DEFAULT;
    let mut escape_digits = 0;
    let mut escape_brace = false;
    while sc.more {
        match sc.state {
            OPERATOR => sc.set_state(DEFAULT),
            NUMBER => {
                if !(sc.ch < 0x80 && identifier(sc.ch))
                    && !((sc.ch == 43 || sc.ch == 45) && matches!(sc.ch_prev, 69 | 101))
                    && !(sc.ch == 46 && sc.ch_next != 46)
                {
                    sc.set_state(DEFAULT);
                }
            }
            IDENTIFIER | BUILTIN if !identifier(sc.ch) => {
                if sc.state == IDENTIFIER {
                    let token = sc.current(64, false);
                    if keyword_type != DEFAULT {
                        sc.change_state(keyword_type);
                    } else if keyword(words, 0, &token) {
                        sc.change_state(PRIMARY);
                        keyword_type = if token == b"fn" { FUNCTION } else { DEFAULT };
                    } else if keyword(words, 1, &token) {
                        sc.change_state(SECONDARY);
                    } else if keyword(words, 2, &token) {
                        sc.change_state(TERTIARY);
                    } else if keyword(words, 3, &token) {
                        sc.change_state(TYPE);
                    }
                }
                if sc.state != PRIMARY {
                    keyword_type = DEFAULT;
                }
                sc.set_state(DEFAULT);
            }
            CHARACTER | STRING | MULTISTRING | IDENTIFIER_STRING => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                } else if sc.at_line_end && sc.state != MULTISTRING {
                    sc.change_state(STRING_EOL);
                } else if sc.ch == 92 && sc.state != MULTISTRING {
                    escape_outer = sc.state;
                    escape_digits = match sc.ch_next {
                        120 => 3,
                        117 => 5,
                        _ => 1,
                    };
                    escape_brace = false;
                    sc.set_state(ESCAPE);
                    sc.forward(1);
                    if sc.matches(b"u{") {
                        escape_brace = true;
                        escape_digits = 9;
                        sc.forward(1);
                    }
                } else if (sc.ch == 39 && sc.state == CHARACTER)
                    || (sc.ch == 34 && matches!(sc.state, STRING | IDENTIFIER_STRING))
                {
                    sc.forward_set_state(DEFAULT);
                }
            }
            STRING_EOL | COMMENT | DOC_COMMENT | TOP_COMMENT if sc.at_line_start => {
                sc.set_state(DEFAULT)
            }
            ESCAPE => {
                escape_digits -= 1;
                if escape_digits <= 0 || !hex(sc.ch) {
                    if escape_brace && sc.ch == 125 {
                        sc.forward(1);
                    }
                    sc.set_state(escape_outer);
                    continue;
                }
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.matches(b"//") {
                if visible_chars == 0 {
                    line_state = 1;
                }
                sc.set_state(COMMENT);
                sc.forward(2);
                if sc.ch == 33 {
                    sc.change_state(TOP_COMMENT);
                } else if sc.ch == 47 && sc.ch_next != 47 {
                    sc.change_state(DOC_COMMENT);
                }
            } else if sc.matches(b"\\\\") {
                line_state = 2;
                sc.set_state(MULTISTRING);
            } else if sc.ch == 34 {
                sc.set_state(STRING);
            } else if sc.ch == 39 {
                sc.set_state(CHARACTER);
            } else if decimal(sc.ch) || (sc.ch == 46 && decimal(sc.ch_next)) {
                sc.set_state(NUMBER);
            } else if (sc.ch == 64 && identifier_start(sc.ch_next)) || identifier_start(sc.ch) {
                sc.set_state(if sc.ch == 64 { BUILTIN } else { IDENTIFIER });
            } else if sc.ch == 64 && sc.ch_next == 34 {
                sc.set_state(IDENTIFIER_STRING);
                sc.forward(1);
            } else if (33..=126).contains(&sc.ch) {
                sc.set_state(OPERATOR);
            }
        }
        if visible_chars == 0 && !space(sc.ch) {
            visible_chars += 1;
        }
        if sc.at_line_end {
            source.set_line_state(sc.current_line, line_state);
            line_state = 0;
            keyword_type = DEFAULT;
            visible_chars = 0;
        }
        sc.forward(1);
    }
    sc.complete();
}

unsafe fn notex_zig_fold(
    accessor: *mut c_void,
    mut start: usize,
    length: usize,
    enabled: bool,
) {
    if !enabled {
        return;
    }
    let source = Source(accessor);
    let end = start + length;
    let mut line = source.line(start as isize);
    while line > 0 {
        line -= 1;
        start = source.line_start(line) as usize;
        let style = if start > 0 {
            source.style(start as isize)
        } else {
            DEFAULT
        };
        if !matches!(style, MULTISTRING | COMMENT | DOC_COMMENT | TOP_COMMENT) {
            break;
        }
    }
    let mut previous_state = 0;
    let mut current_level = FOLD_BASE;
    if line > 0 {
        current_level = source.level(line - 1) >> 16;
        previous_state = source.line_state(line - 1);
    }
    let mut next_level = current_level;
    let mut current_state = source.line_state(line);
    let mut next_start = (source.line_start(line + 1) as usize).min(end);
    while start < end {
        if source.style(start as isize) == OPERATOR {
            match source.byte(start as isize, 0) {
                b'{' | b'[' | b'(' => next_level += 1,
                b'}' | b']' | b')' => next_level -= 1,
                _ => {}
            }
        }
        start += 1;
        if start == next_start {
            let next_state = source.line_state(line + 1);
            next_level = next_level.max(FOLD_BASE);
            if current_state & 1 != 0 {
                next_level += (next_state & 1) - (previous_state & 1);
            } else if current_state & 2 != 0 {
                next_level += ((next_state >> 1) & 1) - ((previous_state >> 1) & 1);
            }
            let mut level = current_level | (next_level << 16);
            if current_level < next_level {
                level |= FOLD_HEADER;
            }
            source.set_level(line, level);
            line += 1;
            next_start = (source.line_start(line + 1) as usize).min(end);
            current_level = next_level;
            previous_state = current_state;
            current_state = next_state;
        }
    }
}

// Lexilla's `LexerZig` (options, keyword lists and metadata), formerly the
// generated native adapter.
use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule, valid_range, words_pointer},
    option_set::OptionSet,
    word_list::WordList,
};
use std::ffi::c_char;

#[derive(Default)]
struct OptionsZig {
    fold: bool,
}

static WORD_LISTS: &[&std::ffi::CStr] = &[c"Primary keywords", c"Secondary keywords", c"Tertiary keywords", c"Global type definitions"];

fn option_set() -> OptionSet<OptionsZig> {
    let mut set = OptionSet::<OptionsZig>::new();
    set.define_bool("fold", |options| &mut options.fold, "");
    set.define_word_list_sets(WORD_LISTS);
    set
}

static CLASSES: &[LexicalClass] = &[
    LexicalClass { value: 0, name: c"SCE_ZIG_DEFAULT", tags: c"default", description: c"White space" },
    LexicalClass { value: 1, name: c"SCE_ZIG_COMMENTLINE", tags: c"comment line", description: c"Comment: //" },
    LexicalClass { value: 2, name: c"SCE_ZIG_COMMENTLINEDOC", tags: c"comment line documentation", description: c"Comment: ///" },
    LexicalClass { value: 3, name: c"SCE_ZIG_COMMENTLINETOP", tags: c"comment line documentation", description: c"Comment: //!" },
    LexicalClass { value: 4, name: c"SCE_ZIG_NUMBER", tags: c"literal numeric", description: c"Number" },
    LexicalClass { value: 5, name: c"SCE_ZIG_OPERATOR", tags: c"operator", description: c"Operator" },
    LexicalClass { value: 6, name: c"SCE_ZIG_CHARACTER", tags: c"literal string character", description: c"Single quoted string" },
    LexicalClass { value: 7, name: c"SCE_ZIG_STRING", tags: c"literal string", description: c"Double quoted string" },
    LexicalClass { value: 8, name: c"SCE_ZIG_MULTISTRING", tags: c"literal string multiline", description: c"Multiline string introduced by two backslashes" },
    LexicalClass { value: 9, name: c"SCE_ZIG_ESCAPECHAR", tags: c"literal string escapesequence", description: c"Escape sequence" },
    LexicalClass { value: 10, name: c"SCE_ZIG_IDENTIFIER", tags: c"identifier", description: c"Identifier" },
    LexicalClass { value: 11, name: c"SCE_ZIG_FUNCTION", tags: c"identifier", description: c"Function definition" },
    LexicalClass { value: 12, name: c"SCE_ZIG_BUILTIN_FUNCTION", tags: c"identifier", description: c"Builtin function" },
    LexicalClass { value: 13, name: c"SCE_ZIG_KW_PRIMARY", tags: c"keyword", description: c"Primary keywords" },
    LexicalClass { value: 14, name: c"SCE_ZIG_KW_SECONDARY", tags: c"identifier", description: c"Secondary keywords" },
    LexicalClass { value: 15, name: c"SCE_ZIG_KW_TERTIARY", tags: c"identifier", description: c"Tertiary keywords" },
    LexicalClass { value: 16, name: c"SCE_ZIG_KW_TYPE", tags: c"identifier", description: c"Global types" },
    LexicalClass { value: 17, name: c"SCE_ZIG_IDENTIFIER_STRING", tags: c"identifier", description: c"Identifier using @\"\" syntax" },
    LexicalClass { value: 18, name: c"SCE_ZIG_STRINGEOL", tags: c"error literal string", description: c"End of line where string is not closed" },
];

struct LexerZig {
    keywords: [WordList; 4],
    options: OptionsZig,
    option_set: OptionSet<OptionsZig>,
}

impl Lexer for LexerZig {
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
    fn lex(&mut self, start: usize, length: Position, init: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if !valid_range(start, length, accessor.length()) {
            return;
        }
        let words: [&WordList; 4] = std::array::from_fn(|n| &self.keywords[n]);
        unsafe { notex_zig_lex(support::Source::of(&mut accessor).0, words_pointer(&words), start, length as usize, init) }
    }
    fn fold(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if valid_range(start, length, accessor.length()) {
            unsafe { notex_zig_fold(support::Source::of(&mut accessor).0, start, length as usize, self.options.fold) }
        }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"zig".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        139 // SCLEX_ZIG
    }
}

unsafe extern "C" fn factory() -> *mut std::ffi::c_void {
    into_raw(Box::new(LexerZig { keywords: std::array::from_fn(|_| WordList::default()), options: OptionsZig::default(), option_set: option_set() }))
}

pub static MODULE: LexerModule = LexerModule {
    language: 139, // SCLEX_ZIG
    name: c"zig",
    create: Create::Factory(factory),
    word_list_descriptions: Some(&[c"Primary keywords", c"Secondary keywords", c"Tertiary keywords", c"Global type definitions"]),
};
