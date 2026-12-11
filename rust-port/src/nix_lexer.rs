//! Nix lexer and folder ported from Lexilla. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const LINE: i32 = 1;
const COMMENT: i32 = 2;
const STRING: i32 = 3;
const MULTI: i32 = 4;
const ESC: i32 = 5;
const IDENT: i32 = 6;
const OP: i32 = 7;
const INTER: i32 = 8;
const NUMBER: i32 = 9;
const KEY: i32 = 10;
const PATH: i32 = 11;
const EOL: i32 = 16;
fn alpha(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphabetic()
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn ident_start(ch: i32) -> bool {
    alpha(ch) || ch == 95
}
fn ident(ch: i32) -> bool {
    ident_start(ch) || digit(ch) || matches!(ch, 39 | 45)
}
fn space(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}
fn terminator(ch: i32) -> bool {
    space(ch) || matches!(ch, 59 | 44 | 93 | 125 | 41)
}
fn key(s: Source, start: usize) -> bool {
    for i in 0..50 {
        let p = (start + i) as isize;
        let ch = s.byte(p, 0) as i32;
        let next = s.byte(p + 1, 0);
        if ch == 61 {
            return true;
        }
        if !space(ch) || ch == 10 || (ch == 13 && next != 10) || ch == 0 {
            return false;
        }
    }
    false
}
fn path(s: Source, start: usize) -> bool {
    for i in 0..50 {
        let p = (start + i) as isize;
        let ch = s.byte(p, 0) as i32;
        let next = s.byte(p + 1, 0);
        if ch == 47 {
            return true;
        }
        if terminator(ch) || ch == 36 || ch == 10 || (ch == 13 && next != 10) || ch == 0 {
            return false;
        }
    }
    false
}
unsafe fn notex_nix_lex(
    raw: *mut c_void,
    words: *const c_void,
    mut start: usize,
    mut length: usize,
    mut init: i32,
) {
    let s = Source(raw);
    let mut stack: Vec<(i32, i32)> = Vec::new();
    if init == EOL {
        init = DEFAULT;
    }
    if start != 0 {
        let current = s.line(start as isize);
        if current != 0 {
            let mut line = current - 1;
            let mut state = s.line_state(line);
            while state & 1 != 0 && line != 0 {
                line -= 1;
                state = s.line_state(line);
            }
            if state & 1 == 0 {
                line += 1;
            }
            if line != current {
                let end = start + length;
                start = if line == 0 {
                    0
                } else {
                    s.line_start(line) as usize
                };
                length = end - start;
                init = if start == 0 {
                    0
                } else {
                    s.style(start as isize - 1)
                };
            }
        }
    }
    let mut sc = Context::new(s, start, length, init);
    while sc.more {
        match sc.state {
            OP | INTER => sc.set_state(DEFAULT),
            NUMBER => {
                if !(ident(sc.ch)
                    || (matches!(sc.ch, 43 | 45) && matches!(sc.ch_prev, 101 | 69))
                    || (sc.ch == 46 && sc.ch_next != 46))
                {
                    sc.set_state(DEFAULT);
                }
            }
            IDENT => {
                if !ident(sc.ch) {
                    let word = sc.current(64, false);
                    if key(s, sc.current_pos) {
                        sc.change_state(KEY);
                    } else {
                        for slot in 0..4 {
                            if keyword(words, slot, &word) {
                                sc.change_state(12 + slot as i32);
                                break;
                            }
                        }
                    }
                    sc.set_state(DEFAULT);
                }
            }
            LINE | EOL => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                }
            }
            COMMENT => {
                if sc.matches(b"*/") {
                    sc.forward(2);
                    sc.set_state(DEFAULT);
                    continue;
                }
            }
            STRING => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                } else if sc.at_line_end {
                    sc.change_state(EOL);
                } else if sc.ch == 92 && matches!(sc.ch_next, 34 | 92 | 110 | 114 | 116 | 36) {
                    sc.set_state(STRING);
                    sc.change_state(ESC);
                    sc.forward(2);
                    sc.set_state(STRING);
                    continue;
                } else if sc.ch == 34 {
                    sc.forward(1);
                    sc.set_state(DEFAULT);
                    continue;
                } else if sc.matches(b"$$") {
                    sc.forward(1);
                    continue;
                }
            }
            PATH => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                } else if sc.ch == 62 {
                    sc.forward(1);
                    sc.set_state(DEFAULT);
                    continue;
                } else if terminator(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            MULTI => {
                if sc.matches(b"''") {
                    if matches!(s.byte(sc.current_pos as isize + 2, 0), b'$' | b'\'' | b'\\') {
                        sc.set_state(ESC);
                        sc.forward(2);
                        if matches!(sc.ch, 36 | 39) {
                            sc.forward(1);
                        } else if sc.ch == 92 {
                            sc.forward(2);
                        }
                        sc.set_state(MULTI);
                        continue;
                    } else {
                        sc.forward(2);
                        sc.set_state(DEFAULT);
                        continue;
                    }
                } else if sc.matches(b"$$") {
                    sc.forward(1);
                    continue;
                }
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.matches(b"/*") {
                sc.set_state(COMMENT);
                sc.forward(1);
                continue;
            } else if sc.ch == 35 {
                sc.set_state(LINE);
            } else if sc.ch == 34 {
                sc.set_state(STRING);
            } else if sc.matches(b"''") {
                sc.set_state(MULTI);
                sc.forward(1);
                continue;
            } else if digit(sc.ch) || (sc.ch == 46 && digit(sc.ch_next)) {
                sc.set_state(NUMBER);
            } else if sc.ch == 60 || ((ident_start(sc.ch) || matches!(sc.ch, 126 | 46 | 47))
                && path(s, sc.current_pos))
            {
                sc.set_state(PATH);
            } else if ident_start(sc.ch) {
                sc.set_state(IDENT);
            } else if (33..=126).contains(&sc.ch) && sc.ch != 36 {
                sc.set_state(OP);
                if let Some(current) = stack.last_mut() {
                    if sc.ch == 123 {
                        current.1 += 1;
                    } else if sc.ch == 125 {
                        current.1 -= 1;
                        if current.1 == 0 {
                            let state = current.0;
                            sc.change_state(INTER);
                            sc.forward_set_state(state);
                            stack.pop();
                            continue;
                        }
                    }
                }
            }
        }
        if matches!(sc.state, DEFAULT | STRING | MULTI | PATH) && sc.matches(b"${") {
            stack.push((sc.state, 1));
            sc.set_state(INTER);
            sc.forward(1);
        }
        if sc.at_line_end {
            s.set_line_state(sc.current_line, i32::from(!stack.is_empty()));
        }
        sc.forward(1);
    }
    sc.complete();
}
unsafe fn notex_nix_fold(
    raw: *mut c_void,
    mut start: usize,
    length: usize,
    mut init: i32,
    enabled: bool,
) {
    if !enabled {
        return;
    }
    let s = Source(raw);
    let end = start + length;
    let mut line = s.line(start as isize);
    while line > 0 {
        line -= 1;
        start = s.line_start(line) as usize;
        init = if start > 0 {
            s.style(start as isize)
        } else {
            0
        };
        if !matches!(init, COMMENT | MULTI) {
            break;
        }
    }
    let mut current = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next = current;
    let mut next_line = (s.line_start(line + 1) as usize).min(end);
    let mut ch_next = s.byte(start as isize, 32);
    let mut style_next = s.style(start as isize);
    let mut style = init;
    while start < end {
        let ch = ch_next;
        let prev = style;
        style = style_next;
        start += 1;
        ch_next = s.byte(start as isize, 32);
        style_next = s.style(start as isize);
        match style {
            COMMENT => {
                if style != prev {
                    next += 1;
                }
                if style != style_next {
                    next -= 1;
                }
            }
            MULTI => {
                if style != prev && !matches!(prev, ESC | INTER) {
                    next += 1;
                }
                if style != style_next && !matches!(style_next, ESC | INTER) {
                    next -= 1;
                }
            }
            OP | INTER => {
                if matches!(ch, b'{' | b'[' | b'(') {
                    next += 1;
                } else if matches!(ch, b'}' | b']' | b')') {
                    next -= 1;
                }
            }
            _ => {}
        }
        if start == next_line {
            next = next.max(0x400);
            let mut lev = current | (next << 16);
            if current < next {
                lev |= 0x2000;
            }
            s.set_level(line, lev);
            line += 1;
            next_line = (s.line_start(line + 1) as usize).min(end);
            current = next;
        }
    }
}

// Lexilla's `LexerNix` (options, keyword lists and metadata), formerly the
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
struct OptionsNix {
    fold: bool,
}

static WORD_LISTS: &[&std::ffi::CStr] = &[c"Keywords 1", c"Keywords 2", c"Keywords 3", c"Keywords 4"];

fn option_set() -> OptionSet<OptionsNix> {
    let mut set = OptionSet::<OptionsNix>::new();
    set.define_bool("fold", |options| &mut options.fold, "");
    set.define_word_list_sets(WORD_LISTS);
    set
}

static CLASSES: &[LexicalClass] = &[
    LexicalClass { value: 0, name: c"SCE_NIX_DEFAULT", tags: c"default", description: c"White space" },
    LexicalClass { value: 1, name: c"SCE_NIX_COMMENTLINE", tags: c"comment line", description: c"Comment: //" },
    LexicalClass { value: 2, name: c"SCE_NIX_COMMENTBLOCK", tags: c"comment", description: c"Comment: /* */" },
    LexicalClass { value: 3, name: c"SCE_NIX_STRING", tags: c"literal string", description: c"Double quoted string" },
    LexicalClass { value: 4, name: c"SCE_NIX_STRING_MULTILINE", tags: c"literal string multiline", description: c"Single quoted multiline string" },
    LexicalClass { value: 5, name: c"SCE_NIX_ESCAPECHAR", tags: c"literal string escapesequence", description: c"Escape sequence" },
    LexicalClass { value: 6, name: c"SCE_NIX_IDENTIFIER", tags: c"identifier", description: c"Identifier" },
    LexicalClass { value: 7, name: c"SCE_NIX_OPERATOR", tags: c"operator", description: c"Operator" },
    LexicalClass { value: 8, name: c"SCE_NIX_OPERATOR_STRING", tags: c"operator interpolated", description: c"Braces following $ inside string" },
    LexicalClass { value: 9, name: c"SCE_NIX_NUMBER", tags: c"literal numeric", description: c"Number" },
    LexicalClass { value: 10, name: c"SCE_NIX_KEY", tags: c"key", description: c"Keys preceding '='" },
    LexicalClass { value: 11, name: c"SCE_NIX_PATH", tags: c"identifier", description: c"Path literal" },
    LexicalClass { value: 12, name: c"SCE_NIX_KEYWORD1", tags: c"keyword", description: c"Primary keywords" },
    LexicalClass { value: 13, name: c"SCE_NIX_KEYWORD2", tags: c"identifier", description: c"Keywords 2" },
    LexicalClass { value: 14, name: c"SCE_NIX_KEYWORD3", tags: c"identifier", description: c"Keywords 3" },
    LexicalClass { value: 15, name: c"SCE_NIX_KEYWORD4", tags: c"identifier", description: c"Keywords 4" },
    LexicalClass { value: 16, name: c"SCE_NIX_STRINGEOL", tags: c"error literal string", description: c"End of line where string is not closed" },
];

struct LexerNix {
    keywords: [WordList; 4],
    options: OptionsNix,
    option_set: OptionSet<OptionsNix>,
}

impl Lexer for LexerNix {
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
        unsafe { notex_nix_lex(support::Source::of(&mut accessor).0, words_pointer(&words), start, length as usize, init) }
    }
    fn fold(&mut self, start: usize, length: Position, init: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if valid_range(start, length, accessor.length()) {
            unsafe { notex_nix_fold(support::Source::of(&mut accessor).0, start, length as usize, init, self.options.fold) }
        }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"nix".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        140 // SCLEX_NIX
    }
}

unsafe extern "C" fn factory() -> *mut std::ffi::c_void {
    into_raw(Box::new(LexerNix { keywords: std::array::from_fn(|_| WordList::default()), options: OptionsNix::default(), option_set: option_set() }))
}

pub static MODULE: LexerModule = LexerModule {
    language: 140, // SCLEX_NIX
    name: c"nix",
    create: Create::Factory(factory),
    word_list_descriptions: Some(&[c"Keywords 1", c"Keywords 2", c"Keywords 3", c"Keywords 4"]),
};
