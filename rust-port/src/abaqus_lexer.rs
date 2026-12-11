//! Abaqus scanner and folding ported from Lexilla. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 3;
const STRING: i32 = 4;
const OP: i32 = 5;
const ERROR: i32 = 7;
const STAR: i32 = 10;
const ARG: i32 = 11;
#[derive(Copy, Clone, PartialEq)]
enum State {
    Keyword,
    Comma,
    Parameter,
    Equal,
    Value,
    Data,
    DataComma,
    Comment,
    Error,
    End,
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn kw(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || matches!(ch, 95 | 32))
}
fn set(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || matches!(ch, 95 | 46 | 45))
}
fn start_value(sc: &mut Context) -> State {
    if digit(sc.ch) || sc.ch == 45 || (sc.ch == 46 && digit(sc.ch_next)) {
        sc.set_state(NUMBER);
        State::Value
    } else if kw(sc.ch) {
        sc.set_state(DEFAULT);
        State::Value
    } else if matches!(sc.ch, 39 | 34) {
        sc.set_state(STRING);
        State::Value
    } else {
        sc.set_state(ERROR);
        State::Error
    }
}
unsafe fn notex_abaqus_lex(
    raw: *mut c_void,
    start: usize,
    length: usize,
    _init: i32,
) {
    let mut sc = Context::new(Source(raw), start, length, DEFAULT);
    let mut state = State::End;
    while sc.more {
        state = match state {
            State::Keyword => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                    State::End
                } else if kw(sc.ch) {
                    State::Keyword
                } else if sc.ch == 44 {
                    sc.set_state(OP);
                    State::Comma
                } else {
                    sc.set_state(ERROR);
                    State::Error
                }
            }
            State::Comma => {
                if kw(sc.ch) {
                    sc.set_state(ARG);
                    State::Parameter
                } else if sc.at_line_end || sc.ch == 44 {
                    State::Comma
                } else if sc.ch == 32 {
                    sc.set_state(DEFAULT);
                    State::Comma
                } else {
                    sc.set_state(ERROR);
                    State::Error
                }
            }
            State::Parameter => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                    State::End
                } else if kw(sc.ch) || sc.ch == 45 {
                    State::Parameter
                } else if sc.ch == 44 {
                    sc.set_state(OP);
                    State::Comma
                } else if sc.ch == 61 {
                    sc.set_state(OP);
                    State::Equal
                } else {
                    sc.set_state(ERROR);
                    State::Error
                }
            }
            State::Equal => {
                if sc.ch == 32 {
                    sc.set_state(DEFAULT);
                    State::Equal
                } else {
                    start_value(&mut sc)
                }
            }
            State::Value | State::Data => {
                let current = state;
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                    State::End
                } else if (set(sc.ch) && sc.state == DEFAULT)
                    || ((digit(sc.ch)
                        || matches!(sc.ch, 46 | 101 | 69)
                        || (matches!(sc.ch, 43 | 45) && matches!(sc.ch_prev, 101 | 69)))
                        && sc.state == NUMBER)
                {
                    current
                } else if sc.state == STRING {
                    if matches!(sc.ch, 39 | 34) {
                        sc.set_state(DEFAULT);
                    }
                    current
                } else if sc.ch == 44 {
                    sc.set_state(OP);
                    if current == State::Value {
                        State::Comma
                    } else {
                        State::DataComma
                    }
                } else {
                    sc.set_state(ERROR);
                    State::Error
                }
            }
            State::DataComma => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                    State::End
                } else if sc.ch == 32 {
                    sc.set_state(DEFAULT);
                    State::DataComma
                } else if sc.ch == 44 {
                    sc.set_state(OP);
                    State::DataComma
                } else {
                    let s = start_value(&mut sc);
                    if s == State::Value { State::Data } else { s }
                }
            }
            State::Comment | State::Error => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                    State::End
                } else {
                    state
                }
            }
            State::End => {
                if sc.at_line_end || sc.ch == 32 {
                    State::End
                } else if sc.ch == 42 {
                    if sc.ch_next == 42 {
                        sc.set_state(COMMENT);
                        State::Comment
                    } else {
                        sc.set_state(STAR);
                        State::Keyword
                    }
                } else if sc.ch == 44 {
                    sc.set_state(OP);
                    State::DataComma
                } else {
                    let s = start_value(&mut sc);
                    if s == State::Value { State::Data } else { s }
                }
            }
        };
        sc.forward(1);
    }
    sc.complete();
}
fn space(ch: u8) -> bool {
    matches!(ch, 9 | 10 | 13 | 32)
}
fn identifier(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, b'*' | b'/' | b'_')
}
fn line_type(s: Source, line: isize) -> i32 {
    let mut p = s.line_start(line);
    let end = if s.line(s.length() as isize - 1) == line {
        s.length() as isize
    } else {
        s.line_start(line + 1) - 1
    };
    while p < end && space(s.byte(p, 32)) {
        p += 1;
    }
    if p >= end {
        return 3;
    }
    if s.byte(p, 32) != b'*' {
        return 1;
    }
    if p == end - 1 {
        return 7;
    }
    if s.byte(p + 1, 32) == b'*' {
        return 8;
    }
    let mut word = vec![b'*'];
    p += 1;
    while p < end && word.len() < 255 {
        let ch = s.byte(p, 32);
        if !space(ch) && !identifier(ch) {
            break;
        }
        if identifier(ch) {
            word.push(ch.to_ascii_lowercase());
        }
        p += 1;
    }
    if [b"*step".as_slice(), b"*part", b"*instance", b"*assembly"].contains(&word.as_slice()) {
        5
    } else if [
        b"*endstep".as_slice(),
        b"*endpart",
        b"*endinstance",
        b"*endassembly",
    ]
    .contains(&word.as_slice())
    {
        6
    } else {
        4
    }
}
fn level(s: Source, line: isize, lev: i32) {
    if line >= 0 && lev >= 0 && s.level(line) != lev {
        s.set_level(line, lev);
    }
}
unsafe fn notex_abaqus_fold(raw: *mut c_void, start: usize, length: usize) {
    let s = Source(raw);
    let first = s.line(start as isize);
    let last = s.line((start + length) as isize - 1);
    let (mut data, mut comment, mut previous, mut previous_type) = (-1, -1, first, 0);
    while previous > 0 {
        previous -= 1;
        previous_type = line_type(s, previous);
        if previous_type & 4 != 0 {
            break;
        }
    }
    let mut lev = s.level(previous) & !0x2000;
    previous = -1;
    for line in first..=last {
        let kind = line_type(s, line);
        if kind == 8 && comment < 0 {
            comment = line;
        }
        if kind == 1 || kind == 3 {
            if data < 0 {
                data = if comment >= 0 { comment } else { line };
            }
            comment = -1;
        }
        if kind & 4 != 0 {
            if comment < 0 {
                comment = line;
            }
            if data < 0 {
                data = comment;
                level(
                    s,
                    previous,
                    if previous_type != 5 {
                        lev
                    } else {
                        lev | 0x2000
                    },
                );
            } else {
                level(s, previous, lev | 0x2000);
            }
            let dat = if previous_type & 4 == 0 { lev } else { lev + 1 };
            for l in data..comment {
                level(s, l, dat);
            }
            if previous_type == 5 {
                lev += 1;
            }
            if previous_type == 6 {
                lev = (lev - 1).max(0);
            }
            for l in comment..line {
                level(s, l, lev);
            }
            comment = -1;
            data = -1;
            previous = line;
            previous_type = kind;
        }
    }
    if comment < 0 {
        comment = last + 1;
    } else {
        for line in last + 1..=s.line(s.length() as isize - 1) {
            let kind = line_type(s, line);
            if kind != 8 {
                if kind & 4 == 0 {
                    comment = last + 1;
                }
                break;
            }
        }
    }
    if data < 0 {
        data = comment;
        level(
            s,
            previous,
            if previous_type != 5 {
                lev
            } else {
                lev | 0x2000
            },
        );
    } else {
        level(s, previous, lev | 0x2000);
    }
    let dat = if previous_type & 4 == 0 { lev } else { lev + 1 };
    for line in data..comment {
        level(s, line, dat);
    }
    if previous_type == 5 {
        lev += 1;
    }
    if previous_type == 6 {
        lev -= 1;
    }
    for line in comment..=last {
        level(s, line, lev);
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_abaqus(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_abaqus_lex(support::Source::of(styler).0, start, length as usize, init) }
    }
}

fn lexilla_fold_abaqus(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_abaqus_fold(support::Source::of(styler).0, start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 84, // SCLEX_ABAQUS
    name: c"abaqus",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_abaqus, folder: Some(lexilla_fold_abaqus), classes: &[] },
    word_list_descriptions: Some(&[c"processors", c"commands", c"slashommands", c"starcommands", c"arguments", c"functions"]),
};
