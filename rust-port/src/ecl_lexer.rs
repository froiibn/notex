//! ECL scanner and folding ported from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE: i32 = 2;
const NUMBER: i32 = 3;
const STRING: i32 = 4;
const WORD0: i32 = 5;
const OP: i32 = 6;
const CHAR: i32 = 7;
const UUID: i32 = 8;
const PRE: i32 = 9;
const IDENT: i32 = 11;
const EOL: i32 = 12;
const VERBATIM: i32 = 13;
const REGEX: i32 = 14;
const LINE_DOC: i32 = 15;
const DOC_KEY: i32 = 17;
const DOC_ERROR: i32 = 18;
const WORD2: i32 = 19;
const DOC: i32 = 23;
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
    alpha(ch) || ch == 95 || ch >= 128
}
fn word(ch: i32) -> bool {
    word_start(ch) || digit(ch) || ch == 46
}
fn space_equiv(style: i32) -> bool {
    matches!(
        style,
        DEFAULT | COMMENT | LINE | LINE_DOC | DOC_KEY | DOC_ERROR | DOC
    )
}
fn doxygen(ch: i32) -> bool {
    (97..=122).contains(&ch) || (0..128).contains(&ch) && b"$@\\&<>#{}[]".contains(&(ch as u8))
}
unsafe fn notex_ecl_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let s = Source(raw);
    let mut prev_non_white = 32;
    let mut visible = 0;
    let mut uuid = false;
    let mut before_doc = DEFAULT;
    let mut continuation = false;
    if init == PRE && s.line(start as isize) > 0 {
        let a = s.byte(start as isize - 1, 0);
        let b = s.byte(start as isize - 2, 0);
        let end = if b == 13 && a == 10 {
            s.byte(start as isize - 3, 0)
        } else if matches!(a, 10 | 13) {
            b
        } else {
            b'!'
        };
        continuation = end == b'\\';
    }
    if start > 0 {
        let mut p = start as isize - 1;
        while p != 0 && space_equiv(s.style(p)) {
            p -= 1;
        }
        if s.style(p) == OP {
            prev_non_white = s.byte(p, 32) as i32;
        }
    }
    let mut sc = Context::new(s, start, length, init);
    while sc.more {
        if sc.at_line_start {
            if sc.state == STRING {
                sc.set_state(STRING);
            }
            visible = 0;
            uuid = false;
        }
        if sc.ch == 92 && matches!(sc.ch_next, 10 | 13) {
            sc.forward(1);
            if sc.ch == 13 && sc.ch_next == 10 {
                sc.forward(1);
            }
            continuation = true;
            sc.forward(1);
            continue;
        }
        match sc.state {
            24..=27 => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                }
            }
            OP => sc.set_state(DEFAULT),
            NUMBER => {
                if !word(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            IDENT => {
                if !word(sc.ch) || sc.ch == 46 {
                    let token = sc.current(1000, true);
                    let mut style = None;
                    for (slot, st) in [(0, WORD0), (1, 16), (2, 19), (4, 21), (5, 22)] {
                        if keyword(words, slot, &token) {
                            if slot == 0 {
                                uuid = token == b"uuid";
                            }
                            style = Some(st);
                            break;
                        }
                    }
                    if style.is_none() {
                        let mut end = token.len();
                        while end > 0 && (token[end - 1].is_ascii_digit() || token[end - 1] == b'_')
                        {
                            end -= 1;
                        }
                        if keyword(words, 3, &token[..end]) {
                            style = Some(20);
                        }
                    }
                    if let Some(st) = style {
                        sc.change_state(st);
                    }
                    sc.set_state(DEFAULT);
                }
            }
            PRE => {
                if (sc.at_line_start && !continuation) || sc.matches(b"/*") || sc.matches(b"//") {
                    sc.set_state(DEFAULT);
                }
            }
            COMMENT | DOC => {
                let style = sc.state;
                if sc.matches(b"*/") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT);
                } else if style == DOC
                    && matches!(sc.ch, 64 | 92)
                    && (space(sc.ch_prev) || sc.ch_prev == 42)
                    && !space(sc.ch_next)
                {
                    before_doc = DOC;
                    sc.set_state(DOC_KEY);
                }
            }
            LINE => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                }
            }
            LINE_DOC => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                } else if matches!(sc.ch, 64 | 92)
                    && (space(sc.ch_prev) || matches!(sc.ch_prev, 47 | 33))
                    && !space(sc.ch_next)
                {
                    before_doc = LINE_DOC;
                    sc.set_state(DOC_KEY);
                }
            }
            DOC_KEY => {
                if before_doc == DOC && sc.matches(b"*/") {
                    sc.change_state(DOC_ERROR);
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT);
                } else if !doxygen(sc.ch) {
                    let token = sc.current(1000, true);
                    if !space(sc.ch) || !keyword(words, 6, token.get(1..).unwrap_or_default()) {
                        sc.change_state(DOC_ERROR);
                    }
                    sc.set_state(before_doc);
                }
            }
            STRING | CHAR => {
                let quote = if sc.state == STRING { 34 } else { 39 };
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
            REGEX => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                } else if sc.ch == 47 {
                    sc.forward(1);
                    while (97..=122).contains(&sc.ch) {
                        sc.forward(1);
                    }
                    sc.set_state(DEFAULT);
                } else if sc.ch == 92 && matches!(sc.ch_next, 92 | 47) {
                    sc.forward(1);
                }
            }
            EOL => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                }
            }
            VERBATIM => {
                if sc.ch == 34 {
                    if sc.ch_next == 34 {
                        sc.forward(1);
                    } else {
                        sc.forward_set_state(DEFAULT);
                    }
                }
            }
            UUID => {
                if matches!(sc.ch, 13 | 10 | 41) {
                    sc.set_state(DEFAULT);
                }
            }
            _ => {}
        }
        let line = s.line(sc.current_pos as isize);
        let line_state = s.line_state(line);
        if sc.state == DEFAULT {
            if line_state != 0 {
                sc.set_state(line_state);
            } else if sc.matches(b"@\"") {
                sc.set_state(VERBATIM);
                sc.forward(1);
            } else if matches!(sc.ch, 117 | 85 | 120 | 88) && sc.ch_next == 39 {
                sc.set_state(CHAR);
                sc.forward(1);
            } else if digit(sc.ch) || (sc.ch == 46 && digit(sc.ch_next)) {
                if uuid {
                    sc.set_state(UUID);
                    uuid = false;
                } else {
                    sc.set_state(NUMBER);
                }
            } else if word_start(sc.ch) || sc.ch == 64 {
                if uuid {
                    sc.set_state(UUID);
                    uuid = false;
                } else {
                    sc.set_state(IDENT);
                }
            } else if sc.matches(b"/*") {
                sc.set_state(if sc.matches(b"/**") || sc.matches(b"/*!") {
                    DOC
                } else {
                    COMMENT
                });
                sc.forward(1);
            } else if sc.matches(b"//") {
                sc.set_state(
                    if (sc.matches(b"///") && !sc.matches(b"////")) || sc.matches(b"//!") {
                        LINE_DOC
                    } else {
                        LINE
                    },
                );
            } else if sc.ch == 47 && matches!(prev_non_white, 40 | 61 | 44) {
                sc.set_state(REGEX);
            } else if sc.ch == 39 {
                sc.set_state(CHAR);
            } else if sc.ch == 35 && visible == 0 {
                sc.set_state(PRE);
                loop {
                    sc.forward(1);
                    if !matches!(sc.ch, 32 | 9) || !sc.more {
                        break;
                    }
                }
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                }
            } else if support::operator(sc.ch as i8 as i32) {
                sc.set_state(OP);
            }
        }
        if !space(sc.ch) && !space_equiv(sc.state) {
            prev_non_white = sc.ch;
            visible += 1;
        }
        continuation = false;
        sc.forward(1);
    }
    sc.complete();
}
fn stream(style: i32) -> bool {
    matches!(style, COMMENT | DOC | DOC_KEY | DOC_ERROR)
}
fn matches(s: Source, p: &mut usize, word: &[u8]) -> bool {
    for (n, &ch) in word.iter().enumerate() {
        if !s.byte((*p + n) as isize, 32).eq_ignore_ascii_case(&ch) {
            return false;
        }
    }
    *p += word.len() - 1;
    true
}
unsafe fn notex_ecl_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let s = Source(raw);
    let end = start + length;
    let mut visible = 0;
    let mut line = s.line(start as isize);
    let mut current = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut minimum = current;
    let mut next = current;
    let mut ch_next = s.byte(start as isize, 32);
    let mut style_next = s.style(start as isize);
    let mut style = init;
    let mut p = start;
    while p < end {
        let ch = ch_next;
        ch_next = s.byte(p as isize + 1, 32);
        let previous = style;
        style = style_next;
        style_next = s.style(p as isize + 1);
        let eol = (ch == 13 && ch_next != 10) || ch == 10;
        if stream(style) {
            if !stream(previous) && previous != LINE_DOC {
                next += 1;
            } else if !stream(style_next) && style_next != LINE_DOC && !eol {
                next -= 1;
            }
        }
        if style == LINE && ch == b'/' && ch_next == b'/' {
            match s.byte(p as isize + 2, 32) {
                b'{' => next += 1,
                b'}' => next -= 1,
                _ => {}
            }
        }
        if style == PRE && ch == b'#' {
            let mut j = p + 1;
            while j < end && matches!(s.byte(j as isize, 32), 9 | 32) {
                j += 1;
            }
            if matches(s, &mut j, b"region") || matches(s, &mut j, b"if") {
                next += 1;
            } else if matches(s, &mut j, b"endregion") || matches(s, &mut j, b"end") {
                next -= 1;
            }
        }
        if style == OP {
            if ch == b'{' {
                minimum = minimum.min(next);
                next += 1;
            } else if ch == b'}' {
                next -= 1;
            }
        }
        if style == WORD2 {
            if [
                b"record".as_slice(),
                b"transform",
                b"type",
                b"function",
                b"module",
                b"service",
                b"interface",
                b"ifblock",
                b"macro",
                b"beginc++",
            ]
            .iter()
            .any(|word| matches(s, &mut p, word))
            {
                next += 1;
            } else if [b"endmacro".as_slice(), b"endc++", b"end"]
                .iter()
                .any(|word| matches(s, &mut p, word))
            {
                next -= 1;
            }
        }
        if eol || p == end - 1 {
            let mut level = minimum | (next << 16);
            if visible == 0 {
                level |= 0x1000;
            }
            if minimum < next {
                level |= 0x2000;
            }
            if level != s.level(line) {
                s.set_level(line, level);
            }
            line += 1;
            current = next;
            minimum = current;
            if eol && p == s.length() - 1 {
                s.set_level(line, (current | (current << 16)) | 0x1000);
            }
            visible = 0;
        }
        if !space(ch as i8 as i32) {
            visible += 1;
        }
        p += 1;
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_ecl(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_ecl_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_ecl(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_ecl_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 105, // SCLEX_ECL
    name: c"ecl",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_ecl, folder: Some(lexilla_fold_ecl), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords"]),
};
