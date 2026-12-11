//! PowerBasic lexer and folder ported from Lexilla's LexPB.cxx.
//! Copyright Roland Walter. See ../../lexilla/License.txt.

use std::ffi::c_void;

use crate::lexlib::support;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const KEYWORD: i32 = 3;
const STRING: i32 = 4;
const OPERATOR: i32 = 6;
const IDENTIFIER: i32 = 7;
const CONSTANT: i32 = 13;
const ASM: i32 = 14;
const FOLD_BASE: i32 = 0x400;
const FOLD_HEADER: i32 = 0x2000;

fn word(ch: i32) -> bool {
    (0..0x80).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || matches!(ch, 46 | 95))
}

fn word_start(ch: i32) -> bool {
    (0..0x80).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || ch == 95)
}

fn type_character(ch: i32) -> bool {
    matches!(ch, 37 | 38 | 64 | 33 | 35 | 36 | 63)
}

fn operator(ch: i32) -> bool {
    b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(ch as u8))
}

unsafe fn notex_pb_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(accessor);
    source.start_at(start);
    let mut sc = Context::new(source, start, length, init);
    while sc.more {
        match sc.state {
            OPERATOR => sc.set_state(DEFAULT),
            KEYWORD if !word(sc.ch) && !type_character(sc.ch) => {
                let token = sc.current(100, true);
                if keyword(words, 0, &token) {
                    if token == b"rem" {
                        sc.change_state(COMMENT);
                        if sc.at_line_end {
                            sc.set_state(DEFAULT);
                        }
                    } else if token == b"asm" {
                        sc.change_state(ASM);
                        if sc.at_line_end {
                            sc.set_state(DEFAULT);
                        }
                    } else {
                        sc.set_state(DEFAULT);
                    }
                } else {
                    sc.change_state(IDENTIFIER);
                    sc.set_state(DEFAULT);
                }
            }
            NUMBER | CONSTANT if !word(sc.ch) => sc.set_state(DEFAULT),
            STRING if sc.ch == 34 => sc.forward_set_state(DEFAULT),
            COMMENT | ASM if sc.at_line_end => sc.set_state(DEFAULT),
            _ => {}
        }
        if sc.state == DEFAULT {
            let state = match sc.ch {
                39 => COMMENT,
                34 => STRING,
                38 if matches!(sc.ch_next, 72 | 104 | 66 | 98 | 79 | 111) => NUMBER,
                ch if (48..=57).contains(&ch) || (ch == 46 && (48..=57).contains(&sc.ch_next)) => {
                    NUMBER
                }
                ch if word_start(ch) => KEYWORD,
                37 | 36 => CONSTANT,
                35 => KEYWORD,
                33 => ASM,
                ch if operator(ch) || ch == 92 => OPERATOR,
                _ => DEFAULT,
            };
            if state != DEFAULT {
                sc.set_state(state);
            }
        }
        sc.forward(1);
    }
    sc.complete();
}

fn upper_match(source: Source, position: usize, text: &[u8]) -> bool {
    text.iter().enumerate().all(|(offset, &expected)| {
        let ch = source.byte((position + offset) as isize, 0);
        let ch = if ch > 0x60 { ch.wrapping_sub(0x20) } else { ch };
        ch == expected
    })
}

unsafe fn notex_pb_fold(accessor: *mut c_void, start: usize, length: usize) {
    let source = Source(accessor);
    if source.property("fold", 0) == 0 {
        return;
    }
    let mut line = source.line(start as isize);
    let mut current = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut next = current;
    let mut new_line = true;
    let mut multiline_macro = false;
    let mut comment = false;
    for position in start..start + length {
        let ch = source.byte(position as isize, 0);
        let following = source.byte(position as isize + 1, 0);
        if new_line {
            new_line = false;
            comment = false;
            match ch {
                b'f' | b'F' => {
                    if matches!(following, b'u' | b'U')
                        && upper_match(source, position, b"FUNCTION")
                    {
                        source.set_level(line, (FOLD_BASE << 16) | FOLD_HEADER);
                        next = FOLD_BASE + 1;
                    }
                }
                b's' | b'S' => {
                    if (matches!(following, b'u' | b'U') && upper_match(source, position, b"SUB"))
                        || (matches!(following, b't' | b'T')
                            && (upper_match(source, position, b"STATIC FUNCTION")
                                || upper_match(source, position, b"STATIC SUB")))
                    {
                        source.set_level(line, (FOLD_BASE << 16) | FOLD_HEADER);
                        next = FOLD_BASE + 1;
                    }
                }
                b'c' | b'C' => {
                    if matches!(following, b'a' | b'A')
                        && upper_match(source, position, b"CALLBACK FUNCTION")
                    {
                        source.set_level(line, (FOLD_BASE << 16) | FOLD_HEADER);
                        next = FOLD_BASE + 1;
                    }
                }
                b'm' | b'M' => {
                    if matches!(following, b'a' | b'A') && upper_match(source, position, b"MACRO") {
                        multiline_macro = true;
                    }
                }
                _ => source.set_level(line, current | (next << 16)),
            }
        }
        match ch {
            b'=' if !comment => multiline_macro = false,
            b'\'' => comment = true,
            b'\n' => {
                if multiline_macro {
                    multiline_macro = false;
                    source.set_level(line, (FOLD_BASE << 16) | FOLD_HEADER);
                    next = FOLD_BASE + 1;
                }
                line += 1;
                current = next;
                new_line = true;
            }
            b'\r' if following != b'\n' => {
                line += 1;
                current = next;
                new_line = true;
            }
            _ => {}
        }
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_pb(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_pb_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_pb(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_pb_fold(support::Source::of(styler).0, start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 51, // SCLEX_POWERBASIC
    name: c"powerbasic",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_pb, folder: Some(lexilla_fold_pb), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords"]),
};
