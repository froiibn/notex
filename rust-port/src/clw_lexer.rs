//! Clarion case-sensitive/insensitive lexer ported from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const LABEL: i32 = 1;
const COMMENT: i32 = 2;
const STRING: i32 = 3;
const INTEGER: i32 = 5;
const REAL: i32 = 6;
const PICTURE: i32 = 7;
const KEYWORD: i32 = 8;
const DIRECTIVE: i32 = 9;
const EQUATE: i32 = 14;
const ERROR: i32 = 15;
const DEPRECATED: i32 = 16;
fn alpha(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphabetic()
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn alnum(ch: i32) -> bool {
    alpha(ch) || digit(ch)
}
fn label(ch: i32) -> bool {
    alnum(ch) || matches!(ch, 95 | 58)
}
fn space(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}
fn current(sc: &Context, sensitive: bool) -> Vec<u8> {
    let mut word = sc.current(512, false);
    if !sensitive {
        word.make_ascii_uppercase();
    }
    word
}
fn chars(ch: i32, values: &[u8], sensitive: bool) -> bool {
    ch == 0
        || (0..128).contains(&ch)
            && values.contains(
                &(if sensitive {
                    ch as u8
                } else {
                    (ch as u8).to_ascii_uppercase()
                }),
            )
}
fn next_word(s: Source, start: usize, end: usize) -> Vec<u8> {
    (start..end)
        .map(|p| s.byte(p as isize, 32))
        .take_while(|&ch| ch != 10)
        .filter(|ch| ch.is_ascii_alphabetic())
        .map(|ch| ch.to_ascii_uppercase())
        .collect()
}
unsafe fn notex_clw_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
    sensitive: bool,
) {
    let s = Source(raw);
    let mut depth = 0;
    let mut column = false;
    let mut sc = Context::new(s, start, length, init);
    while sc.more {
        match sc.state {
            LABEL => {
                if !label(sc.ch) {
                    if sc.ch == 46 {
                        column = false;
                        sc.set_state(DEFAULT);
                        sc.forward(1);
                        sc.set_state(LABEL);
                    } else {
                        let word = current(&sc, sensitive);
                        if column && [b"COMPILE".as_slice(), b"OMIT"].contains(&word.as_slice()) {
                            sc.change_state(DIRECTIVE);
                        } else if column && keyword(words, 7, &word) {
                            sc.change_state(ERROR);
                        } else if column && keyword(words, 8, &word) {
                            let next = next_word(s, sc.current_pos, start + length);
                            if [b"PROCEDURE".as_slice(), b"FUNCTION"].contains(&next.as_slice()) {
                                sc.change_state(ERROR);
                            }
                        } else if keyword(words, 1, &word) {
                            sc.change_state(DIRECTIVE);
                        }
                        sc.set_state(DEFAULT);
                    }
                }
            }
            KEYWORD => {
                if sc.ch == 58 {
                    sc.forward(1);
                    let word = current(&sc, sensitive);
                    if keyword(words, 6, &word) {
                        sc.change_state(EQUATE);
                    }
                } else if !label(sc.ch) {
                    let word = current(&sc, sensitive);
                    let mut state = DEFAULT;
                    for (slot, style) in [
                        (0, KEYWORD),
                        (1, DIRECTIVE),
                        (2, 10),
                        (3, 11),
                        (4, 12),
                        (5, 13),
                        (6, EQUATE),
                    ] {
                        if keyword(words, slot, &word) {
                            state = style;
                            break;
                        }
                    }
                    if state == DEFAULT
                        && [b"BOF".as_slice(), b"EOF", b"FUNCTION", b"POINTER", b"SHARE"]
                            .contains(&word.as_slice())
                    {
                        state = DEPRECATED;
                    }
                    sc.change_state(state);
                    sc.set_state(DEFAULT);
                }
            }
            STRING => {
                if sc.ch == 39 {
                    sc.set_state(DEFAULT);
                    sc.forward(1);
                }
                if sc.ch_next == 39 {
                    sc.forward_set_state(DEFAULT);
                    sc.forward(1);
                }
            }
            PICTURE => {
                if sc.ch == 40 {
                    depth += 1;
                } else if sc.ch == 41 {
                    if depth == 0 {
                        sc.set_state(DEFAULT);
                    } else {
                        depth -= 1;
                    }
                }
            }
            EQUATE => {
                if !alnum(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            INTEGER
                if !(digit(sc.ch)
                    || chars(sc.ch, b"ABCDEF", sensitive)
                    || sc.ch == 46
                    || chars(sc.ch, b"BOH", sensitive))
                => {
                    let state = if sc.current(512, false).contains(&b'.') {
                        REAL
                    } else {
                        INTEGER
                    };
                    sc.change_state(state);
                    sc.set_state(DEFAULT);
                }
            _ => {}
        }
        if sc.at_line_start {
            column = false;
            if alpha(sc.ch) || sc.ch == 95 {
                column = true;
                sc.set_state(LABEL);
            } else if space(sc.ch) {
                sc.set_state(DEFAULT);
            } else if matches!(sc.ch, 33 | 42) {
                sc.set_state(COMMENT);
            } else if sc.ch == 63 {
                sc.change_state(DIRECTIVE);
                sc.forward(1);
                sc.set_state(DEFAULT);
            } else {
                sc.set_state(ERROR);
            }
        } else if sc.at_line_end {
            sc.set_state(DEFAULT);
        } else if sc.state == DEFAULT {
            if alpha(sc.ch) {
                sc.set_state(KEYWORD);
            } else if digit(sc.ch) {
                sc.set_state(INTEGER);
            } else if matches!(sc.ch, 33 | 124) {
                sc.set_state(COMMENT);
            } else if sc.ch == 39 {
                if sc.ch_next == 39 {
                    sc.forward_set_state(DEFAULT);
                } else {
                    sc.forward_set_state(STRING);
                }
            } else if sc.ch == 64 && chars(sc.ch_next, b"DEKNPST", sensitive) {
                sc.set_state(PICTURE);
            }
        }
        sc.forward(1);
    }
    sc.complete();
}
fn word(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'_')
}
fn fold_word(current: i32, word: &[u8]) -> i32 {
    if [
        b"MAP".as_slice(),
        b"ACCEPT",
        b"BEGIN",
        b"CASE",
        b"EXECUTE",
        b"IF",
        b"ITEMIZE",
        b"INTERFACE",
        b"JOIN",
        b"LOOP",
        b"MODULE",
        b"RECORD",
        b"APPLICATION",
        b"CLASS",
        b"DETAIL",
        b"FILE",
        b"FOOTER",
        b"FORM",
        b"GROUP",
        b"HEADER",
        b"MENU",
        b"MENUBAR",
        b"OLE",
        b"OPTION",
        b"QUEUE",
        b"REPORT",
        b"SHEET",
        b"TAB",
        b"TOOLBAR",
        b"VIEW",
        b"WINDOW",
    ]
    .contains(&word)
    {
        current + 1
    } else if [b"END".as_slice(), b"UNTIL", b"WHILE"].contains(&word) {
        current - 1
    } else {
        current
    }
}
unsafe fn notex_clw_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let s = Source(raw);
    let mut line = s.line(start as isize);
    let mut previous = s.level(line) & 0xfff;
    let mut current = previous;
    let mut ch_next = s.byte(start as isize, 32);
    let mut style = init;
    let mut style_next = s.style(start as isize);
    let mut visible = 0;
    let mut token_start = 0;
    for p in start..start + length {
        let ch = ch_next;
        ch_next = s.byte(p as isize + 1, 32);
        let prev = style;
        style = style_next;
        style_next = s.style(p as isize + 1);
        let eol = (ch == 13 && ch_next != 10) || ch == 10;
        if prev == DEFAULT && matches!(style, KEYWORD | 12) {
            token_start = p;
        }
        if matches!(prev, KEYWORD | 12) && word(ch) && !word(ch_next) {
            let mut token = s.range(token_start, p + 1, 100, false);
            token.make_ascii_uppercase();
            current = fold_word(current, &token);
        }
        if eol {
            let lev = previous
                | if current > previous && visible > 0 {
                    0x2000
                } else {
                    0
                };
            if lev != s.level(line) {
                s.set_level(line, lev);
            }
            line += 1;
            previous = current;
            visible = 0;
        }
        if !space(ch as i32) {
            visible += 1;
        }
    }
    s.set_level(line, previous | (s.level(line) & !0xfff));
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_clw(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_clw_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init, true) }
    }
}

fn lexilla_lex_clw_nocase(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_clw_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init, false) }
    }
}

fn lexilla_fold_clw(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_clw_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 45, // SCLEX_CLW
    name: c"clarion",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_clw, folder: Some(lexilla_fold_clw), classes: &[] },
    word_list_descriptions: Some(&[c"Clarion Keywords", c"Compiler Directives", c"Built-in Procedures and Functions", c"Runtime Expressions", c"Structure and Data Types", c"Attributes", c"Standard Equates", c"Reserved Words (Labels)", c"Reserved Words (Procedure Labels)"]),
};

pub static MODULE_NOCASE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 46, // SCLEX_CLWNOCASE
    name: c"clarionnocase",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_clw_nocase, folder: Some(lexilla_fold_clw), classes: &[] },
    word_list_descriptions: Some(&[c"Clarion Keywords", c"Compiler Directives", c"Built-in Procedures and Functions", c"Runtime Expressions", c"Structure and Data Types", c"Attributes", c"Standard Equates", c"Reserved Words (Labels)", c"Reserved Words (Procedure Labels)"]),
};
