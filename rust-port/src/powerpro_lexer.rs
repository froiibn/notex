//! PowerPro language scanner and folding ported from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const BLOCK: i32 = 1;
const COMMENT: i32 = 2;
const NUMBER: i32 = 3;
const DOUBLE: i32 = 8;
const SINGLE: i32 = 9;
const CONTINUE: i32 = 10;
const OP: i32 = 11;
const IDENT: i32 = 12;
const EOL: i32 = 13;
const VERBATIM: i32 = 14;
const ALT: i32 = 15;
const FUNCTION: i32 = 16;
fn space(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}
fn alpha(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphabetic()
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn word_start(ch: i32) -> bool {
    alpha(ch) || matches!(ch, 95 | 64) || ch >= 128
}
fn word(ch: i32) -> bool {
    alpha(ch) || digit(ch) || matches!(ch, 46 | 95) || ch >= 128
}
fn function(s: Source, current: usize) -> bool {
    let mut p = current as isize - 9;
    for &ch in b"function " {
        if s.byte(p, 32) != ch {
            return false;
        }
        p += 1;
    }
    p = current as isize - 10;
    for _ in 0..16 {
        let ch = s.byte(p, 0) as i8;
        p -= 1;
        if ch <= 0 || matches!(ch, 10 | 12 | 13) {
            return true;
        }
        if !matches!(ch, 9 | 32) {
            return false;
        }
    }
    false
}
fn classify(words: *const c_void, token: &[u8]) -> Option<i32> {
    (0..4)
        .find(|&slot| keyword(words, slot, token))
        .map(|slot| slot as i32 + 4)
}
unsafe fn notex_powerpro_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let s = Source(raw);
    let mut sc = Context::new(s, start, length, init);
    let mut saved = Vec::new();
    let mut only_spaces = true;
    while sc.more {
        let token = sc.current(100, true);
        if sc.ch > 0 && word(sc.ch) {
            saved = token;
            if saved.len() < 99 {
                saved.push((sc.ch as u8).to_ascii_lowercase());
            }
        }
        if sc.at_line_start && sc.state == DOUBLE {
            sc.set_state(DOUBLE);
        }
        match sc.state {
            OP => sc.set_state(DEFAULT),
            NUMBER => {
                if !digit(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            IDENT => {
                if sc.ch > 0 && !word(sc.ch) {
                    let token = sc.current(1000, true);
                    if let Some(state) = classify(words, &token) {
                        sc.change_state(state);
                    }
                    sc.set_state(DEFAULT);
                }
            }
            CONTINUE => {
                if sc.at_line_start || sc.matches(b"/*") || sc.matches(b"//") {
                    sc.set_state(DEFAULT);
                }
            }
            BLOCK => {
                if sc.matches(b"*/") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT);
                }
            }
            COMMENT | EOL => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                }
            }
            DOUBLE | SINGLE => {
                let quote = if sc.state == DOUBLE { 34 } else { 39 };
                if sc.at_line_end {
                    sc.change_state(EOL);
                } else if sc.ch == 92 {
                    if matches!(sc.ch_next, 34 | 39 | 92) {
                        sc.forward(1);
                    }
                } else if sc.ch == quote {
                    sc.forward_set_state(DEFAULT);
                }
            }
            VERBATIM | ALT => {
                let quote = if sc.state == VERBATIM { 34 } else { 35 };
                if sc.ch == quote {
                    if sc.ch_next == quote {
                        sc.forward(1);
                    } else {
                        sc.forward_set_state(DEFAULT);
                    }
                }
            }
            FUNCTION
                if (space(sc.ch) || sc.ch == 40) => {
                    sc.set_state(DEFAULT);
                }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.matches(b"?\"") {
                sc.set_state(VERBATIM);
                sc.forward(1);
            } else if digit(sc.ch) || (sc.ch == 46 && digit(sc.ch_next)) {
                sc.set_state(NUMBER);
            } else if sc.matches(b"?#") {
                sc.set_state(ALT);
                sc.forward(1);
            } else if function(s, sc.current_pos) || (only_spaces && sc.ch == 64) {
                sc.set_state(FUNCTION);
            } else if sc.ch > 0 && (word_start(sc.ch) || sc.ch == 63) {
                sc.set_state(IDENT);
            } else if sc.matches(b";;+") {
                sc.set_state(CONTINUE);
            } else if sc.matches(b"/*") {
                sc.set_state(BLOCK);
                sc.forward(1);
            } else if sc.matches(b"//") || (only_spaces && sc.ch == 59) || sc.matches(b";;") {
                sc.set_state(COMMENT);
            } else if sc.ch == 34 {
                sc.set_state(DOUBLE);
            } else if sc.ch == 39 {
                sc.set_state(SINGLE);
            } else if support::operator(sc.ch as i8 as i32) {
                sc.set_state(OP);
            }
        }
        if only_spaces && !matches!(sc.ch, 9 | 32) {
            only_spaces = false;
        }
        if sc.at_line_end {
            only_spaces = true;
        }
        sc.forward(1);
    }
    if sc.state == IDENT {
        if let Some(style) = classify(words, &saved) {
            sc.change_state(style);
        }
        sc.set_state(DEFAULT);
    }
    sc.complete();
}
fn continuation(s: Source, line: isize) -> bool {
    let start = s.line_start(line);
    let mut end = s.line_start(line + 1) - 2;
    while start < end {
        if s.style(start) != BLOCK {
            let a = s.byte(end, 32) as i8;
            let b = s.byte(end - 1, 32) as i8;
            let c = s.byte(end - 2, 32) as i8;
            if a > 0 && b > 0 && c > 0 && !space(a as i32) && !space(b as i32) && !space(c as i32) {
                return c == 59 && b == 59 && a == 43;
            }
        }
        end -= 1;
    }
    false
}
fn first_style(s: Source, line: isize) -> i32 {
    let mut p = s.line_start(line);
    let end = s.line_start(line + 1) - 1;
    let mut ch = s.byte(p, 32) as i8;
    while ch > 0 && space(ch as i32) && p < end {
        p += 1;
        ch = s.byte(p, 32) as i8;
    }
    s.style(p)
}
unsafe fn notex_powerpro_fold(
    raw: *mut c_void,
    mut start: usize,
    length: usize,
) {
    let s = Source(raw);
    let end = start + length;
    let last = s.line(s.length() as isize);
    let fold_comment = s.property("fold.comment", 0) != 0;
    let fold_inside = s.property("fold.comment", 0) == 2;
    let mut all = true;
    let mut line = s.line(start as isize);
    if start > 0 {
        all = false;
        if line > 0 {
            line -= 1;
            start = s.line_start(line) as usize;
        }
    }
    let mut style = first_style(s, line);
    let mut previous_style = 0;
    while (line > 0 && continuation(s, line)) || (line > 1 && continuation(s, line - 1)) {
        line -= 1;
        start = s.line_start(line) as usize;
    }
    if line > 0 {
        previous_style = first_style(s, line - 1);
    }
    let (mut started, mut ended) = (false, false);
    let mut first = Vec::new();
    let mut do_buffer = Vec::new();
    let mut do_last = false;
    let mut current = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next = current;
    let mut visible = 0;
    let mut functions = 0;
    let (mut prev, mut prev2, mut prev3) = (0, 0, 0);
    for p in start..end {
        let ch = s.byte(p as isize, 32) as i8 as i32;
        let following = s.byte(p as isize + 1, 32) as i8 as i32;
        if ch > 0 && word(ch) {
            visible += 1;
        }
        let style_ch = s.style(p as isize);
        if !started && ch > 0 {
            if word(ch) || word_start(ch) || matches!(ch, 59 | 47) {
                started = true;
                if first.len() < 9 {
                    first.push((ch as u8).to_ascii_lowercase());
                }
            }
        } else if started && !ended && ch > 0 {
            if !word(ch) {
                ended = true;
            } else if first.len() < 9 {
                first.push((ch as u8).to_ascii_lowercase());
            }
        }
        if style_ch != COMMENT {
            if do_last && ch > 0 && word(ch) {
                do_last = false;
            }
            if ch > 0 && ended && first == b"if" {
                if do_buffer.len() == 2 {
                    do_buffer[0] = do_buffer[1];
                    do_buffer[1] = (ch as u8).to_ascii_lowercase();
                    if do_buffer == b"do" {
                        do_last = true;
                    }
                } else {
                    do_buffer.push((ch as u8).to_ascii_lowercase());
                }
            }
        }
        if (ch == 13 && following != 10) || ch == 10 {
            if !first.is_empty()
                && prev != 43
                && prev2 != 59
                && prev3 != 59
                && (style != BLOCK || fold_inside)
            {
                if first == b"if" && do_last {
                    next += 1;
                }
                if first == b"for" {
                    next += 1;
                }
                if first == b"function" || first[0] == b'@' {
                    if all {
                        if functions > 0 {
                            current -= 1;
                        } else {
                            next += 1;
                        }
                        functions += 1;
                    } else {
                        current -= 1;
                    }
                }
                if first == b"endif" || first == b"endfor" {
                    next -= 1;
                    current -= 1;
                }
                if first == b"else" || first == b"elseif" {
                    current -= 1;
                }
            }
            let following_style = first_style(s, line + 1);
            if fold_comment && style == BLOCK {
                if previous_style != style && following_style == BLOCK && following_style == style {
                    next += 1;
                } else if previous_style == BLOCK
                    && following_style != COMMENT
                    && previous_style == COMMENT
                    && style == COMMENT
                {
                    next -= 1;
                } else if previous_style == BLOCK && following_style != BLOCK && style == BLOCK {
                    next -= 1;
                    current -= 1;
                }
            }
            let mut lev = current | (next << 16);
            if visible == 0 {
                lev |= 0x1000;
            }
            if current < next {
                lev |= 0x2000;
            }
            if lev != s.level(line) {
                s.set_level(line, lev);
            }
            line += 1;
            previous_style = style;
            style = following_style;
            current = next;
            visible = 0;
            if prev != 43 && prev2 != 59 && prev3 != 59 {
                first.clear();
                do_buffer.clear();
                started = false;
                ended = false;
                do_last = false;
            }
        }
        if ch > 0 && !space(ch) {
            prev3 = prev2;
            prev2 = prev;
            prev = ch;
        }
    }
    if line >= last {
        s.set_level(line, 0x1000);
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_powerpro(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_powerpro_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_powerpro(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_powerpro_fold(support::Source::of(styler).0, start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 95, // SCLEX_POWERPRO
    name: c"powerpro",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_powerpro, folder: Some(lexilla_fold_powerpro), classes: &[] },
    word_list_descriptions: Some(&[c"Keyword list 1", c"Keyword list 2", c"Keyword list 3", c"Keyword list 4"]),
};
