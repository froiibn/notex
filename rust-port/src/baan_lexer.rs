//! Baan lexer and all configured folding modes ported from Lexilla.
use std::ffi::c_void;
use crate::lexer_support as support;
use support::{Context, Source, keyword, keyword_abridged};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const DOC: i32 = 2;
const NUMBER: i32 = 3;
const WORD: i32 = 4;
const STRING: i32 = 5;
const PRE: i32 = 6;
const OP: i32 = 7;
const IDENT: i32 = 8;
const EOL: i32 = 9;
const SUB: i32 = 12;
const MAIN: i32 = 13;
fn alpha(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphabetic()
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn space(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}
fn word(ch: i32) -> bool {
    alpha(ch) || digit(ch) || matches!(ch, 46 | 95 | 36)
}
fn op(ch: i32) -> bool {
    (0..128).contains(&ch) && b"#^&*()-+=|{}[]:;<>,/?!\"~\\".contains(&(ch as u8))
}
fn any(token: &[u8], list: &[&[u8]]) -> bool {
    list.contains(&token)
}
fn other(token: &[u8], len: usize) -> i32 {
    let mut s = vec![0; len.max(20) + 1];
    let n = token.len().min(s.len());
    s[..n].copy_from_slice(&token[..n]);
    let a = |range: std::ops::Range<usize>| range.into_iter().all(|i| s[i].is_ascii_alphabetic());
    let d = |range: std::ops::Range<usize>| range.into_iter().all(|i| s[i].is_ascii_digit());
    let table = a(0..5) && d(5..8);
    match len {
        8 if table => return 18,
        9 if s[0] == b't' && a(1..6) && d(6..9) => return 18,
        9 if s[8] == b'.' && table => return 19,
        13 if s[8] == b'.' && table => return 19,
        13 if s[..5] == *b"rcd.t" && a(5..10) && d(10..13) => return 18,
        14 | 15 if s[8] == b'.' && table && s[13] != b':' => return 19,
        16 | 17 if table && s[8..15] == *b"._index" && s[15].is_ascii_digit() => return 18,
        16 | 17 if table && s[8..16] == *b"._compnr" => return 18,
        _ => {}
    }
    if (len > 14 && s[5..9] == *b".dll" && s[13] == b'.' && a(0..5) && d(9..13))
        || (len > 15 && s[2..9] == *b"int.dll" && a(0..2) && a(9..14))
        || (len > 11 && s[0] == b'i' && s[10] == b'.' && a(1..6) && d(6..10)) {
        20
    } else {
        DEFAULT
    }
}
fn contains(
    words: *const c_void,
    slot: usize,
    flags: u32,
    token: &[u8],
    section: &[u8],
    colon: bool,
) -> bool {
    let t = if colon && flags & (1 << (slot + 9)) != 0 {
        section
    } else {
        token
    };
    if flags & (1 << slot) != 0 {
        keyword_abridged(words, slot, t, b'~')
    } else {
        keyword(words, slot, t)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_baan_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    mut init: i32,
    flags: u32,
    within: bool,
) {
    if init == EOL {
        init = DEFAULT;
    }
    let s = Source(raw);
    let mut sc = Context::new(s, start, length, init);
    let mut visible = 0;
    let (mut domain, mut function, mut preproc, mut ignore_string, mut defines, mut hex) =
        (false, false, false, false, false, false);
    while sc.more {
        match sc.state {
            OP => sc.set_state(DEFAULT),
            NUMBER => {
                if space(sc.ch) || op(sc.ch) {
                    sc.set_state(DEFAULT);
                } else {
                    let lower = (sc.ch as u8).to_ascii_lowercase();
                    let valid = if hex {
                        matches!(lower, b'x' | b'e')
                            || digit(sc.ch)
                            || (65..=70).contains(&sc.ch)
                            || (97..=102).contains(&sc.ch)
                            || matches!(sc.ch, 46 | 45 | 43)
                    } else {
                        lower == b'e' || digit(sc.ch) || matches!(sc.ch, 46 | 45 | 43)
                    };
                    if !valid {
                        hex = false;
                        sc.change_state(IDENT);
                        sc.set_state(DEFAULT);
                    }
                }
            }
            IDENT => {
                if !word(sc.ch) {
                    let token = sc.current(1000, true);
                    let mut section = token.clone();
                    if sc.ch == 58 && sc.length_current() < 999 {
                        section.push(b':');
                    }
                    let colon = sc.ch == 58;
                    if contains(words, 0, flags, &token, &section, colon) {
                        sc.change_state(WORD);
                        if token == b"domain" {
                            domain = true;
                        } else if token == b"function" {
                            function = true;
                        }
                    } else if domain {
                        sc.change_state(21);
                        domain = false;
                    } else if function {
                        sc.change_state(22);
                        function = false;
                    } else {
                        let mut classified = false;
                        for (slot, state) in [
                            (1, 10),
                            (2, 11),
                            (3, 12),
                            (4, 13),
                            (5, 14),
                            (6, 15),
                            (7, 16),
                            (8, 17),
                        ] {
                            if contains(words, slot, flags, &token, &section, colon) {
                                sc.change_state(if slot == 2 && sc.ch != 40 {
                                    IDENT
                                } else {
                                    state
                                });
                                classified = true;
                                break;
                            }
                        }
                        if !classified {
                            if preproc {
                                sc.change_state(23);
                                preproc = false;
                            } else if defines {
                                sc.change_state(24);
                                defines = false;
                            } else {
                                let state = other(&token, sc.length_current());
                                if state > 0 {
                                    sc.change_state(state);
                                }
                            }
                        }
                    }
                    sc.set_state(DEFAULT);
                }
            }
            PRE => {
                if within {
                    if space(sc.ch) || op(sc.ch) {
                        sc.set_state(DEFAULT);
                    }
                } else if sc.at_line_end && sc.ch_next != 94 {
                    sc.set_state(DEFAULT);
                }
            }
            COMMENT => {
                if matches!(sc.ch, 13 | 10) {
                    sc.set_state(DEFAULT);
                }
            }
            DOC => {
                if sc.matches_ignore_case(b"enddllusage") {
                    sc.forward(10);
                    sc.forward_set_state(DEFAULT);
                } else if sc.matches_ignore_case(b"endfunctionusage") {
                    sc.forward(15);
                    sc.forward_set_state(DEFAULT);
                }
            }
            STRING => {
                if sc.ch == 34 {
                    sc.forward_set_state(DEFAULT);
                } else if sc.at_line_end && sc.ch_next != 94 {
                    sc.change_state(EOL);
                    sc.forward_set_state(DEFAULT);
                    visible = 0;
                }
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            let lower = (sc.ch as u8).to_ascii_lowercase();
            if digit(sc.ch)
                || (sc.ch == 46 && digit(sc.ch_next))
                || (matches!(sc.ch, 45 | 43) && (digit(sc.ch_next) || sc.ch_next == 46))
                || (lower == b'e' && (digit(sc.ch_next) || matches!(sc.ch_next, 43 | 45)))
            {
                if (sc.ch == 48 && (sc.ch_next as u8).eq_ignore_ascii_case(&b'x'))
                    || (matches!(sc.ch, 45 | 43)
                        && sc.ch_next == 48
                        && (sc.relative_character(2) as u8).eq_ignore_ascii_case(&b'x'))
                {
                    hex = true;
                }
                sc.set_state(NUMBER);
            } else if sc.matches_ignore_case(b"dllusage")
                || sc.matches_ignore_case(b"functionusage")
            {
                sc.set_state(DOC);
                loop {
                    sc.forward(1);
                    if sc.at_line_end || !sc.more {
                        break;
                    }
                }
            } else if alpha(sc.ch) || digit(sc.ch) || sc.ch == 95 {
                sc.set_state(IDENT);
            } else if sc.ch == 124 {
                sc.set_state(COMMENT);
            } else if sc.ch == 34 && !ignore_string {
                sc.set_state(STRING);
            } else if sc.ch == 35 && visible == 0 {
                sc.set_state(PRE);
                while sc.more && !(space(sc.ch_next) || op(sc.ch_next)) {
                    sc.forward(1);
                }
                let mut token = sc.current(1000, true);
                if !sc.at_line_end && token.len() + 2 < 1000 {
                    token.push(sc.ch as u8);
                }
                if !any(
                    &token,
                    &[
                        b"#context_off",
                        b"#context_on",
                        b"#define",
                        b"#elif",
                        b"#else",
                        b"#endif",
                        b"#ident",
                        b"#if",
                        b"#ifdef",
                        b"#ifndef",
                        b"#include",
                        b"#pragma",
                        b"#undef",
                    ],
                ) {
                    sc.change_state(IDENT);
                }
                if token == b"#pragma" || token == b"#include" {
                    preproc = true;
                    ignore_string = true;
                } else if any(
                    &token,
                    &[b"#define", b"#undef", b"#ifdef", b"#if", b"#ifndef"],
                ) {
                    defines = true;
                    ignore_string = false;
                }
            } else if op(sc.ch as i8 as i32) {
                sc.set_state(OP);
            }
        }
        if sc.at_line_end {
            visible = 0;
            domain = false;
            function = false;
            preproc = false;
            ignore_string = false;
            defines = false;
            hex = false;
        }
        if !space(sc.ch) {
            visible += 1;
        }
        sc.forward(1);
    }
    sc.complete();
}
fn first(s: Source, line: isize) -> Option<(isize, u8, i32)> {
    for p in s.line_start(line)..s.line_start(line + 1) - 1 {
        let ch = s.byte(p, 32);
        if matches!(ch, 9 | 32) {
            continue;
        }
        return Some((p, ch, s.style(p)));
    }
    None
}
fn comment(s: Source, line: isize) -> bool {
    first(s, line).is_some_and(|(_, ch, style)| ch == b'|' && style == COMMENT)
}
fn matches_any(s: Source, p: isize, words: &[&[u8]]) -> bool {
    words.iter().any(|w| s.matches(p, w))
}
fn pre_line(s: Source, line: isize) -> bool {
    if let Some((p, ch, style)) = first(s, line) {
        if ch == b'#' && style == PRE {
            return !matches_any(
                s,
                p,
                &[b"#elif", b"#else", b"#endif", b"#if", b"#ifdef", b"#ifndef"],
            );
        }
        if ch == b'^' {
            return true;
        }
    }
    false
}
fn section(s: Source, line: isize) -> i32 {
    first(s, line)
        .filter(|(_, _, style)| matches!(*style, SUB | MAIN))
        .map(|(_, _, style)| style)
        .unwrap_or(0)
}
fn prior_sub(s: Source, mut line: isize) -> bool {
    while line > 0 {
        let st = section(s, line);
        if st == SUB {
            return true;
        }
        if st == MAIN {
            return false;
        }
        line -= 1;
    }
    false
}
fn next_sub(s: Source, mut line: isize) -> bool {
    let last = s.line(s.length() as isize);
    while line > 0 && line <= last {
        let st = section(s, line);
        if st == SUB {
            return true;
        }
        if st == MAIN {
            return false;
        }
        line += 1;
    }
    false
}
fn declaration(s: Source, line: isize) -> bool {
    if let Some((p, _, style)) = first(s, line)
        && style == WORD
            && matches_any(
                s,
                p,
                &[
                    b"table", b"extern", b"long", b"double", b"boolean", b"string", b"domain",
                ],
            )
        {
            let start = s.line_start(line);
            let mut end = s.line_start(line + 1) - 1;
            while end > start {
                if s.style(end) != COMMENT && !space(s.byte(end, 32) as i8 as i32) {
                    return s.byte(end, 32) != b',';
                }
                end -= 1;
            }
        }
    false
}
fn inner(s: Source, line: isize) -> bool {
    first(s, line).is_some_and(|(p, _, style)| {
        style == WORD
            && matches_any(
                s,
                p,
                &[
                    b"else",
                    b"case",
                    b"default",
                    b"selectdo",
                    b"selecteos",
                    b"selectempty",
                    b"selecterror",
                ],
            )
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_baan_fold(
    raw: *mut c_void,
    mut start: usize,
    length: usize,
    _init: i32,
    flags: u32,
) {
    if flags & 1 == 0 {
        return;
    }
    let s = Source(raw);
    let end = start + length;
    let mut token = Vec::new();
    let mut fold_start = true;
    let mut next_select = true;
    let mut after_function = false;
    let mut before_declaration = false;
    let mut visible = 0;
    let mut line = s.line(start as isize);
    if start > 0 && line > 0 {
        line -= 1;
        start = s.line_start(line) as usize;
    }
    let mut previous = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut current = previous;
    let mut ch_next = s.byte(start as isize, 32);
    let mut style_next = s.style(start as isize);
    for p in start..end {
        let ch = ch_next;
        ch_next = s.byte(p as isize + 1, 32);
        let style = style_next;
        style_next = s.style(p as isize + 1);
        let prev = if p > 0 {
            s.style(p as isize - 1)
        } else {
            DEFAULT
        };
        let eol = (ch == 13 && ch_next != 10) || ch == 10;
        if flags & 2 != 0 && style == DOC {
            if style != prev {
                current += 1;
            } else if style != style_next {
                current -= 1;
            }
        }
        if flags & 2 != 0 && eol && comment(s, line) {
            if !comment(s, line - 1) && comment(s, line + 1) {
                current += 1;
            } else if comment(s, line - 1) && !comment(s, line + 1) {
                current -= 1;
            }
        }
        if flags & 4 != 0 {
            if eol && pre_line(s, line) {
                if !pre_line(s, line - 1) && pre_line(s, line + 1) {
                    current += 1;
                } else if pre_line(s, line - 1) && !pre_line(s, line + 1) {
                    current -= 1;
                }
            } else if style == PRE && ch == b'#' {
                if matches_any(
                    s,
                    p as isize,
                    &[b"#ifdef", b"#if", b"#ifndef", b"#context_on"],
                ) {
                    current += 1;
                } else if matches_any(s, p as isize, &[b"#endif", b"#context_off"]) {
                    current -= 1;
                }
            }
        }
        if flags & 16 != 0 && style == OP {
            if matches!(ch, b'{' | b'(') {
                current += 1;
            } else if matches!(ch, b'}' | b')') {
                current -= 1;
            }
        }
        if flags & 32 != 0 {
            if eol && declaration(s, line) {
                if !declaration(s, line - 1) && declaration(s, line + 1) {
                    current += 1;
                } else if declaration(s, line - 1) && !declaration(s, line + 1) {
                    current -= 1;
                }
            } else if style == WORD {
                token.push(ch.to_ascii_lowercase());
                if token.len() == 100 {
                    token.clear();
                    token.push(0);
                }
                if style_next != WORD {
                    let word =
                        &token[..token.iter().position(|&ch| ch == 0).unwrap_or(token.len())];
                    if word == b"for" || word == b"on" {
                        let mut j = p + 1;
                        while j < end && matches!(s.byte(j as isize, 32), 9 | 32) {
                            j += 1;
                        }
                        if (word == b"for" && s.matches(j as isize, b"update"))
                            || (word == b"on" && !s.matches(j as isize, b"case")) {
                            fold_start = false;
                        }
                    } else if word == b"select" {
                        fold_start = next_select;
                        next_select = false;
                    } else if any(
                        word,
                        &[
                            b"selectdo",
                            b"selecteos",
                            b"selectempty",
                            b"selecterror",
                            b"endselect",
                        ],
                    ) {
                        next_select = true;
                        fold_start = true;
                    } else {
                        fold_start = true;
                    }
                    if fold_start {
                        if any(
                            word,
                            &[b"for", b"if", b"on", b"repeat", b"select", b"while"],
                        ) {
                            current += 1;
                        } else if any(
                            word,
                            &[
                                b"endcase",
                                b"endfor",
                                b"endif",
                                b"endselect",
                                b"endwhile",
                                b"until",
                            ],
                        ) {
                            current -= 1;
                        }
                    }
                    token.clear();
                }
            }
        }
        if flags & 128 != 0 && eol {
            let a = inner(s, line);
            let b = inner(s, line + 1);
            if a && a != b {
                current += 1;
            } else if b && a != b {
                current -= 1;
            }
        }
        if flags & 64 != 0 && eol {
            let a = section(s, line);
            let b = section(s, line + 1);
            if a != 0 && a != b {
                if current < previous {
                    previous -= 1;
                }
                if let Some((p, _, style)) = first(s, line) {
                    after_function = style == MAIN && s.matches(p, b"functions:");
                }
                if !after_function {
                    current += 1;
                }
            } else if b != 0 && a != b && (prior_sub(s, line - 1) || !next_sub(s, line + 1)) {
                if let Some((p, _, style)) = first(s, line + 1) {
                    before_declaration = style == MAIN && s.matches(p, b"declaration:");
                }
                if !before_declaration {
                    current -= 1;
                    if b == MAIN && prior_sub(s, line - 1) {
                        current -= 1;
                    }
                }
            }
        }
        if eol {
            let mut lev = previous | (current << 16);
            if visible == 0 && flags & 8 != 0 {
                lev |= 0x1000;
            }
            if current > previous && visible > 0 {
                lev |= 0x2000;
            }
            if lev != s.level(line) {
                s.set_level(line, lev);
            }
            line += 1;
            previous = current;
            visible = 0;
        }
        if !space(ch as i8 as i32) {
            visible += 1;
        }
    }
    s.set_level(line, previous | (s.level(line) & !0xfff));
}
