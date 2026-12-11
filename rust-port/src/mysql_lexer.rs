//! MySQL lexer and folding ported from LexMySQL.cxx.
//! Copyright Neil Hodgson, Anders Karlsson and Mike Lischke.
//! See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword, operator};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const VARIABLE: i32 = 3;
const SYSTEM: i32 = 4;
const KNOWN_SYSTEM: i32 = 5;
const NUMBER: i32 = 6;
const MAJOR: i32 = 7;
const WORD: i32 = 8;
const OBJECT: i32 = 9;
const PROCEDURE: i32 = 10;
const SINGLE: i32 = 12;
const DOUBLE: i32 = 13;
const OPERATOR: i32 = 14;
const FUNCTION: i32 = 15;
const IDENTIFIER: i32 = 16;
const QUOTED: i32 = 17;
const USER1: i32 = 18;
const USER2: i32 = 19;
const USER3: i32 = 20;
const HIDDEN: i32 = 21;
const PLACEHOLDER: i32 = 22;
const ACTIVE: i32 = 0x40;
const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
fn word(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || ch == 95)
}
fn word_start(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphabetic() || ch == 95)
}
fn number(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_digit() || matches!(ch, 69 | 101 | 46 | 45 | 43))
}
fn space(ch: u8) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn active(style: i32) -> i32 {
    if style == HIDDEN {
        ACTIVE
    } else {
        style & ACTIVE
    }
}
fn set_default(sc: &mut Context, active: i32, forward: bool) {
    let style = if active == 0 { DEFAULT } else { HIDDEN };
    if forward {
        sc.forward_set_state(style)
    } else {
        sc.set_state(style)
    }
}
fn classify(sc: &mut Context, words: *const c_void, active: i32) {
    let token = sc.current(sc.length_current() + 1, true);
    for (slot, style) in [
        (0, MAJOR),
        (1, WORD),
        (2, OBJECT),
        (3, FUNCTION),
        (5, PROCEDURE),
        (6, USER1),
        (7, USER2),
        (8, USER3),
    ] {
        if keyword(words, slot, &token) {
            sc.change_state(style | active);
            break;
        }
    }
}
unsafe fn notex_mysql_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
) {
    let source = Source(accessor);
    let mut sc = Context::new(source, start, length, initial & 127);
    let mut active = active(initial);
    while sc.more {
        match sc.state & !ACTIVE {
            OPERATOR => set_default(&mut sc, active, false),
            NUMBER if !number(sc.ch) => set_default(&mut sc, active, false),
            IDENTIFIER if !word(sc.ch) => {
                classify(&mut sc, words, active);
                if sc.state & !ACTIVE == FUNCTION && sc.ch != 40 {
                    sc.change_state(if active > 0 { HIDDEN } else { DEFAULT });
                }
                set_default(&mut sc, active, false);
            }
            VARIABLE if !word(sc.ch) => set_default(&mut sc, active, false),
            SYSTEM if !word(sc.ch) => {
                let token = sc.current(sc.length_current() + 1, true);
                if keyword(words, 4, token.get(2..).unwrap_or_default()) {
                    sc.change_state(KNOWN_SYSTEM | active);
                }
                set_default(&mut sc, active, false);
            }
            QUOTED if sc.ch == 96 => {
                if sc.ch_next == 96 {
                    sc.forward(1)
                } else {
                    set_default(&mut sc, active, true)
                }
            }
            COMMENT if sc.matches(b"*/") => {
                sc.forward(1);
                set_default(&mut sc, active, true);
            }
            LINE_COMMENT if sc.at_line_start => set_default(&mut sc, active, false),
            SINGLE | DOUBLE => {
                let quote = if sc.state & !ACTIVE == SINGLE { 39 } else { 34 };
                if sc.ch == 92 {
                    sc.forward(1)
                } else if sc.ch == quote {
                    if sc.ch_next == quote {
                        sc.forward(1)
                    } else {
                        set_default(&mut sc, active, true)
                    }
                }
            }
            PLACEHOLDER if sc.matches(b"}>") => {
                sc.forward(1);
                set_default(&mut sc, active, true);
            }
            _ => {}
        }
        if sc.state == HIDDEN && sc.matches(b"*/") {
            active = 0;
            sc.forward(1);
            set_default(&mut sc, active, true);
        }
        if matches!(sc.state, DEFAULT | HIDDEN) {
            match sc.ch {
                64 => {
                    if sc.ch_next == 64 {
                        sc.set_state(SYSTEM | active);
                        sc.forward(2)
                    } else {
                        sc.set_state(OPERATOR | active)
                    }
                }
                96 => sc.set_state(QUOTED | active),
                35 => sc.set_state(LINE_COMMENT | active),
                39 => sc.set_state(SINGLE | active),
                34 => sc.set_state(DOUBLE | active),
                _ => {
                    if (48..=57).contains(&sc.ch) || sc.ch == 46 && (48..=57).contains(&sc.ch_next)
                    {
                        sc.set_state(NUMBER | active)
                    } else if word_start(sc.ch) {
                        sc.set_state(IDENTIFIER | active)
                    } else if sc.matches(b"/*") {
                        sc.set_state(COMMENT | active);
                        sc.forward(1);
                        if sc.relative_character(1) == 33 {
                            sc.forward(1);
                            active = ACTIVE;
                            sc.change_state(HIDDEN);
                        }
                    } else if sc.matches(b"<{") {
                        sc.set_state(PLACEHOLDER | active)
                    } else if sc.matches(b"--") {
                        sc.set_state(LINE_COMMENT | active);
                        sc.forward(2);
                        if !matches!(sc.ch, 32 | 10 | 13) {
                            sc.change_state(OPERATOR | active)
                        }
                    } else if operator(sc.ch as u8 as i8 as i32) {
                        sc.set_state(OPERATOR | active)
                    }
                }
            }
        }
        sc.forward(1);
    }
    if sc.state == IDENTIFIER {
        classify(&mut sc, words, active);
        if sc.state == FUNCTION && sc.ch != 40 {
            set_default(&mut sc, active, false);
        }
    }
    sc.complete();
}
fn matches_lower(source: Source, pos: isize, text: &[u8]) -> bool {
    text.iter()
        .enumerate()
        .all(|(i, &ch)| source.byte(pos + i as isize, b' ').to_ascii_lowercase() == ch)
}
unsafe fn notex_mysql_fold(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    initial: i32,
) {
    let source = Source(accessor);
    let comments = source.property("fold.comment", 0) != 0;
    let compact = source.property("fold.compact", 1) != 0;
    let only_begin = source.property("fold.sql.only.begin", 0) != 0;
    let mut visible = 0;
    let mut line = source.line(start as isize);
    let mut level = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut next_level = level;
    let mut next_style = source.style(start as isize);
    let mut style = initial;
    let mut active_state = active(initial);
    let mut end_pending = false;
    let mut when_pending = false;
    let mut elseif_pending = false;
    let mut next_ch = source.byte(start as isize, b' ');
    for pos in start..start + length {
        let previous_style = style;
        let previous_active = active_state;
        style = next_style;
        next_style = source.style(pos as isize + 1);
        active_state = active(style);
        let ch = next_ch;
        next_ch = source.byte(pos as isize + 1, b' ');
        let at_end = ch == b'\n' || ch == b'\r' && next_ch != b'\n';
        match style & !ACTIVE {
            COMMENT => {
                if comments && previous_style & !ACTIVE != COMMENT {
                    next_level += 1;
                }
            }
            LINE_COMMENT => {
                if comments && source.matches(pos as isize, b"--") {
                    let third = source.byte(pos as isize + 2, b' ');
                    let fourth = source.byte(pos as isize + 3, b' ');
                    if third == b'{' || fourth == b'{' {
                        next_level += 1
                    } else if third == b'}' || fourth == b'}' {
                        next_level -= 1
                    }
                }
            }
            HIDDEN => {
                if active_state != previous_active {
                    next_level += 1
                }
            }
            OPERATOR => {
                if end_pending {
                    end_pending = false;
                    next_level = (next_level - 1).max(FOLD_BASE);
                }
                if ch == b'(' {
                    next_level += 1
                } else if ch == b')' {
                    next_level = (next_level - 1).max(FOLD_BASE);
                }
            }
            MAJOR | WORD | FUNCTION | PROCEDURE => {
                if style != previous_style {
                    let found_end = matches_lower(source, pos as isize, b"end");
                    if end_pending {
                        next_level = (next_level - 1).max(FOLD_BASE)
                    } else if !found_end {
                        if matches_lower(source, pos as isize, b"begin") {
                            next_level += 1
                        } else if !only_begin {
                            if [b"while".as_slice(), b"loop", b"repeat", b"case"]
                                .iter()
                                .any(|text| matches_lower(source, pos as isize, text))
                            {
                                next_level += 1
                            } else if matches_lower(source, pos as isize, b"then") {
                                if !elseif_pending && !when_pending {
                                    next_level += 1
                                } else {
                                    elseif_pending = false;
                                    when_pending = false;
                                }
                            } else {
                                if matches_lower(source, pos as isize, b"elseif") {
                                    elseif_pending = true
                                }
                                if matches_lower(source, pos as isize, b"when") {
                                    when_pending = true
                                }
                            }
                        }
                    }
                    end_pending = found_end;
                }
            }
            _ => {
                if !space(ch) && end_pending {
                    next_level = (next_level - 1).max(FOLD_BASE);
                }
            }
        }
        if previous_style & !ACTIVE == COMMENT && style & !ACTIVE != COMMENT {
            next_level = (next_level - 1).max(FOLD_BASE);
        }
        if active_state == 0 && previous_active != 0 {
            next_level = (next_level - 1).max(FOLD_BASE);
        }
        if at_end {
            let mut stored = level | next_level.wrapping_shl(16);
            if visible == 0 && compact {
                stored |= FOLD_WHITE
            }
            if level < next_level {
                stored |= FOLD_HEADER
            }
            if stored != source.level(line) {
                source.set_level(line, stored)
            }
            line += 1;
            level = next_level;
            visible = 0;
        }
        if !space(ch) {
            visible += 1
        }
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_mysql(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_mysql_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_mysql(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_mysql_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 89, // SCLEX_MYSQL
    name: c"mysql",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_mysql, folder: Some(lexilla_fold_mysql), classes: &[] },
    word_list_descriptions: Some(&[c"Major Keywords", c"Keywords", c"Database Objects", c"Functions", c"System Variables", c"Procedure keywords", c"User Keywords 1", c"User Keywords 2", c"User Keywords 3"]),
};
