//! Progress ABL scanner and folding ported from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword_abbreviated, keyword_empty};
const DEFAULT: i32 = 0;
const NUMBER: i32 = 1;
const WORD: i32 = 2;
const STRING: i32 = 3;
const CHARACTER: i32 = 4;
const PRE: i32 = 5;
const OP: i32 = 6;
const IDENT: i32 = 7;
const BLOCK: i32 = 8;
const END: i32 = 9;
const COMMENT: i32 = 10;
const TASK: i32 = 11;
const LINE: i32 = 12;
const ANNOTATION: i32 = 13;
const TYPED: i32 = 14;
const COMPOUND: i32 = 30;
fn alpha(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphabetic()
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn alnum(ch: i32) -> bool {
    alpha(ch) || digit(ch)
}
fn word(ch: i32) -> bool {
    alnum(ch) || ch == 95 || ch >= 128
}
fn start_word(ch: i32) -> bool {
    alpha(ch) || ch == 95 || ch >= 128
}
fn class(ch: i32) -> bool {
    alnum(ch) || (0..128).contains(&ch) && b"#$%_-".contains(&(ch as u8)) || ch >= 128
}
fn space(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}
fn abbrev(words: *const c_void, slot: usize, token: &[u8]) -> bool {
    keyword_abbreviated(words, slot, token, b'(')
}
fn task(s: Source, words: *const c_void, sc: &mut Context) {
    if (support::operator(sc.ch_prev) || space(sc.ch_prev)) && !keyword_empty(words, 3) {
        let token: Vec<_> = (0..50)
            .map(|n| s.byte(sc.current_pos as isize + n, 32))
            .take_while(|&ch| !space(ch as i8 as i32) && !support::operator(ch as i8 as i32))
            .collect();
        if abbrev(words, 3, &token) {
            sc.set_state(TASK);
        }
    }
}
unsafe fn notex_progress_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let s = Source(raw);
    let mut visible = 0;
    let mut before_task = DEFAULT;
    let mut continuation = false;
    let mut nesting = 0;
    let mut sentence = true;
    let mut changed = false;
    let mut line = s.line(start as isize);
    if init == PRE && line > 0 {
        let eol = s.line_end(line - 1);
        if eol > 0 {
            continuation = s.byte(eol - 1, 32) == b'~';
        }
    }
    if init == COMMENT && line > 0 {
        nesting = s.line_state(line - 1);
    }
    if start > 0 && matches!(init, DEFAULT | IDENT) {
        let mut back = start as isize;
        while back >= 0 {
            let ch = s.byte(back, 32) as i8 as i32;
            s.flush();
            let style = s.style(back);
            let prev = s.byte(back - 1, 32) as i8 as i32;
            if !matches!(style, COMMENT | LINE | CHARACTER | STRING) {
                let previous = s.range((back - 4).max(0) as usize, back as usize, 5, false);
                if (matches!(prev, 46 | 58 | 125) || previous == b"else" || previous == b"then")
                    && (space(ch) || (ch == 47 && s.byte(back + 1, 32) == b'*'))
                {
                    sentence = true;
                    break;
                } else if space(prev) && ch == 123 {
                    sentence = false;
                    break;
                }
            }
            back -= 1;
        }
    }
    let mut sc = Context::new(s, start, length, init);
    let mut next_eol = s.line_end(line);
    while sc.more {
        if sc.at_line_start {
            visible = 0;
        }
        if sc.at_line_end {
            s.set_line_state(line, if sc.state == COMMENT { nesting } else { 0 });
            line += 1;
            next_eol = s.line_end(line);
        }
        if sc.ch == 126 && sc.current_pos as isize + 1 >= next_eol {
            line += 1;
            next_eol = s.line_end(line);
            sc.forward(1);
            if sc.ch == 13 && sc.ch_next == 10 {
                sc.forward(1);
            }
            continuation = true;
            sc.forward(1);
            continue;
        }
        let was_eol = sc.at_line_end;
        match sc.state {
            OP => sc.set_state(DEFAULT),
            NUMBER => {
                if !(word(sc.ch)
                    || (matches!(sc.ch, 43 | 45) && matches!(sc.ch_prev, 101 | 69 | 112 | 80)))
                {
                    sc.set_state(DEFAULT);
                }
            }
            IDENT => {
                if sc.at_line_start || sc.at_line_end || (!word(sc.ch) && sc.ch != 45) {
                    let token = sc.current(1000, true);
                    let last_end = token.starts_with(b"end")
                        && !token
                            .get(3)
                            .is_some_and(|&ch| alnum(ch as i32) || ch == b'-');
                    if sc.ch == 46 && word(sc.ch_next) {
                        sc.forward(1);
                        sc.change_state(COMPOUND);
                    } else {
                        if (sentence && abbrev(words, 1, &token))
                            || (!last_end && abbrev(words, 2, &token))
                        {
                            sc.change_state(BLOCK);
                            sentence = false;
                        } else if abbrev(words, 0, &token) {
                            if last_end
                                || (token.starts_with(b"forward")
                                    && !token.get(7).is_some_and(|&ch| alnum(ch as i32)))
                            {
                                sc.change_state(END);
                                sentence = false;
                            } else if token.starts_with(b"else") || token.starts_with(b"then") {
                                sc.change_state(WORD);
                                sentence = true;
                            } else {
                                sc.change_state(WORD);
                                sentence = false;
                            }
                        }
                        sc.set_state(DEFAULT);
                    }
                }
            }
            COMPOUND => {
                if sc.ch != 46 && sc.ch != 45 && !(sc.ch == 42 && sc.ch_prev == 46) && !word(sc.ch)
                {
                    sc.change_state(IDENT);
                    sc.set_state(DEFAULT);
                    sentence = false;
                }
            }
            PRE => {
                if sc.at_line_start && !continuation {
                    sc.set_state(DEFAULT);
                    changed = true;
                    sentence = true;
                }
            }
            LINE => {
                if sc.at_line_start && !continuation {
                    sc.set_state(DEFAULT);
                    sentence = true;
                } else {
                    before_task = LINE;
                    task(s, words, &mut sc);
                }
            }
            TASK | COMMENT => {
                if sc.state == TASK && (support::operator(sc.ch) || space(sc.ch)) {
                    sc.set_state(before_task);
                    before_task = DEFAULT;
                }
                if sc.matches(b"*/") {
                    sc.forward(1);
                    nesting -= 1;
                    if nesting == 0 {
                        sc.forward_set_state(DEFAULT);
                        changed = true;
                    }
                } else if sc.matches(b"/*") {
                    nesting += 1;
                    sc.forward(1);
                }
                if nesting > 0 {
                    before_task = COMMENT;
                    changed = true;
                    task(s, words, &mut sc);
                }
            }
            STRING | CHARACTER => {
                let quote = if sc.state == STRING { 34 } else { 39 };
                if sc.ch == 126 {
                    sc.forward(1);
                } else if sc.ch == quote {
                    sc.forward_set_state(DEFAULT);
                }
            }
            ANNOTATION | TYPED
                if !class(sc.ch) => {
                    sc.set_state(DEFAULT);
                }
            _ => {}
        }
        if sc.at_line_end && !was_eol {
            line += 1;
            next_eol = s.line_end(line);
        }
        if sc.state == DEFAULT {
            if digit(sc.ch) || (sc.ch == 46 && digit(sc.ch_next)) {
                sc.set_state(NUMBER);
                sentence = false;
            } else if !sc.at_line_end && start_word(sc.ch) && sc.ch_prev != 38 {
                sc.set_state(IDENT);
            } else if sc.matches(b"/*") {
                if matches!(sc.ch_prev, 46 | 58 | 125) {
                    sentence = true;
                }
                sc.set_state(COMMENT);
                changed = true;
                nesting += 1;
                sc.forward(1);
            } else if sc.ch == 34 {
                sc.set_state(STRING);
                sentence = false;
            } else if sc.ch == 39 {
                sc.set_state(CHARACTER);
                sentence = false;
            } else if sc.ch == 38 && visible == 0 && sentence {
                sc.set_state(PRE);
                changed = true;
                loop {
                    sc.forward(1);
                    if !matches!(sc.ch, 9 | 32) || !sc.more {
                        break;
                    }
                }
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                }
            } else if sc.matches(b"//") && (space(sc.ch_prev) || sentence) {
                sc.set_state(LINE);
                loop {
                    sc.forward(1);
                    if !matches!(sc.ch, 9 | 32) || !sc.more {
                        break;
                    }
                }
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                }
            } else if sc.ch == 64 {
                sc.set_state(if class(sc.ch_next) && visible == 0 {
                    ANNOTATION
                } else {
                    OP
                });
            } else if sc.ch == 91 {
                sc.set_state(OP);
                if class(sc.ch_next) && visible == 0 {
                    sc.forward(1);
                    sc.set_state(TYPED);
                }
            } else if support::operator(sc.ch) {
                sc.set_state(OP);
                sentence = false;
            } else if matches!(sc.ch_prev, 46 | 58 | 125) && space(sc.ch) {
                sentence = true;
            }
        }
        if !space(sc.ch) {
            visible += 1;
        }
        continuation = false;
        sc.forward(1);
    }
    if changed {
        s.change_lexer_state(start, start + length);
    }
    sc.complete();
}
unsafe fn notex_progress_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
    flags: i32,
) {
    if flags & 1 == 0 {
        return;
    }
    let s = Source(raw);
    let end = start + length;
    let mut visible = 0;
    let mut line = s.line(start as isize);
    let mut current = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next_line = s.line_start(line + 1);
    let mut next = current;
    let mut ch_next = s.byte(start as isize, 32);
    let mut style_next = s.style(start as isize);
    let mut style = init;
    for p in start..end {
        ch_next = ch_next.to_ascii_lowercase();
        let ch = ch_next;
        ch_next = s.byte(p as isize + 1, 32);
        let prev = style;
        style = style_next;
        style_next = s.style(p as isize + 1);
        let eol = p as isize == next_line - 1;
        if flags & 12 == 12 && style == COMMENT {
            if prev != COMMENT {
                next += 1;
            } else if style_next != COMMENT && !eol {
                next -= 1;
            }
        }
        if flags & 2 != 0 {
            if style == BLOCK && !alnum(ch_next as i8 as i32) {
                next += 1;
            } else if style == END && matches!(ch, b'e' | b'f') {
                next -= 1;
            }
        }
        if !space(ch as i8 as i32) {
            visible += 1;
        }
        if eol || p == end - 1 {
            let mut lev = current | (next << 16);
            if visible == 0 && flags & 16 != 0 {
                lev |= 0x1000;
            }
            if current < next {
                lev |= 0x2000;
            }
            if lev != s.level(line) {
                s.set_level(line, lev);
            }
            line += 1;
            next_line = s.line_start(line + 1);
            current = next;
            if eol && p == s.length() - 1 {
                s.set_level(line, (current | (current << 16)) | 0x1000);
            }
            visible = 0;
        }
    }
}

// Lexilla's `LexerABL` (options, keyword lists and metadata), formerly the
// generated native adapter.
use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, into_raw},
    module::{Create, LexerModule, valid_range, words_pointer},
    option_set::OptionSet,
    word_list::WordList,
};
use std::ffi::c_char;

struct OptionsAbl {
    fold: bool,
    fold_syntax_based: bool,
    fold_comment: bool,
    fold_comment_multiline: bool,
    fold_compact: bool,
}

impl Default for OptionsAbl {
    fn default() -> Self {
        Self {
            fold: false,
            fold_syntax_based: true,
            fold_comment: true,
            fold_comment_multiline: true,
            fold_compact: false,
        }
    }
}

static WORD_LISTS: &[&std::ffi::CStr] = &[c"Primary keywords and identifiers", c"Keywords that opens a block, only when used to begin a syntactic line", c"Keywords that opens a block anywhere in a syntactic line", c"Task Marker"];

fn option_set() -> OptionSet<OptionsAbl> {
    let mut set = OptionSet::<OptionsAbl>::new();
    set.define_bool("fold", |options| &mut options.fold, "");
    set.define_bool("fold.abl.syntax.based", |options| &mut options.fold_syntax_based,
        "Set this property to 0 to disable syntax based folding.");
    set.define_bool("fold.comment", |options| &mut options.fold_comment,
        "This option enables folding multi-line comments and explicit fold points when using the ABL lexer. ");
    set.define_bool("fold.abl.comment.multiline", |options| &mut options.fold_comment_multiline,
        "Set this property to 0 to disable folding multi-line comments when fold.comment=1.");
    set.define_bool("fold.compact", |options| &mut options.fold_compact, "");
    set.define_word_list_sets(WORD_LISTS);
    set
}

struct LexerAbl {
    keywords: [WordList; 4],
    options: OptionsAbl,
    option_set: OptionSet<OptionsAbl>,
}

impl Lexer for LexerAbl {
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
        unsafe { notex_progress_lex(support::Source::of(&mut accessor).0, words_pointer(&words), start, length as usize, init) }
    }
    fn fold(&mut self, start: usize, length: Position, init: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if valid_range(start, length, accessor.length()) {
            let options = &self.options;
            let flags = i32::from(options.fold)
                | i32::from(options.fold_syntax_based) << 1
                | i32::from(options.fold_comment) << 2
                | i32::from(options.fold_comment_multiline) << 3
                | i32::from(options.fold_compact) << 4;
            unsafe { notex_progress_fold(support::Source::of(&mut accessor).0, start, length as usize, init, flags) }
        }
    }
    fn get_name(&mut self) -> *const c_char {
        c"abl".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        83 // SCLEX_PROGRESS
    }
}

unsafe extern "C" fn factory() -> *mut std::ffi::c_void {
    into_raw(Box::new(LexerAbl { keywords: std::array::from_fn(|_| WordList::default()), options: OptionsAbl::default(), option_set: option_set() }))
}

pub static MODULE: LexerModule = LexerModule {
    language: 83, // SCLEX_PROGRESS
    name: c"abl",
    create: Create::Factory(factory),
    word_list_descriptions: Some(&[c"Primary keywords and identifiers", c"Keywords that opens a block, only when used to begin a syntactic line", c"Keywords that opens a block anywhere in a syntactic line", c"Task Marker"]),
};
