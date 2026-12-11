//! NSIS scanner and folding ported from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const DQ: i32 = 2;
const LQ: i32 = 3;
const RQ: i32 = 4;
const FUNCTION: i32 = 5;
const VARIABLE: i32 = 6;
const STRINGVAR: i32 = 13;
const NUMBER: i32 = 14;
const BLOCK: i32 = 18;
fn digit(ch: u8) -> bool {
    ch.is_ascii_digit()
}
fn character(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'_')
}
fn get_word(s: Source, start: usize, end: usize, max: usize, lower: bool) -> Vec<u8> {
    (0..end.wrapping_sub(start).wrapping_add(1).min(max - 1))
        .map(|n| s.byte(start.wrapping_add(n) as isize, 32))
        .take_while(|&ch| ch != 0)
        .map(|ch| if lower { ch.to_ascii_lowercase() } else { ch })
        .collect()
}
fn eq(token: &[u8], word: &[u8], ignore: bool) -> bool {
    if ignore {
        token.eq_ignore_ascii_case(word)
    } else {
        token == word
    }
}
fn any(token: &[u8], words: &[&[u8]], ignore: bool) -> bool {
    words.iter().any(|w| eq(token, w, ignore))
}
fn classify(s: Source, words: *const c_void, start: usize, end: usize) -> i32 {
    let ignore = s.property("nsis.ignorecase", 0) == 1;
    let user = s.property("nsis.uservars", 0) == 1;
    let raw: Vec<u8> = (0..end.wrapping_sub(start).wrapping_add(1).min(99))
        .map(|n| s.byte(start.wrapping_add(n) as isize, 32))
        .map(|ch| if ignore { ch.to_ascii_lowercase() } else { ch })
        .collect();
    let token = &raw[..raw.iter().position(|&ch| ch == 0).unwrap_or(raw.len())];
    for (list, style) in [
        (&[b"!macro".as_slice(), b"!macroend"][..], 12),
        (
            &[
                b"!ifdef".as_slice(),
                b"!ifndef",
                b"!endif",
                b"!if",
                b"!else",
                b"!ifmacrodef",
                b"!ifmacrondef",
            ][..],
            11,
        ),
        (&[b"SectionGroup".as_slice(), b"SectionGroupEnd"][..], 15),
        (&[b"Section".as_slice(), b"SectionEnd"][..], 9),
        (&[b"SubSection".as_slice(), b"SubSectionEnd"][..], 10),
        (&[b"PageEx".as_slice(), b"PageExEnd"][..], 16),
        (&[b"Function".as_slice(), b"FunctionEnd"][..], 17),
    ] {
        if any(token, list, ignore) {
            return style;
        }
    }
    for slot in 0..4 {
        if keyword(words, slot, token) {
            return slot as i32 + 5;
        }
    }
    if token.len() > 3 && token[1] == b'{' && token.last() == Some(&b'}') {
        return VARIABLE;
    }
    if token.first() == Some(&b'$') && user && raw.iter().skip(1).all(|&ch| character(ch)) {
        return VARIABLE;
    }
    if token.first().is_some_and(|&ch| digit(ch)) && raw.iter().skip(1).all(|&ch| digit(ch)) {
        return NUMBER;
    }
    DEFAULT
}
fn string(state: i32) -> bool {
    matches!(state, DQ | LQ | RQ)
}
unsafe fn notex_nsis_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
) {
    let s = Source(raw);
    let mut state = if start > 0 {
        s.style(start as isize - 1)
    } else {
        DEFAULT
    };
    s.start_at(start);
    s.start_segment(start);
    let end = start + length;
    let mut var = false;
    let mut classic = false;
    for p in start..end {
        let ch = s.byte(p as isize, 32);
        let next = s.byte(p as isize + 1, 32);
        match state {
            DEFAULT => {
                if matches!(ch, b';' | b'#') {
                    s.colour_to(p as isize - 1, state);
                    state = COMMENT;
                } else if matches!(ch, b'"' | b'\'' | b'`') {
                    s.colour_to(p as isize - 1, state);
                    state = match ch {
                        b'"' => DQ,
                        b'\'' => RQ,
                        _ => LQ,
                    };
                    var = false;
                    classic = false;
                } else if ch == b'$' || character(ch) || ch == b'!' {
                    s.colour_to(p as isize - 1, state);
                    state = FUNCTION;
                    if digit(ch) && matches!(next, 9 | 32 | 13 | 10) {
                        s.colour_to(p as isize, NUMBER);
                    }
                } else if ch == b'/' && next == b'*' {
                    s.colour_to(p as isize - 1, state);
                    state = BLOCK;
                }
            }
            COMMENT => {
                if matches!(next, 10 | 13) {
                    if ch == b'\\' {
                        s.colour_to(p as isize - 2, state);
                        s.colour_to(p as isize, DEFAULT);
                    } else {
                        s.colour_to(p as isize, state);
                        state = DEFAULT;
                    }
                }
            }
            DQ | LQ | RQ => {
                if !(s.byte(p as isize - 1, 32) == b'\\' && s.byte(p as isize - 2, 32) == b'$') {
                    if (ch == b'"' && state == DQ)
                        || (ch == b'`' && state == LQ)
                        || (ch == b'\'' && state == RQ)
                    {
                        s.colour_to(p as isize, state);
                        state = DEFAULT;
                    } else if matches!(next, 13 | 10) {
                        let line = s.line(p as isize + 1);
                        let mut back = p as isize;
                        let mut continued = false;
                        while back > 0 {
                            if s.line(back) != line {
                                break;
                            }
                            let c = s.byte(back, b'a');
                            if c == b'\\' {
                                continued = true;
                                break;
                            }
                            if !matches!(c, 13 | 10 | 9 | 32) {
                                break;
                            }
                            back -= 1;
                        }
                        if continued {
                            s.colour_to(p as isize + 1, state);
                        } else {
                            s.colour_to(p as isize, state);
                            state = DEFAULT;
                        }
                    }
                }
            }
            FUNCTION => {
                if ch == b'$' || (ch == b'\\' && matches!(next, b'n' | b'r' | b't')) {
                    state = DEFAULT;
                } else if (character(ch) && !character(next) && next != b'}') || ch == b'}' {
                    state = classify(s, words, s.segment(), p);
                    s.colour_to(p as isize, state);
                    state = DEFAULT;
                } else if !character(ch) && ch != b'{' && ch != b'}' {
                    if classify(s, words, s.segment(), p.wrapping_sub(1)) == NUMBER {
                        s.colour_to(p as isize - 1, NUMBER);
                    }
                    state = DEFAULT;
                    if matches!(ch, b'"' | b'`' | b'\'') {
                        state = match ch {
                            b'"' => DQ,
                            b'`' => LQ,
                            _ => RQ,
                        };
                        var = false;
                        classic = false;
                    } else if matches!(ch, b'#' | b';') {
                        state = COMMENT;
                    }
                }
            }
            BLOCK
                if s.byte(p as isize - 1, 32) == b'*' && ch == b'/' => {
                    s.colour_to(p as isize, state);
                    state = DEFAULT;
                }
            _ => {}
        }
        if matches!(state, COMMENT | BLOCK) {
            s.colour_to(p as isize, state);
        } else if string(state) {
            let mut ignore_dollar = false;
            let user = s.property("nsis.uservars", 0) == 1;
            if var && ch == b'$' {
                var = false;
                ignore_dollar = true;
            } else if var && ch == b'\\' && matches!(next, b'n' | b'r' | b't' | b'"' | b'`' | b'\'')
            {
                s.colour_to(p as isize + 1, STRINGVAR);
                var = false;
                ignore_dollar = false;
            } else if var && !character(next) {
                if classify(s, words, s.segment(), p) == VARIABLE || user {
                    s.colour_to(p as isize, STRINGVAR);
                }
                var = false;
            } else if classic && next == b'}' {
                s.colour_to(p as isize + 1, STRINGVAR);
                classic = false;
            }
            if !ignore_dollar && ch == b'$' && next == b'{' {
                s.colour_to(p as isize - 1, state);
                classic = true;
                var = false;
            } else if !ignore_dollar && ch == b'$' {
                s.colour_to(p as isize - 1, state);
                var = true;
                classic = false;
            }
        }
    }
    s.colour_to(end as isize - 1, state);
}
fn next_else(s: Source, start: usize, end: usize) -> bool {
    let next = (start..end)
        .find(|&p| s.byte(p as isize, 32) == 10)
        .map(|p| p + 1);
    if let Some(next) = next {
        for p in next..end {
            match s.byte(p as isize, 32) {
                9 | 32 => continue,
                b'!' => return s.matches(p as isize, b"!else"),
                _ => break,
            }
        }
    }
    false
}
fn fold_word(s: Source, start: usize, end: usize, level: i32, at_else: bool, utility: bool) -> i32 {
    let style = s.style(end as isize);
    if end - start > 20
        || (!matches!(style, 17 | 9 | 10 | 15 | 16) && !(utility && matches!(style, 11 | 12)))
    {
        return level;
    }
    let ignore = s.property("nsis.ignorecase", 0) == 1;
    let token = get_word(s, start, end, 20, false);
    if token.first() == Some(&b'!') {
        if any(
            &token,
            &[
                b"!ifndef",
                b"!ifdef",
                b"!ifmacrodef",
                b"!ifmacrondef",
                b"!if",
                b"!macro",
            ],
            ignore,
        ) {
            level + 1
        } else if any(&token, &[b"!endif", b"!macroend"], ignore) {
            level - 1
        } else if at_else && eq(&token, b"!else", ignore) {
            level + 1
        } else {
            level
        }
    } else if any(
        &token,
        &[
            b"Section",
            b"SectionGroup",
            b"Function",
            b"SubSection",
            b"PageEx",
        ],
        ignore,
    ) {
        level + 1
    } else if any(
        &token,
        &[
            b"SectionGroupEnd",
            b"SubSectionEnd",
            b"FunctionEnd",
            b"SectionEnd",
            b"PageExEnd",
        ],
        ignore,
    ) {
        level - 1
    } else {
        level
    }
}
unsafe fn notex_nsis_fold(raw: *mut c_void, start: usize, length: usize) {
    let s = Source(raw);
    if s.property("fold", 0) == 0 {
        return;
    }
    let at_else = s.property("fold.at.else", 0) == 1;
    let utility = s.property("nsis.foldutilcmd", 1) == 1;
    let mut block = false;
    let mut line = s.line(start as isize);
    let safe = s.line_start(line) as usize;
    let mut first = true;
    let mut word_start = None;
    let mut current = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next = current;
    let style = s.style(safe as isize);
    if style == BLOCK {
        if s.matches(safe as isize, b"/*") {
            next += 1;
        }
        block = true;
    }
    for p in safe..start + length {
        let ch = s.byte(p as isize, 32);
        let style = s.style(p as isize);
        if block && style != BLOCK {
            next -= 1;
            block = false;
        } else if !block && style == BLOCK {
            next += 1;
            block = true;
        }
        if first && !block {
            if word_start.is_none() && (ch.is_ascii_alphabetic() || ch == b'!') {
                word_start = Some(p);
            } else if !ch.is_ascii_alphabetic()
                && let Some(begin) = word_start {
                    let new = fold_word(s, begin, p - 1, next, at_else, utility);
                    if new == next {
                        if at_else && utility && next_else(s, p, start + length) {
                            next -= 1;
                        }
                    } else {
                        next = new;
                    }
                    first = false;
                }
        }
        if ch == 10 {
            if first && at_else && utility && !block && next_else(s, p, start + length) {
                next -= 1;
            }
            let lev = current | (next << 16) | if current < next { 0x2000 } else { 0 };
            if lev != s.level(line) {
                s.set_level(line, lev);
            }
            line += 1;
            current = next;
            first = true;
            word_start = None;
        }
    }
    let lev = current | (next << 16) | if current < next { 0x2000 } else { 0 };
    if lev != s.level(line) {
        s.set_level(line, lev);
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_nsis(start: usize, length: isize, _: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_nsis_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize) }
    }
}

fn lexilla_fold_nsis(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_nsis_fold(support::Source::of(styler).0, start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 43, // SCLEX_NSIS
    name: c"nsis",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_nsis, folder: Some(lexilla_fold_nsis), classes: &[] },
    word_list_descriptions: Some(&[c"Functions", c"Variables", c"Lables", c"UserDefined"]),
};
