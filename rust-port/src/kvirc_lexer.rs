//! KVIrc lexer and folding ported from Lexilla. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const BLOCK_COMMENT: i32 = 2;
const STRING: i32 = 3;
const WORD: i32 = 4;
const KEYWORD: i32 = 5;
const FUNCTION_KEYWORD: i32 = 6;
const FUNCTION: i32 = 7;
const VARIABLE: i32 = 8;
const NUMBER: i32 = 9;
const OPERATOR: i32 = 10;
const STRING_FUNCTION: i32 = 11;
const STRING_VARIABLE: i32 = 12;
const FOLD_BASE: i32 = 0x400;
const FOLD_HEADER: i32 = 0x2000;
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn word(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || matches!(ch, 95 | 46 | 58))
}
fn word_start(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || ch == 95)
}

unsafe fn notex_kvirc_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let mut sc = Context::new(Source(accessor), start, length, init);
    while sc.more {
        let mut advance = true;
        match sc.state {
            DEFAULT => {
                if sc.ch == 35 && (sc.at_line_start || !matches!(sc.ch_prev, 40 | 44 | 93)) {
                    sc.set_state(COMMENT);
                } else if sc.matches(b"/*") {
                    sc.set_state(BLOCK_COMMENT);
                } else if sc.ch == 34 {
                    sc.set_state(STRING);
                } else if sc.ch == 36 {
                    sc.set_state(FUNCTION);
                } else if sc.ch == 37 {
                    sc.set_state(VARIABLE);
                } else if digit(sc.ch) {
                    sc.set_state(NUMBER);
                } else if word_start(sc.ch) && word(sc.ch_next) {
                    sc.set_state(WORD);
                    sc.forward(1);
                } else if support::operator(sc.ch) {
                    sc.set_state(OPERATOR);
                }
            }
            COMMENT if matches!(sc.ch, 10 | 13) => sc.set_state(DEFAULT),
            BLOCK_COMMENT if sc.matches(b"*/") => {
                sc.forward(2);
                sc.set_state(DEFAULT);
                advance = false;
            }
            STRING => {
                if sc.ch == 34 {
                    if sc.ch_prev != 92 {
                        sc.forward_set_state(DEFAULT);
                        advance = false;
                    }
                } else if sc.ch == 36 {
                    if sc.ch_prev != 92 {
                        sc.set_state(STRING_FUNCTION);
                    }
                } else if sc.ch == 37 {
                    if sc.ch_prev != 92 {
                        sc.set_state(STRING_VARIABLE);
                    }
                } else if matches!(sc.ch, 10 | 13) && sc.ch_prev != 92 {
                    sc.set_state(DEFAULT);
                }
            }
            FUNCTION | VARIABLE if !word(sc.ch) => {
                sc.set_state(DEFAULT);
                advance = false;
            }
            STRING_FUNCTION | STRING_VARIABLE if !word(sc.ch) => {
                sc.set_state(STRING);
                advance = false;
            }
            NUMBER if !digit(sc.ch) => {
                sc.set_state(DEFAULT);
                advance = false;
            }
            OPERATOR => {
                sc.set_state(DEFAULT);
                advance = false;
            }
            WORD if !word(sc.ch) => {
                let token = sc.current(100, false);
                if keyword(words, 0, &token) {
                    sc.change_state(KEYWORD);
                } else if keyword(words, 1, &token) {
                    sc.change_state(FUNCTION_KEYWORD);
                }
                sc.set_state(DEFAULT);
                advance = false;
            }
            _ => {}
        }
        if advance {
            sc.forward(1);
        }
    }
    sc.complete();
}

unsafe fn notex_kvirc_fold(
    accessor: *mut c_void,
    _: *const c_void,
    start: usize,
    length: usize,
) {
    let source = Source(accessor);
    if source.property("fold", 0) == 0 {
        return;
    }
    let mut line = source.line(start as isize);
    let mut position = source.line_start(line) as usize;
    let mut current = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut next = current;
    while position < start + length {
        let state = source.style(position as isize) & 31;
        let ch = source.byte(position as isize, 0);
        match ch {
            b'{' if !matches!(state, COMMENT | BLOCK_COMMENT) => next += 1,
            b'}' if !matches!(state, COMMENT | BLOCK_COMMENT) => next -= 1,
            b'\r' | b'\n' => {
                let level = current | (next << 16) | if next > current { FOLD_HEADER } else { 0 };
                if level != source.level(line) {
                    source.set_level(line, level);
                }
                line += 1;
                current = next;
                if ch == b'\r' && source.byte(position as isize + 1, 0) == b'\n' {
                    position += 1;
                }
            }
            _ => {}
        }
        position += 1;
    }
    let level = current | (next << 16) | if next > current { FOLD_HEADER } else { 0 };
    if level != source.level(line) {
        source.set_level(line, level);
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_kvirc(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_kvirc_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_kvirc(start: usize, length: isize, _: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_kvirc_fold(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 110, // SCLEX_KVIRC
    name: c"kvirc",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_kvirc, folder: Some(lexilla_fold_kvirc), classes: &[] },
    word_list_descriptions: Some(&[c"primary", c"function_keywords"]),
};
