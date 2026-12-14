//! TADS3 strings, embedded expressions/HTML, line state and folding from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const XDEFAULT: i32 = 1;
const PREPROC: i32 = 2;
const BLOCK: i32 = 3;
const LINE: i32 = 4;
const OP: i32 = 5;
const KEYWORD: i32 = 6;
const NUMBER: i32 = 7;
const ID: i32 = 8;
const SINGLE: i32 = 9;
const DOUBLE: i32 = 10;
const XSTRING: i32 = 11;
const DIRECTIVE: i32 = 12;
const PARAM: i32 = 13;
const HTMLTAG: i32 = 14;
const HTML: i32 = 15;
const HTMLSTRING: i32 = 16;
const BRACE: i32 = 20;
const SEEN: i32 = 1 << 12;
const EXPECTID: i32 = 1 << 13;
const EXPECTPUNC: i32 = 1 << 14;
fn eol(ch: i32, next: i32) -> bool {
    (ch == 13 && next != 10) || ch == 10
}
fn alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn white(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn word(ch: i32) -> bool {
    alpha(ch) || digit(ch) || ch == 95
}
fn html_char(ch: i32) -> bool {
    word(ch) || matches!(ch, 45 | 46)
}
fn operator(ch: i32) -> bool {
    (0..128).contains(&ch) && b"={}()[],:;+-*/%?!<>|@&~".contains(&(ch as u8))
}
fn punctuation(ch: i32) -> bool {
    matches!(ch, 58 | 44 | 40 | 41)
}
fn identifier(style: i32) -> bool {
    matches!(style, ID | 17 | 18 | 19)
}
fn space_equivalent(ch: i32, style: i32) -> bool {
    white(ch) || matches!(style, BLOCK | LINE | PREPROC)
}
fn operator_style(style: i32) -> bool {
    matches!(style, OP | BRACE)
}
fn string_transition(a: i32, b: i32) -> bool {
    a != b
        && (matches!(a, SINGLE | XSTRING) || (a == DOUBLE && b != XDEFAULT))
        && !matches!(b, DIRECTIVE | PARAM | HTMLTAG | HTMLSTRING)
}
fn colour_operator(sc: &mut Context) {
    let state = sc.state;
    let ch = sc.ch;
    sc.set_state(if matches!(ch, 123 | 125) { BRACE } else { OP });
    sc.forward_set_state(state);
}
fn html_string(sc: &mut Context, line: &mut i32) {
    let mut end = sc.state;
    let mut quote = sc.ch;
    let mut string = if *line & 1 != 0 { 39 } else { 34 };
    if end == HTMLSTRING {
        if *line & 1 != 0 {
            end = SINGLE;
            string = 39;
        } else if *line & 2 != 0 {
            end = XSTRING;
            string = 34;
        } else {
            end = HTML;
            string = 34;
        }
        quote = if *line & 8 != 0 { 39 } else { 34 };
    } else {
        sc.set_state(HTMLSTRING);
        sc.forward(1);
    }
    if quote == 34 {
        *line &= !8;
    } else {
        *line |= 8;
    }
    while sc.more {
        if eol(sc.ch, sc.ch_next) {
            return;
        }
        if sc.ch == quote {
            sc.forward_set_state(end);
            return;
        }
        if sc.ch == 92 && sc.ch_next == quote {
            sc.forward(2);
            sc.set_state(end);
            return;
        }
        if sc.ch == string {
            sc.set_state(DEFAULT);
            return;
        }
        if sc.matches(b"<<") {
            *line |= 2 | 4;
            sc.set_state(XDEFAULT);
            sc.forward(2);
            return;
        }
        if sc.ch == 92 && (sc.ch_next == quote || sc.ch_next == string || sc.ch_next == 92) {
            sc.forward(2);
        } else {
            sc.forward(1);
        }
    }
}
fn tag_start(sc: &mut Context) {
    sc.set_state(HTMLTAG);
    sc.forward(1);
    if sc.ch == 47 {
        sc.forward(1);
    }
    while html_char(sc.ch) {
        sc.forward(1);
    }
}
fn html_tag(sc: &mut Context, line: &mut i32) {
    let mut end = sc.state;
    let mut quote = 34;
    let mut string = 39;
    match end {
        SINGLE => {
            tag_start(sc);
            sc.set_state(HTML);
            quote = 39;
            string = 34;
        }
        DOUBLE | XSTRING => {
            tag_start(sc);
            sc.set_state(HTML);
        }
        HTML => {
            if *line & 1 != 0 {
                end = SINGLE;
                quote = 39;
                string = 34;
            } else if *line & 2 != 0 {
                end = XSTRING;
            } else {
                end = DOUBLE;
            }
        }
        _ => {}
    }
    while sc.more {
        if eol(sc.ch, sc.ch_next) {
            return;
        }
        if sc.matches(b"/>") {
            sc.set_state(HTMLTAG);
            sc.forward(2);
            sc.set_state(end);
            return;
        }
        if sc.ch == 62 {
            sc.set_state(HTMLTAG);
            sc.forward_set_state(end);
            return;
        }
        if sc.ch == quote {
            sc.set_state(end);
            return;
        }
        if sc.ch == 92 && sc.ch_next == quote {
            sc.forward(1);
            html_string(sc, line);
            if sc.state == XDEFAULT {
                break;
            }
        } else if sc.ch == string {
            html_string(sc, line);
        } else if sc.ch == 61 {
            colour_operator(sc);
        } else {
            sc.forward(1);
        }
    }
}
fn classify(sc: &mut Context, words: *const c_void, end: usize) {
    let state = sc.state;
    sc.set_state(ID);
    while sc.more && word(sc.ch) {
        sc.forward(1);
    }
    let token = sc.current(250, false);
    if token == b"is" || token == b"not" {
        let mut n = 1;
        while n + sc.current_pos < end && matches!(sc.relative(n as isize), 9 | 32) {
            n += 1;
        }
        if sc.relative(n as isize) == 105 && sc.relative(n as isize + 1) == 110 {
            sc.forward(n as isize + 2);
            sc.change_state(KEYWORD);
        }
    } else {
        for (slot, style) in [(0, KEYWORD), (3, 19), (2, 18), (1, 17)] {
            if keyword(words, slot, &token) {
                sc.change_state(style);
                break;
            }
        }
    }
    sc.set_state(state);
}
fn parameter(sc: &mut Context, line: &mut i32) {
    let mut end = sc.state;
    let mut quote = 34;
    match end {
        SINGLE => {
            sc.set_state(PARAM);
            sc.forward(1);
            quote = 39;
        }
        DOUBLE | XSTRING => {
            sc.set_state(PARAM);
            sc.forward(1);
        }
        PARAM => {
            if *line & 1 != 0 {
                end = SINGLE;
                quote = 39;
            } else if *line & 2 != 0 {
                end = XSTRING;
            } else {
                end = DOUBLE;
            }
        }
        _ => {}
    }
    while sc.more && sc.ch != 125 && sc.ch != quote {
        if eol(sc.ch, sc.ch_next) {
            return;
        }
        if sc.ch == 92 {
            sc.forward(1);
        }
        sc.forward(1);
    }
    if sc.ch == quote {
        sc.set_state(end);
    } else {
        sc.forward_set_state(end);
    }
}
fn directive(sc: &mut Context, line: &mut i32) {
    let mut init = sc.state;
    let mut quote = 34;
    match init {
        SINGLE => {
            sc.set_state(DIRECTIVE);
            sc.forward(2);
            quote = 39;
        }
        DOUBLE => {
            sc.set_state(DIRECTIVE);
            sc.forward(2);
        }
        DIRECTIVE => {
            if *line & 1 != 0 {
                init = SINGLE;
                quote = 39;
            } else {
                init = DOUBLE;
            }
        }
        _ => {}
    }
    while sc.more && (alpha(sc.ch) || digit(sc.ch) || white(sc.ch) || matches!(sc.ch, 45 | 47)) {
        if eol(sc.ch, sc.ch_next) {
            return;
        }
        sc.forward(1);
    }
    if sc.ch == 62 || !sc.more {
        sc.forward_set_state(init);
    } else if sc.ch == quote {
        sc.set_state(init);
    } else {
        sc.change_state(init);
        sc.forward(1);
    }
}
fn string(sc: &mut Context, line: &mut i32) {
    let mut quote = sc.ch;
    let mut end = sc.state;
    match sc.state {
        DEFAULT | XDEFAULT => {
            if quote == 34 {
                sc.set_state(if sc.state == DEFAULT { DOUBLE } else { XSTRING });
                *line &= !1;
            } else {
                sc.set_state(SINGLE);
                *line |= 1;
            }
            sc.forward(1);
        }
        SINGLE => {
            quote = 39;
            end = if *line & 2 != 0 { XDEFAULT } else { DEFAULT };
        }
        DOUBLE => {
            quote = 34;
            end = DEFAULT;
        }
        XSTRING => {
            quote = 34;
            end = XDEFAULT;
        }
        _ => {}
    }
    while sc.more {
        if eol(sc.ch, sc.ch_next) {
            return;
        }
        if sc.ch == quote {
            sc.forward_set_state(end);
            return;
        }
        if sc.state == DOUBLE && sc.matches(b"<<") {
            *line |= 2;
            sc.set_state(XDEFAULT);
            sc.forward(2);
            return;
        }
        if sc.ch == 92 && (sc.ch_next == quote || sc.ch_next == 92) {
            sc.forward(2);
        } else if sc.ch == 123 {
            parameter(sc, line);
        } else if sc.matches(b"<.") {
            directive(sc, line);
        } else if sc.ch == 60 {
            html_tag(sc, line);
            if sc.state == XDEFAULT {
                return;
            }
        } else {
            sc.forward(1);
        }
    }
}
fn comment(sc: &mut Context, end: i32) {
    sc.set_state(BLOCK);
    while sc.more {
        if eol(sc.ch, sc.ch_next) {
            return;
        }
        if sc.matches(b"*/") {
            sc.forward(2);
            sc.set_state(end);
            return;
        }
        sc.forward(1);
    }
}
fn to_eol(sc: &mut Context, init: i32, end: i32) {
    sc.set_state(init);
    while sc.more {
        if sc.ch == 92 {
            sc.forward(1);
            if sc.ch == 13 && sc.ch_next == 10 {
                sc.forward(1);
                return;
            }
            if eol(sc.ch, sc.ch_next) {
                return;
            }
        }
        if eol(sc.ch, sc.ch_next) {
            sc.set_state(end);
            return;
        }
        sc.forward(1);
    }
}
fn number(sc: &mut Context) {
    let end = sc.state;
    let mut hex = false;
    let mut seen_e = false;
    let mut dot = sc.ch == 46;
    sc.set_state(NUMBER);
    if sc.more {
        sc.forward(1);
    }
    if sc.ch_prev == 48 && matches!(sc.ch, 88 | 120) {
        hex = true;
        sc.forward(1);
    }
    while sc.more {
        if hex {
            if !(digit(sc.ch) || (65..=70).contains(&sc.ch) || (97..=102).contains(&sc.ch)) {
                break;
            }
        } else if !digit(sc.ch) {
            if !seen_e && matches!(sc.ch, 69 | 101) {
                seen_e = true;
                dot = true;
                if matches!(sc.ch_next, 43 | 45) {
                    sc.forward(1);
                }
            } else if !dot && sc.ch == 46 {
                dot = true;
            } else {
                break;
            }
        }
        sc.forward(1);
    }
    sc.set_state(end);
}
unsafe fn notex_tads3_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(accessor);
    let mut visible = 0;
    let mut brackets = 0;
    let mut current = source.line(start as isize);
    let mut line = if current > 0 {
        source.line_state(current - 1)
    } else {
        0
    };
    let mut sc = Context::new(source, start, length, init);
    while sc.more {
        if eol(sc.ch, sc.ch_next) {
            source.set_line_state(current, line);
            current += 1;
            visible = 0;
            sc.forward(1);
            if sc.ch == 10 {
                sc.forward(1);
            }
        }
        match sc.state {
            PREPROC | LINE => {
                let state = sc.state;
                to_eol(
                    &mut sc,
                    state,
                    if line & 2 != 0 { XDEFAULT } else { DEFAULT },
                );
            }
            SINGLE | DOUBLE | XSTRING => {
                string(&mut sc, &mut line);
                visible += 1;
            }
            PARAM => parameter(&mut sc, &mut line),
            DIRECTIVE => directive(&mut sc, &mut line),
            HTML => html_tag(&mut sc, &mut line),
            HTMLSTRING => html_string(&mut sc, &mut line),
            BLOCK => comment(&mut sc, if line & 2 != 0 { XDEFAULT } else { DEFAULT }),
            DEFAULT | XDEFAULT => {
                if matches!(sc.ch, 9 | 32) {
                    sc.forward(1);
                } else if sc.ch == 35 && visible == 0 {
                    let end = sc.state;
                    to_eol(&mut sc, PREPROC, end);
                } else if sc.matches(b"/*") {
                    let end = sc.state;
                    comment(&mut sc, end);
                    visible += 1;
                } else if sc.matches(b"//") {
                    let end = sc.state;
                    to_eol(&mut sc, LINE, end);
                } else if matches!(sc.ch, 34 | 39) {
                    if sc.ch == 34 {
                        brackets = 0;
                    }
                    string(&mut sc, &mut line);
                    visible += 1;
                } else if sc.state == XDEFAULT && brackets == 0 && sc.matches(b">>") {
                    sc.forward(2);
                    sc.set_state(DOUBLE);
                    if line & 4 != 0 {
                        sc.set_state(HTMLSTRING);
                    }
                    line &= !(1 | 2 | 4);
                } else if operator(sc.ch) {
                    if sc.state == XDEFAULT {
                        if sc.ch == 40 {
                            brackets += 1;
                        } else if sc.ch == 41 && brackets > 0 {
                            brackets -= 1;
                        }
                    }
                    colour_operator(&mut sc);
                    visible += 1;
                } else if digit(sc.ch) || (!digit(sc.ch_prev) && sc.ch == 46 && digit(sc.ch_next)) {
                    number(&mut sc);
                    visible += 1;
                } else if alpha(sc.ch) || sc.ch == 95 {
                    classify(&mut sc, words, start + length);
                    visible += 1;
                } else if sc.matches(b"...") {
                    sc.set_state(ID);
                    sc.forward(3);
                    sc.set_state(DEFAULT);
                } else {
                    sc.forward(1);
                    visible += 1;
                }
            }
            _ => {
                sc.set_state(DEFAULT);
                sc.forward(1);
            }
        }
    }
    sc.complete();
}
fn peek(source: Source, start: usize, end: usize) -> u8 {
    for i in start..end {
        let style = source.style(i as isize);
        let ch = source.byte(i as isize, 0) as i32;
        if !space_equivalent(ch, style) {
            return if identifier(style) {
                b'a'
            } else if punctuation(ch) {
                b':'
            } else if ch == 123 {
                b'{'
            } else {
                b'*'
            };
        }
    }
    b' '
}
unsafe fn notex_tads3_fold(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(accessor);
    let end = start + length;
    let mut line = source.line(start as isize);
    let mut level = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        0x400
    };
    let (mut seen, mut expect_id, mut expect_punc) =
        (level & SEEN, level & EXPECTID, level & EXPECTPUNC);
    level &= 0xfff;
    let mut minimum = level;
    let mut next_level = level;
    let mut next = source.byte(start as isize, 0) as i32;
    let mut next_style = source.style(start as isize);
    let mut style = init;
    let mut ch = next;
    let mut previous = style;
    let mut redo = false;
    let mut i = start;
    while i < end {
        if redo {
            redo = false;
            i = i.wrapping_sub(1);
        } else {
            ch = next;
            next = source.byte(i as isize + 1, 0) as i32;
            previous = style;
            style = next_style;
            next_style = source.style(i as isize + 1);
        }
        let at_eol = eol(ch, next);
        if next_level == 0x400 {
            if space_equivalent(ch, style) {
                if expect_punc != 0 {
                    expect_id = 0;
                }
                if style == BLOCK {
                    next_level += 1;
                }
            } else if ch == 123 {
                next_level += 1;
                seen = 0;
            } else if matches!(ch, 39 | 34 | 91) {
                next_level += 1;
                if seen != 0 {
                    redo = true;
                }
            } else if ch == 59 {
                seen = 0;
                expect_id = 0;
                expect_punc = 0;
            } else if expect_id != 0 && expect_punc != 0 {
                if punctuation(ch) {
                    if ch == 41 && peek(source, i + 1, end) != b'{' {
                        next_level += 1;
                    } else {
                        expect_punc = 0;
                    }
                } else if !identifier(style) {
                    next_level += 1;
                }
            } else if expect_id != 0 && expect_punc == 0 {
                if !identifier(style) {
                    next_level += 1;
                } else {
                    expect_punc = EXPECTPUNC;
                }
            } else if expect_id == 0 && expect_punc != 0 {
                if !punctuation(ch) || (ch == 41 && peek(source, i + 1, end) != b'{') {
                    next_level += 1;
                } else {
                    expect_id = EXPECTID;
                    expect_punc = 0;
                }
            } else if identifier(style) {
                seen = SEEN;
                expect_id = EXPECTID;
                expect_punc = EXPECTPUNC;
            }
            if next_level != 0x400 && style != BLOCK {
                expect_id = 0;
                expect_punc = 0;
            }
        } else if next_level == 0x401 && seen != 0 && ch == 59 && operator_style(style) {
            next_level -= 1;
            seen = 0;
        } else if style == BLOCK {
            if previous != BLOCK {
                next_level += 1;
            } else if next_style != BLOCK && !at_eol {
                next_level -= 1;
            }
        } else if matches!(ch, 39 | 34) {
            if string_transition(style, previous) {
                minimum = minimum.min(next_level);
                next_level += 1;
            } else if string_transition(style, next_style) {
                next_level -= 1;
            }
        } else if operator_style(style) {
            if matches!(ch, 123 | 91) {
                minimum = minimum.min(next_level);
                next_level += 1;
            } else if matches!(ch, 125 | 93) {
                next_level -= 1;
            }
        }
        if at_eol {
            if seen != 0 && next_level == 0x400 {
                match peek(source, i + 1, end) {
                    b'*' => next_level += 1,
                    b'a' if expect_punc != 0 => next_level += 1,
                    b':' if expect_id != 0 => next_level += 1,
                    _ => {}
                }
                if next_level != 0x400 {
                    expect_id = 0;
                    expect_punc = 0;
                }
            }
            let mut lev = minimum | ((next_level | expect_id | expect_punc | seen) << 16);
            if minimum < next_level {
                lev |= 0x2000;
            }
            if lev != source.level(line) {
                source.set_level(line, lev);
            }
            line += 1;
            minimum = next_level;
        }
        i = i.wrapping_add(1);
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_tads3(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_tads3_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_tads3(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_tads3_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 70, // SCLEX_TADS3
    name: c"tads3",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_tads3, folder: Some(lexilla_fold_tads3), classes: &[] },
    word_list_descriptions: Some(&[c"TADS3 Keywords", c"User defined 1", c"User defined 2", c"User defined 3"]),
};
