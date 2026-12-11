//! Modula-2/3 lexical and folding state machines from LexModula.cxx.
//! Copyright Dariusz Knocinski. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const DOXY: i32 = 2;
const DOXYKEY: i32 = 3;
const KEYWORD: i32 = 4;
const RESERVED: i32 = 5;
const NUMBER: i32 = 6;
const BASENUM: i32 = 7;
const FLOAT: i32 = 8;
const STRING: i32 = 9;
const STRSPEC: i32 = 10;
const CHAR: i32 = 11;
const CHARSPEC: i32 = 12;
const PRAGMA: i32 = 14;
const PRGKEY: i32 = 15;
const OPERATOR: i32 = 16;
const BAD: i32 = 17;
fn upper(ch: i32) -> bool {
    (65..=90).contains(&ch)
}
fn lower(ch: i32) -> bool {
    (97..=122).contains(&ch)
}
fn alpha(ch: i32) -> bool {
    upper(ch) || lower(ch)
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn alnum(ch: i32) -> bool {
    alpha(ch) || digit(ch)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn base_digit(ch: i32, base: i32) -> bool {
    if !(48..=102).contains(&ch) {
        return false;
    }
    if base <= 10 {
        ch < 48 + base
    } else {
        ch <= 57 || (65..65 + base - 10).contains(&ch) || (97..97 + base - 10).contains(&ch)
    }
}
fn token(sc: &Context, offset: isize, test: fn(i32) -> bool) -> Vec<u8> {
    let mut text = Vec::new();
    for i in 0..127 {
        let ch = sc.relative(offset + i);
        if !test(ch) {
            break;
        }
        text.push(ch as u8)
    }
    text
}
fn identifier(ch: i32) -> bool {
    alnum(ch) || ch == 95
}
fn escape(sc: &mut Context, words: *const c_void, special: i32) {
    let mut count = 1;
    if base_digit(sc.ch_next, 8) {
        while count < 127 {
            if !base_digit(sc.relative(count + 1), 8) {
                break;
            }
            count += 1
        }
        sc.set_state(if count == 3 { special } else { BAD })
    } else {
        let text = if sc.ch_next == 0 {
            Vec::new()
        } else {
            vec![sc.ch_next as u8]
        };
        sc.set_state(if keyword(words, 4, &text) {
            special
        } else {
            BAD
        })
    }
    sc.forward(count + 1)
}
unsafe fn notex_modula_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
) {
    let mut sc = Context::new(Source(raw), start, length, initial);
    let mut char_pos = 0;
    while sc.more {
        match sc.state {
            DEFAULT => {
                while space(sc.ch) {
                    sc.set_state(DEFAULT);
                    if sc.more { sc.forward(1) } else { break }
                }
                if !sc.more && space(sc.ch) {
                    break;
                }
                if sc.ch == 40 && sc.ch_next == 42 {
                    if sc.relative(2) == 42 {
                        sc.set_state(DOXY);
                        sc.forward(1)
                    } else {
                        sc.set_state(COMMENT)
                    }
                    sc.forward(1)
                } else if alpha(sc.ch) {
                    let text = token(&sc, 0, identifier);
                    let size = text.len();
                    if upper(sc.ch) && upper(sc.ch_next) {
                        if keyword(words, 0, &text) {
                            sc.set_state(KEYWORD);
                            sc.forward(size as isize);
                            sc.set_state(DEFAULT);
                            continue;
                        } else if keyword(words, 1, &text) {
                            sc.set_state(RESERVED);
                            sc.forward(size as isize);
                            sc.set_state(DEFAULT);
                            continue;
                        } else {
                            sc.forward(size as isize);
                            continue;
                        }
                    } else {
                        sc.set_state(DEFAULT);
                        sc.forward(size as isize);
                        continue;
                    }
                } else if digit(sc.ch) {
                    sc.set_state(NUMBER);
                    continue;
                } else if sc.ch == 34 {
                    sc.set_state(STRING)
                } else if sc.ch == 39 {
                    char_pos = sc.current_pos;
                    sc.set_state(CHAR)
                } else if sc.ch == 60 && sc.ch_next == 42 {
                    sc.set_state(PRAGMA);
                    sc.forward(1)
                } else {
                    let pair = vec![sc.ch as u8, sc.ch_next as u8];
                    let single = vec![sc.ch as u8];
                    let length = if !pair.contains(&0) && keyword(words, 2, &pair) {
                        2
                    } else if sc.ch != 0 && keyword(words, 2, &single) {
                        1
                    } else {
                        0
                    };
                    if length > 0 {
                        sc.set_state(OPERATOR);
                        sc.forward(length);
                        sc.set_state(DEFAULT);
                        continue;
                    }
                }
            }
            COMMENT => {
                if sc.ch == 42 && sc.ch_next == 41 {
                    sc.forward(2);
                    sc.set_state(DEFAULT);
                    continue;
                }
            }
            DOXY => {
                if sc.ch == 42 && sc.ch_next == 41 {
                    sc.forward(2);
                    sc.set_state(DEFAULT);
                    continue;
                } else if sc.ch == 64 && lower(sc.ch_next) {
                    let text = token(&sc, 1, |ch| !space(ch));
                    if keyword(words, 5, &text) {
                        sc.set_state(DOXYKEY);
                        sc.forward(text.len() as isize + 1);
                        sc.set_state(DOXY)
                    }
                }
            }
            NUMBER => {
                let mut count = 1;
                while count < 127 && digit(sc.relative(count)) {
                    count += 1
                }
                match sc.relative(count) {
                    95 => {
                        let mut base = 0i32;
                        for i in 0..count {
                            base = base.wrapping_mul(10).wrapping_add(sc.relative(i) - 48)
                        }
                        if !(2..=16).contains(&base) {
                            sc.set_state(BAD)
                        } else {
                            count += 1;
                            let mut size = 0;
                            while size < 127 && base_digit(sc.relative(count + size), 16) {
                                size += 1
                            }
                            for i in 0..size {
                                if !base_digit(sc.relative(count + i), base) {
                                    sc.set_state(BAD);
                                    break;
                                }
                            }
                            count += size
                        }
                        sc.set_state(BASENUM);
                        sc.forward(count);
                        sc.set_state(DEFAULT);
                        continue;
                    }
                    46 => {
                        if sc.relative(count + 1) == 46 {
                            sc.forward(count);
                            sc.set_state(DEFAULT);
                            continue;
                        } else {
                            let mut valid_next = false;
                            count += 1;
                            let mut after = sc.relative(count);
                            if digit(after) {
                                let mut size = 0;
                                while digit(sc.relative(count + size)) {
                                    size += 1
                                }
                                count += size;
                                after = sc.relative(count);
                                if matches!(after, 69 | 101 | 68 | 100 | 88 | 120) {
                                    count += 1;
                                    after = sc.relative(count);
                                    if matches!(after, 43 | 45) {
                                        count += 1
                                    }
                                    after = sc.relative(count);
                                    if digit(after) {
                                        let mut size = 0;
                                        while digit(sc.relative(count + size)) {
                                            size += 1
                                        }
                                        after = sc.relative(count + size);
                                        count += size;
                                        valid_next = true
                                    } else {
                                        sc.set_state(BAD)
                                    }
                                } else {
                                    valid_next = true
                                }
                            } else {
                                sc.set_state(BAD)
                            }
                            if valid_next {
                                if !space(after)
                                    && !matches!(
                                        after,
                                        41 | 62 | 60 | 61 | 35 | 43 | 45 | 42 | 47 | 44 | 59
                                    )
                                {
                                    sc.set_state(BAD)
                                } else {
                                    count -= 1
                                }
                            }
                        }
                        sc.set_state(FLOAT);
                        sc.forward(count);
                        sc.set_state(DEFAULT);
                        continue;
                    }
                    _ => sc.forward(count),
                }
                sc.set_state(DEFAULT);
                continue;
            }
            STRING => {
                if sc.ch == 34 {
                    sc.forward(1);
                    sc.set_state(DEFAULT);
                    continue;
                } else if sc.ch == 92 {
                    escape(&mut sc, words, STRSPEC);
                    sc.set_state(STRING);
                    continue;
                }
            }
            CHAR => {
                if sc.ch == 39 {
                    sc.forward(1);
                    sc.set_state(DEFAULT);
                    continue;
                } else if sc.current_pos - char_pos == 1 {
                    if sc.ch == 92 {
                        escape(&mut sc, words, CHARSPEC);
                        sc.set_state(CHAR);
                        continue;
                    }
                } else {
                    sc.set_state(BAD);
                    sc.forward(1);
                    sc.set_state(CHAR);
                    continue;
                }
            }
            PRAGMA => {
                if sc.ch == 42 && sc.ch_next == 62 {
                    sc.forward(2);
                    sc.set_state(DEFAULT);
                    continue;
                } else if upper(sc.ch) && upper(sc.ch_next) {
                    let text = token(&sc, 0, upper);
                    if keyword(words, 3, &text) {
                        sc.set_state(PRGKEY);
                        sc.forward(text.len() as isize);
                        sc.set_state(PRAGMA);
                        continue;
                    }
                }
            }
            _ => {}
        }
        sc.forward(1)
    }
    sc.complete();
}
fn statement(source: Source, pos: &mut isize, text: &[u8], space_after: bool) -> bool {
    if !source.matches(*pos, text) {
        return false;
    }
    if space_after && !space(i32::from(source.byte(*pos + text.len() as isize, b' '))) {
        return false;
    }
    *pos += text.len() as isize - 1;
    true
}
fn end_semicolon(source: Source, pos: &mut isize, end: isize) -> bool {
    if !source.matches(*pos, b"END") {
        return false;
    }
    let mut offset = 3;
    while space(i32::from(source.byte(*pos + offset, b' '))) {
        offset += 1;
        if *pos + offset >= end {
            return false;
        }
    }
    if source.byte(*pos + offset, b' ') != b';' {
        return false;
    }
    *pos += offset - 1;
    true
}
fn key_ident(source: Source, pos: &mut isize, end: isize, text: &[u8], end_token: u8) -> bool {
    let mut current = *pos;
    if !statement(source, &mut current, text, true) {
        return false;
    }
    current += 1;
    if current >= end || !space(i32::from(source.byte(current, b' '))) {
        return false;
    }
    current += 1;
    if current >= end {
        return false;
    }
    while space(i32::from(source.byte(current, b' '))) {
        current += 1;
        if current >= end {
            return false;
        }
    }
    if !alpha(i32::from(source.byte(current, b' '))) {
        return false;
    }
    current += 1;
    if current >= end {
        return false;
    }
    while identifier(i32::from(source.byte(current, b' '))) {
        current += 1;
        if current >= end {
            return false;
        }
    }
    while space(i32::from(source.byte(current, b' '))) {
        current += 1;
        if current >= end {
            return false;
        }
    }
    if source.byte(current, b' ') != end_token {
        return false;
    }
    *pos = current;
    true
}
fn eol(source: Source, pos: isize) -> bool {
    let ch = source.byte(pos, b' ');
    ch == b'\r' && source.byte(pos + 1, b' ') == b'\n'
        || ch == b'\n' && source.byte(pos - 1, b' ') != b'\r'
}
unsafe fn notex_modula_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    _initial: i32,
) {
    let source = Source(raw);
    let mut line = source.line(start as isize);
    let mut current = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next = current;
    let end = (start + length) as isize;
    let mut pos = start as isize;
    let mut visible = 0;
    while pos < end {
        if !space(i32::from(source.byte(pos, b' '))) {
            visible += 1
        }
        match source.style(pos) {
            COMMENT => {
                if statement(source, &mut pos, b"(*", true) {
                    next += 1
                } else if statement(source, &mut pos, b"*)", true) {
                    next -= 1
                }
            }
            DOXY => {
                if statement(source, &mut pos, b"(**", false) {
                    next += 1
                } else if statement(source, &mut pos, b"*)", true) {
                    next -= 1
                }
            }
            KEYWORD => {
                let mut matched = false;
                for token in [
                    b"IF".as_slice(),
                    b"BEGIN",
                    b"TRY",
                    b"LOOP",
                    b"FOR",
                    b"WHILE",
                    b"REPEAT",
                    b"UNTIL",
                    b"WITH",
                    b"CASE",
                    b"TYPECASE",
                    b"LOCK",
                ] {
                    if statement(source, &mut pos, token, true) {
                        next += if token == b"UNTIL" { -1 } else { 1 };
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    if key_ident(source, &mut pos, end, b"PROCEDURE", b'(') {
                        next += 1
                    } else if key_ident(source, &mut pos, end, b"END", b';') {
                        let mut earlier = line;
                        let mut old = current;
                        while earlier > 0 {
                            let earlier_level = source.level(earlier - 1) >> 16;
                            if earlier_level < old {
                                next -= 1;
                                let mut cursor = source.line_start(earlier);
                                while source.byte(cursor, b'\n') != b'\n' {
                                    if source.byte(cursor, b'\n') == b'P'
                                        && source.style(cursor) == KEYWORD
                                        && key_ident(source, &mut cursor, end, b"PROCEDURE", b'(')
                                    {
                                        break;
                                    }
                                    cursor += 1
                                }
                                old = earlier_level
                            }
                            earlier -= 1
                        }
                    } else if key_ident(source, &mut pos, end, b"END", b'.')
                        || end_semicolon(source, &mut pos, end)
                    {
                        next -= 1
                    } else {
                        while source.style(pos + 1) == KEYWORD {
                            pos += 1
                        }
                    }
                }
            }
            _ => {}
        }
        if eol(source, pos) || pos == end - 1 {
            let mut level = current | (next << 16);
            if visible == 0 {
                level |= 0x1000
            }
            if current < next {
                level |= 0x2000
            }
            if level != source.level(line) {
                source.set_level(line, level)
            }
            line += 1;
            current = next;
            if eol(source, pos) && pos == end - 1 {
                source.set_level(line, current | (current << 16) | 0x1000)
            }
            visible = 0
        }
        pos += 1;
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_modula(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_modula_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_modula(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_modula_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 101, // SCLEX_MODULA
    name: c"modula",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_modula, folder: Some(lexilla_fold_modula), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords", c"ReservedKeywords", c"Operators", c"PragmaKeyswords", c"EscapeCodes", c"DoxygeneKeywords"]),
};
