//! Hollywood lexer and folding ported from Lexilla. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const BLOCK_COMMENT: i32 = 2;
const NUMBER: i32 = 3;
const STRING: i32 = 8;
const BLOCK_STRING: i32 = 9;
const PREPROCESSOR: i32 = 10;
const OPERATOR: i32 = 11;
const IDENTIFIER: i32 = 12;
const CONSTANT: i32 = 13;
const HEX_NUMBER: i32 = 14;
const FOLD_MASK: i32 = 0xfff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
fn classification(ch: i32) -> u8 {
    match ch {
        9 | 10 | 13 | 32 => 1,
        33 | 36 | 46 => 4,
        48..=57 => 28,
        65..=70 | 97..=102 => 84,
        71..=90 | 103..=122 | 95 => 68,
        37..=45 | 47 | 58..=63 | 91..=94 | 96 | 123..=126 => 2,
        _ => 0,
    }
}
fn identifier(ch: i32) -> bool {
    classification(ch) & 4 != 0
}
fn digit(ch: i32) -> bool {
    classification(ch) & 8 != 0
}
fn hex(ch: i32) -> bool {
    classification(ch) & 16 != 0
}
fn space(ch: i32) -> bool {
    classification(ch) & 1 != 0
}

unsafe fn notex_hollywood_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(accessor);
    source.start_at(start);
    let mut sc = Context::new(source, start, length, init);
    let mut in_string = false;
    loop {
        if sc.at_line_start {
            in_string = false;
        }
        if sc.ch == 34 && sc.ch_prev != 92 {
            in_string = !in_string;
        }
        match sc.state {
            IDENTIFIER if !identifier(sc.ch) => {
                let token = sc.current(100, true);
                for slot in 0..4 {
                    if keyword(words, slot, &token) {
                        sc.change_state(4 + slot as i32);
                    }
                }
                sc.set_state(DEFAULT);
            }
            OPERATOR => sc.set_state(DEFAULT),
            PREPROCESSOR | CONSTANT if !identifier(sc.ch) => sc.set_state(DEFAULT),
            NUMBER if !digit(sc.ch) && sc.ch != 46 => sc.set_state(DEFAULT),
            HEX_NUMBER if !hex(sc.ch) => sc.set_state(DEFAULT),
            STRING => {
                if sc.ch == 34 {
                    sc.forward_set_state(DEFAULT);
                }
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                }
            }
            COMMENT if sc.at_line_end => sc.set_state(DEFAULT),
            BLOCK_COMMENT if sc.matches(b"*/") && !in_string => {
                sc.forward(1);
                sc.forward_set_state(DEFAULT);
            }
            BLOCK_STRING if sc.matches(b"]]") && !in_string => {
                sc.forward(1);
                sc.forward_set_state(DEFAULT);
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.ch == 59 {
                sc.set_state(COMMENT);
            } else if sc.matches(b"/*") {
                sc.set_state(BLOCK_COMMENT);
                sc.forward(1);
            } else if sc.matches(b"[[") {
                sc.set_state(BLOCK_STRING);
                sc.forward(1);
            } else if sc.ch == 34 {
                sc.set_state(STRING);
            } else if sc.ch == 36 {
                sc.set_state(HEX_NUMBER);
            } else if sc.matches(b"0x") || sc.matches(b"0X") {
                sc.set_state(HEX_NUMBER);
                sc.forward(1);
            } else if sc.ch == 46 && (48..=57).contains(&sc.ch_next) {
                sc.set_state(NUMBER);
                sc.forward(1);
            } else if digit(sc.ch) {
                sc.set_state(NUMBER);
            } else if sc.ch == 35 {
                sc.set_state(CONSTANT);
            } else if sc.ch == 64 {
                sc.set_state(PREPROCESSOR);
            } else if classification(sc.ch) & 2 != 0 {
                sc.set_state(OPERATOR);
            } else if identifier(sc.ch) {
                sc.set_state(IDENTIFIER);
            }
        }
        if !sc.more {
            break;
        }
        sc.forward(1);
    }
    sc.complete();
}

unsafe fn notex_hollywood_fold(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    enabled: bool,
    compact: bool,
) {
    if !enabled {
        return;
    }
    let source = Source(accessor);
    let mut line = source.line(start as isize);
    let mut previous = source.level(line) & FOLD_MASK;
    let mut level = previous;
    let mut visible = 0;
    let mut done = false;
    let mut token = Vec::new();
    for position in start..start + length {
        let ch = source.byte(position as isize, 0);
        if !done {
            if !token.is_empty() {
                if !identifier(ch as i32) {
                    if token == b"function" {
                        level += 1;
                    } else if token == b"endfunction" {
                        level -= 1;
                    }
                    done = true;
                } else if token.len() < 255 {
                    token.push(ch.to_ascii_lowercase());
                }
            } else if !space(ch as i32) {
                if source.style(position as isize) != BLOCK_COMMENT && identifier(ch as i32) {
                    token.push(ch.to_ascii_lowercase());
                } else {
                    done = true;
                }
            }
        }
        if ch == b'\n' || (ch == b'\r' && source.byte(position as isize + 1, 0) != b'\n') {
            let mut current = previous;
            if visible == 0 && compact {
                current |= FOLD_WHITE;
            }
            if level > previous && visible > 0 {
                current |= FOLD_HEADER;
            }
            if current != source.level(line) {
                source.set_level(line, current);
            }
            line += 1;
            previous = level;
            visible = 0;
            done = false;
            token.clear();
        }
        if !space(ch as i32) {
            visible += 1;
        }
    }
    source.set_level(line, previous | (source.level(line) & !FOLD_MASK));
}

// Lexilla's `LexerHollywood` (options, keyword lists and metadata), formerly
// the generated native adapter.
use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, into_raw},
    module::{Create, LexerModule, valid_range, words_pointer},
    option_set::OptionSet,
    word_list::WordList,
};
use std::ffi::c_char;

#[derive(Default)]
struct OptionsHollywood {
    fold: bool,
    fold_compact: bool,
}

static WORD_LISTS: &[&std::ffi::CStr] = &[c"Hollywood keywords", c"Hollywood standard API functions", c"Hollywood plugin API functions", c"Hollywood plugin methods"];

fn option_set() -> OptionSet<OptionsHollywood> {
    let mut set = OptionSet::<OptionsHollywood>::new();
    set.define_bool("fold", |options| &mut options.fold, "");
    set.define_bool("fold.compact", |options| &mut options.fold_compact, "");
    set.define_word_list_sets(WORD_LISTS);
    set
}

struct LexerHollywood {
    keywords: [WordList; 4],
    options: OptionsHollywood,
    option_set: OptionSet<OptionsHollywood>,
}

impl Lexer for LexerHollywood {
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
    // The original compares with a fresh list before setting; `set` reports the
    // same change.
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
        unsafe { notex_hollywood_lex(support::Source::of(&mut accessor).0, words_pointer(&words), start, length as usize, init) }
    }
    fn fold(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if valid_range(start, length, accessor.length()) {
            unsafe { notex_hollywood_fold(support::Source::of(&mut accessor).0, start, length as usize, self.options.fold, self.options.fold_compact) }
        }
    }
    fn get_name(&mut self) -> *const c_char {
        c"hollywood".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        130 // SCLEX_HOLLYWOOD
    }
}

unsafe extern "C" fn factory() -> *mut std::ffi::c_void {
    into_raw(Box::new(LexerHollywood { keywords: std::array::from_fn(|_| WordList::default()), options: OptionsHollywood::default(), option_set: option_set() }))
}

pub static MODULE: LexerModule = LexerModule {
    language: 130, // SCLEX_HOLLYWOOD
    name: c"hollywood",
    create: Create::Factory(factory),
    word_list_descriptions: Some(&[c"Hollywood keywords", c"Hollywood standard API functions", c"Hollywood plugin API functions", c"Hollywood plugin methods"]),
};
