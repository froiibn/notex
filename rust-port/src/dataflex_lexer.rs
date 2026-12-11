//! DataFlex language scanner and folding ported from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const IDENT: i32 = 1;
const META: i32 = 2;
const IMAGE: i32 = 3;
const COMMENT: i32 = 4;
const PRE: i32 = 5;
const NUMBER: i32 = 7;
const HEX: i32 = 8;
const WORD: i32 = 9;
const STRING: i32 = 10;
const EOL: i32 = 11;
const SCOPE: i32 = 12;
const OP: i32 = 13;
const ICODE: i32 = 14;
fn alpha(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphabetic()
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn start_word(ch: i32) -> bool {
    alpha(ch) || matches!(ch, 95 | 36 | 35 | 64) || ch >= 128
}
fn word(ch: i32) -> bool {
    start_word(ch) || digit(ch)
}
fn space(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}
fn first(s: Source, p: isize) -> bool {
    (s.line_start(s.line(p))..p).all(|i| matches!(s.byte(i, 32), 9 | 32))
}
fn classify(s: Source, words: *const c_void, sc: &mut Context) {
    let old = sc.state;
    let mut new = old;
    let token = sc.current(100, true);
    let field = sc.relative(-(token.len() as isize + 1)) == 46;
    if keyword(words, 0, &token) && !field {
        new = WORD;
    }
    if old == new {
        if (keyword(words, 1, &token) || keyword(words, 2, &token))
            && token != b"for"
            && token != b"repeat"
            && !field
        {
            new = SCOPE;
        }
        if [b"if".as_slice(), b"ifnot", b"case", b"else"].contains(&token.as_slice()) {
            new = SCOPE;
        }
    }
    if old != new
        && new == WORD
        && ((token == b"for" && first(s, sc.current_pos as isize - 3))
            || (token == b"repeat" && first(s, sc.current_pos as isize - 6)))
    {
        new = SCOPE;
    }
    if old == new && keyword(words, 3, &token) {
        new = OP;
    }
    if old != new {
        sc.change_state(new);
    }
    sc.set_state(DEFAULT);
}
unsafe fn notex_dataflex_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let s = Source(raw);
    let line = s.line(start as isize);
    let mut state = if line > 0 { s.line_state(line - 1) } else { 0 };
    let mut sc = Context::new(s, start, length, init);
    while sc.more {
        if sc.at_line_end {
            s.set_line_state(s.line(sc.current_pos as isize), state);
        }
        match sc.state {
            NUMBER => {
                if !(digit(sc.ch) || matches!(sc.ch, 46 | 45 | 43 | 101 | 69))
                    || (sc.ch == 46 && sc.ch_next == 46)
                    || (matches!(sc.ch, 45 | 43) && !matches!(sc.ch_prev, 101 | 69))
                {
                    sc.set_state(DEFAULT);
                }
            }
            IDENT => {
                if !word(sc.ch) {
                    classify(s, words, &mut sc);
                }
            }
            HEX => {
                if !(digit(sc.ch)
                    || (65..=70).contains(&sc.ch)
                    || (97..=102).contains(&sc.ch)
                    || sc.ch == 73)
                {
                    sc.set_state(DEFAULT);
                }
            }
            META => {
                if sc.at_line_start || sc.ch_prev == 125 {
                    sc.set_state(DEFAULT);
                }
            }
            PRE => {
                if sc.at_line_start || matches!(sc.ch, 9 | 32) {
                    sc.set_state(DEFAULT);
                }
            }
            IMAGE => {
                if sc.at_line_start && sc.matches(b"/*") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT);
                }
            }
            COMMENT | EOL => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                }
            }
            STRING => {
                if sc.at_line_end {
                    sc.change_state(EOL);
                } else if sc.matches(b"''") || sc.matches(b"\"\"") {
                    sc.forward(1);
                } else if sc.ch == 39 && state & 0x2000 != 0 {
                    state &= !0x2000;
                    sc.forward_set_state(DEFAULT);
                } else if sc.ch == 34 && state & 0x4000 != 0 {
                    state &= !0x4000;
                    sc.forward_set_state(DEFAULT);
                }
            }
            OP => sc.set_state(DEFAULT),
            ICODE
                if (sc.at_line_start || space(sc.ch) || support::operator(sc.ch)) => {
                    sc.set_state(DEFAULT);
                }
            _ => {}
        }
        if sc.state == DEFAULT {
            if digit(sc.ch) {
                sc.set_state(NUMBER);
            } else if sc.matches(b"//") || sc.matches(b"#REM") {
                sc.set_state(COMMENT);
            } else if sc.ch == 35 && first(s, sc.current_pos as isize) {
                sc.set_state(PRE);
            } else if (sc.ch == 36 && (!word(sc.ch_prev) || sc.ch_prev == 73))
                || sc.matches(b"|CI$")
            {
                sc.set_state(HEX);
            } else if start_word(sc.ch) {
                sc.set_state(IDENT);
            } else if sc.ch == 123 {
                sc.set_state(META);
            } else if sc.ch == 47 && word(sc.ch_next) && sc.at_line_start {
                sc.set_state(IMAGE);
            } else if matches!(sc.ch, 39 | 34) {
                if sc.ch == 39 && state & 0x4000 == 0 {
                    state |= 0x2000;
                } else if sc.ch == 34 && state & 0x2000 == 0 {
                    state |= 0x4000;
                }
                sc.set_state(STRING);
            } else if b"*+-/<=>^".contains(&(sc.ch as u8)) && sc.ch < 128 {
                sc.set_state(OP);
            } else if sc.ch == 33 && sc.ch_next != 34 {
                sc.set_state(ICODE);
            }
        }
        sc.forward(1);
    }
    if sc.state == IDENT && word(sc.ch_prev) {
        classify(s, words, &mut sc);
    }
    sc.complete();
}
fn comment(s: Source, line: isize) -> bool {
    for p in s.line_start(line)..s.line_start(line + 1) - 1 {
        let ch = s.byte(p, 32);
        if ch == b'/' && s.byte(p + 1, 32) == b'/' && s.style(p) == COMMENT {
            return true;
        } else if !matches!(ch, 9 | 32) {
            return false;
        }
    }
    false
}
fn pre_fold(s: Source, p: usize, level: &mut i32, state: &mut i32) -> usize {
    let token: Vec<_> = (0..99)
        .map(|n| s.byte((p + n) as isize, 32))
        .take_while(|ch| ch.is_ascii_alphabetic())
        .map(|ch| ch.to_ascii_lowercase())
        .collect();
    let mut nest = *state as u32 & 255;
    if token == b"command" || token == b"header" {
        nest = nest.wrapping_add(1);
        *state = (*state & !255) | ((nest & 255) as i32) | 0x100;
        *level += 1;
        token.len()
    } else if token == b"endcommand" || token == b"endheader" {
        nest = nest.wrapping_sub(1);
        *state = (*state & !255) | ((nest & 255) as i32);
        if nest == 0 {
            *state &= !0x100;
        }
        *level = (*level - 1).max(0x400);
        token.len()
    } else {
        0
    }
}
fn word_fold(s: Source, start: usize, end: usize, level: &mut i32, state: &mut i32) {
    let token = s.range(start, end + 1, 100, true);
    let prn = s.property("fold.dataflex.compilerlist", 0) != 0;
    if token == b"case" {
        *state |= 0x200;
    } else if token == b"begin" {
        *level += 1;
    } else if [
        b"for".as_slice(),
        b"while",
        b"repeat",
        b"for_all",
        b"struct",
        b"type",
        b"begin_row",
        b"item_list",
        b"begin_constraints",
        b"begin_transaction",
        b"enum_list",
        b"class",
        b"object",
        b"cd_popup_object",
        b"procedure",
        b"procedure_section",
        b"function",
    ]
    .contains(&token.as_slice())
    {
        if first(s, start as isize) || prn {
            *level += 1;
        }
    } else if token == b"end" || ([
        b"loop".as_slice(),
        b"until",
        b"end_class",
        b"end_object",
        b"cd_end_object",
        b"end_procedure",
        b"end_function",
        b"end_for_all",
        b"end_struct",
        b"end_type",
        b"end_row",
        b"end_item_list",
        b"end_constraints",
        b"end_transaction",
        b"end_enum_list",
    ]
    .contains(&token.as_slice())
        && (first(s, start as isize) || prn))
    {
        *level = (*level - 1).max(0x400);
    }
}
unsafe fn notex_dataflex_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let s = Source(raw);
    let fold_comment = s.property("fold.comment", 0) != 0;
    let fold_pre = s.property("fold.preprocessor", 0) != 0;
    let compact = s.property("fold.compact", 1) != 0;
    let end = start + length;
    let mut visible = 0;
    let mut line = s.line(start as isize);
    let mut previous = s.level(line) & 0xfff;
    let mut current = previous;
    let mut state = if line > 0 {
        s.line_state(line - 1) & 0xfff
    } else {
        0
    };
    let mut ch_next = s.byte(start as isize, 32);
    let mut style_next = s.style(start as isize);
    let mut style = init;
    let mut token_start = 0;
    let mut p = start;
    while p < end {
        let ch = ch_next;
        ch_next = s.byte(p as isize + 1, 32);
        let prev = style;
        style = style_next;
        style_next = s.style(p as isize + 1);
        let eol = (ch == 13 && ch_next != 10) || ch == 10;
        if fold_comment && style == IMAGE {
            if prev != IMAGE {
                current += 1;
            } else if style_next != IMAGE {
                current -= 1;
            }
        }
        if fold_comment && eol && comment(s, line) {
            if !comment(s, line - 1) && comment(s, line + 1) {
                current += 1;
            } else if comment(s, line - 1) && !comment(s, line + 1) {
                current -= 1;
            }
        }
        if fold_pre && style == PRE {
            p += pre_fold(s, p + 1, &mut current, &mut state);
        }
        if prev != SCOPE && style == SCOPE {
            token_start = p;
        }
        if prev == SCOPE && word(ch as i8 as u8 as i32) && !word(ch_next as i8 as u8 as i32) {
            word_fold(s, token_start, p, &mut current, &mut state);
        }
        if prev == META && ch == b'#' {
            token_start = p;
        }
        if prev == META && word(ch as i32) && !word(ch_next as i32) {
            let token = s.range(token_start, p + 1, 100, true);
            if token == b"#beginsection" {
                current += 1;
            } else if token == b"#endsection" {
                current = (current - 1).max(0x400);
            }
        }
        if !space(ch as i8 as i32) {
            visible += 1;
        }
        if eol {
            let mut lev = previous;
            if visible == 0 && compact {
                lev |= 0x1000;
            }
            if current > previous && visible > 0 {
                lev |= 0x2000;
            }
            if lev != s.level(line) {
                s.set_level(line, lev);
            }
            s.set_line_state(line, (s.line_state(line) & !0xfff) | state);
            line += 1;
            previous = current;
            visible = 0;
        }
        p += 1;
    }
    s.set_level(
        line,
        previous | if visible == 0 && compact { 0x1000 } else { 0 },
    );
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_dataflex(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_dataflex_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_dataflex(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_dataflex_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 129, // SCLEX_DATAFLEX
    name: c"dataflex",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_dataflex, folder: Some(lexilla_fold_dataflex), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords", c"Scope open", c"Scope close", c"Operators"]),
};
