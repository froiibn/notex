//! MagikSF lexer and folding ported from Lexilla. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const STRING: i32 = 2;
const CHARACTER: i32 = 3;
const IDENTIFIER: i32 = 5;
const OPERATOR: i32 = 6;
const FLOW: i32 = 7;
const CONTAINER: i32 = 8;
const BRACKET: i32 = 9;
const BRACE: i32 = 10;
const SQUARE: i32 = 11;
const UNKNOWN: i32 = 12;
const KEYWORD: i32 = 13;
const PRAGMA: i32 = 14;
const SYMBOL: i32 = 15;
const HYPER_COMMENT: i32 = 16;
const FOLD_MASK: i32 = 0xfff;
const FOLD_HEADER: i32 = 0x2000;

fn alpha_core(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch) || matches!(ch, 33 | 63)
}
fn alpha(ch: i32) -> bool {
    alpha_core(ch) || ch == 95
}
fn alnum(ch: i32) -> bool {
    alpha(ch) || (48..=57).contains(&ch)
}
fn scan_word(source: Source, start: usize) -> Vec<u8> {
    (0..50)
        .map(|offset| {
            source
                .byte((start + offset) as isize, b' ')
                .to_ascii_lowercase()
        })
        .take_while(|&ch| alpha(ch as i32))
        .collect()
}

unsafe fn notex_magik_lex(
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
        loop {
            // Native goto-repeat can revisit a request-boundary character forever.
            // Stop when the requested styling span is exhausted.
            if !sc.more {
                break;
            }
            if sc.ch == 35 {
                sc.set_state(if sc.ch_next == 35 {
                    HYPER_COMMENT
                } else {
                    COMMENT
                });
                while sc.more && !sc.at_line_end {
                    sc.forward(1);
                }
                sc.set_state(DEFAULT);
                continue;
            }
            if sc.ch == 34 {
                sc.set_state(STRING);
                if sc.more {
                    sc.forward(1);
                    while sc.more && sc.ch != 34 {
                        sc.forward(1);
                    }
                }
                sc.forward_set_state(DEFAULT);
                continue;
            }
            if sc.state == DEFAULT {
                if sc.ch == 95 && (sc.current_pos == 0 || !alnum(sc.ch_prev)) {
                    let token = scan_word(source, sc.current_pos + 1);
                    let state = if keyword(words, 1, &token) {
                        PRAGMA
                    } else if keyword(words, 0, &token) {
                        KEYWORD
                    } else if keyword(words, 2, &token) {
                        CONTAINER
                    } else if keyword(words, 3, &token) {
                        FLOW
                    } else {
                        UNKNOWN
                    };
                    sc.set_state(state);
                } else if sc.ch == 58 && !alnum(sc.ch_prev) {
                    sc.set_state(SYMBOL);
                    let mut first = true;
                    sc.forward(1);
                    while sc.more {
                        if (first && (alpha(sc.ch) || sc.ch == 58))
                            || (!first && (alnum(sc.ch) || sc.ch == 58))
                        {
                        } else if sc.ch == 124 {
                            sc.forward(1);
                            while sc.more && sc.ch != 124 {
                                sc.forward(1);
                            }
                        } else {
                            break;
                        }
                        first = false;
                        sc.forward(1);
                    }
                    sc.set_state(DEFAULT);
                    continue;
                } else if sc.ch == 64 {
                    sc.set_state(IDENTIFIER);
                    let mut first = true;
                    sc.forward(1);
                    while sc.more {
                        if first && alpha_core(sc.ch) {
                            first = false;
                        } else if !first && alpha(sc.ch) {
                        } else {
                            break;
                        }
                        sc.forward(1);
                    }
                    sc.set_state(DEFAULT);
                    continue;
                } else if sc.ch == 37 {
                    sc.set_state(CHARACTER);
                    sc.forward(1);
                    let token = scan_word(source, sc.current_pos);
                    if keyword(words, 4, &token) {
                        sc.forward(token.len() as isize);
                    } else {
                        sc.forward(1);
                    }
                    sc.set_state(DEFAULT);
                    continue;
                } else {
                    let state = match sc.ch {
                        62 | 60 | 46 | 44 | 43 | 45 | 47 | 42 | 126 | 36 | 61 => OPERATOR,
                        40 | 41 => BRACE,
                        123 | 125 => BRACKET,
                        91 | 93 => SQUARE,
                        _ => DEFAULT,
                    };
                    if state != DEFAULT {
                        sc.set_state(state);
                    }
                }
            } else if matches!(sc.state, OPERATOR | BRACE | BRACKET | SQUARE)
                || (matches!(sc.state, PRAGMA | KEYWORD | CONTAINER | FLOW | UNKNOWN)
                    && !alpha(sc.ch))
            {
                sc.set_state(DEFAULT);
                continue;
            }
            break;
        }
        sc.forward(1);
    }
    sc.complete();
}

unsafe fn notex_magik_fold(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
) {
    let source = Source(accessor);
    let compact = source.property("fold.compact", 0) != 0;
    let mut line = source.line(start as isize);
    let mut level = source.level(line) & FOLD_MASK;
    let mut flags = source.level(line) & !FOLD_MASK;
    for position in start..start + length {
        let style = source.style(position as isize);
        let ch = source.byte(position as isize, b' ');
        let previous_line = source.line(position as isize - 1);
        line = source.line(position as isize);
        if previous_line < line {
            source.set_level(line, (level | flags) & !FOLD_HEADER);
            flags = source.level(line) & !FOLD_MASK;
        }
        if matches!(style, CONTAINER | FLOW) && ch == b'_' {
            let token = scan_word(source, position + 1);
            let change = if token.len() > 3 && token.starts_with(b"end") {
                if keyword(words, 5, &token[3..]) {
                    -1
                } else {
                    0
                }
            } else if keyword(words, 5, &token) {
                1
            } else {
                0
            };
            if change > 0 {
                source.set_level(line, source.level(line) | FOLD_HEADER);
                level += 1;
            } else if change < 0 {
                source.set_level(line, source.level(line));
                level -= 1;
            }
        }
        if compact && matches!(style, BRACE | BRACKET | SQUARE) {
            if matches!(ch, b'{' | b'[' | b'(') {
                source.set_level(line, source.level(line) | FOLD_HEADER);
                level += 1;
            } else if matches!(ch, b'}' | b']' | b')') {
                source.set_level(line, source.level(line));
                level -= 1;
            }
        }
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_magik(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_magik_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_magik(start: usize, length: isize, _: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_magik_fold(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 87, // SCLEX_MAGIK
    name: c"magiksf",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_magik, folder: Some(lexilla_fold_magik), classes: &[] },
    word_list_descriptions: Some(&[c"Accessors (local, global, self, super, thisthread)", c"Pragmatic (pragma, private)", c"Containers (method, block, proc)", c"Flow (if, then, elif, else)", c"Characters (space, tab, newline, return)", c"Fold Containers (method, proc, block, if, loop)"]),
};
