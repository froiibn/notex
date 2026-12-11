//! Motorola S-Record, Intel HEX and Tektronix extended HEX ports from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source};
const DEFAULT: i32 = 0;
const START: i32 = 1;
const TYPE: i32 = 2;
const UNKNOWN_TYPE: i32 = 3;
const COUNT: i32 = 4;
const WRONG_COUNT: i32 = 5;
const NO_ADDRESS: i32 = 6;
const DATA_ADDRESS: i32 = 7;
const RECORD_COUNT: i32 = 8;
const START_ADDRESS: i32 = 9;
const UNKNOWN_ADDRESS: i32 = 10;
const EXTENDED: i32 = 11;
const ODD: i32 = 12;
const EVEN: i32 = 13;
const UNKNOWN_DATA: i32 = 14;
const EMPTY: i32 = 15;
const CHECKSUM: i32 = 16;
const WRONG_CHECKSUM: i32 = 17;
const GARBAGE: i32 = 18;
fn newline(ch: u8) -> bool {
    matches!(ch, 10 | 13)
}
fn nibble(ch: u8) -> i32 {
    match ch {
        b'0'..=b'9' => (ch - b'0') as i32,
        b'A'..=b'F' => (ch - b'A' + 10) as i32,
        b'a'..=b'f' => (ch - b'a' + 10) as i32,
        _ => -1,
    }
}
fn hex(s: Source, p: isize) -> i32 {
    let a = nibble(s.byte(p, 32));
    let b = nibble(s.byte(p + 1, 32));
    if a < 0 || b < 0 { -1 } else { a * 16 + b }
}
fn forward(sc: &mut Context, n: isize) -> bool {
    for _ in 0..n {
        if sc.at_line_end {
            sc.set_state(DEFAULT);
            sc.forward(1);
            return false;
        }
        sc.forward(1);
    }
    true
}
fn byte_count(s: Source, start: isize, uncounted: isize) -> isize {
    let mut p = start;
    while !newline(s.byte(p, 10)) {
        p += 1;
    }
    let count = p - start - uncounted;
    (if count >= 0 { count + 1 } else { count }) / 2
}
fn checksum(s: Source, start: isize, count: isize, twos: bool) -> i32 {
    let mut value = 0;
    let mut p = start;
    while p < start + count {
        let v = hex(s, p);
        if v < 0 {
            return v;
        }
        value += v;
        p += 2;
    }
    if twos { -value & 255 } else { !value & 255 }
}
fn rec_start(s: Source, mut p: isize, marker: u8) -> isize {
    // Valid partial styles always refer to an earlier marker; keep malformed requests bounded.
    while p >= 0 && s.byte(p, 32) != marker {
        p -= 1;
    }
    p.max(0)
}
fn s_count(s: Source, start: isize) -> i32 {
    hex(s, start + 2).max(0)
}
fn s_address_size(s: Source, start: isize) -> isize {
    match s.byte(start + 1, 32) {
        b'0' | b'1' | b'5' | b'9' => 2,
        b'2' | b'6' | b'8' => 3,
        b'3' | b'7' => 4,
        _ => 0,
    }
}
fn s_address(s: Source, start: isize) -> i32 {
    match s.byte(start + 1, 32) {
        b'0' => NO_ADDRESS,
        b'1' | b'2' | b'3' => DATA_ADDRESS,
        b'5' | b'6' => RECORD_COUNT,
        b'7' | b'8' | b'9' => START_ADDRESS,
        _ => UNKNOWN_ADDRESS,
    }
}
fn s_data(s: Source, start: isize) -> i32 {
    match s.byte(start + 1, 32) {
        b'0' | b'1' | b'2' | b'3' => ODD,
        b'5' | b'6' | b'7' | b'8' | b'9' => EMPTY,
        _ => UNKNOWN_DATA,
    }
}
fn s_required(s: Source, start: isize) -> isize {
    if matches!(s.byte(start + 1, 32), b'5' | b'6' | b'7' | b'8' | b'9') {
        0
    } else {
        s_count(s, start) as isize - s_address_size(s, start) - 1
    }
}
fn i_count(s: Source, start: isize) -> i32 {
    hex(s, start + 1).max(0)
}
fn i_address(s: Source, start: isize) -> i32 {
    if s.line(start) != s.line(start + 7) {
        return UNKNOWN_ADDRESS;
    }
    match hex(s, start + 7) {
        0 => DATA_ADDRESS,
        1..=5 => NO_ADDRESS,
        _ => UNKNOWN_ADDRESS,
    }
}
fn i_data(s: Source, start: isize) -> i32 {
    match hex(s, start + 7) {
        0 => ODD,
        1 => EMPTY,
        2 | 4 => EXTENDED,
        3 | 5 => START_ADDRESS,
        _ => UNKNOWN_DATA,
    }
}
fn i_required(s: Source, start: isize) -> isize {
    match hex(s, start + 7) {
        1 => 0,
        2 | 4 => 2,
        3 | 5 => 4,
        _ => i_count(s, start) as isize,
    }
}
fn t_count(s: Source, start: isize) -> i32 {
    hex(s, start + 1).max(0)
}
fn t_address(s: Source, start: isize) -> i32 {
    match s.byte(start + 3, 32) {
        b'6' => DATA_ADDRESS,
        b'8' => START_ADDRESS,
        _ => UNKNOWN_ADDRESS,
    }
}
fn t_checksum(s: Source, start: isize) -> i32 {
    let length = t_count(s, start) as isize;
    let mut result = nibble(s.byte(start + 1, 32))
        + nibble(s.byte(start + 2, 32))
        + nibble(s.byte(start + 3, 32));
    for p in start + 6..=start + length {
        let v = nibble(s.byte(p, 32));
        if v < 0 {
            return v;
        }
        result += v;
    }
    result & 255
}
fn data(sc: &mut Context, count: isize) {
    for i in 0..count {
        if i & 3 == 0 {
            sc.set_state(ODD);
        } else if i & 3 == 2 {
            sc.set_state(EVEN);
        }
        if !forward(sc, 1) {
            break;
        }
    }
}
fn set_checksum(sc: &mut Context, a: i32, b: i32) {
    sc.set_state(if a != b || a < 0 || b < 0 {
        WRONG_CHECKSUM
    } else {
        CHECKSUM
    });
    forward(sc, 2);
}
unsafe fn notex_hex_lex(
    raw: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
    kind: i32,
) {
    let s = Source(raw);
    let mut sc = Context::new(s, start, length, init);
    while sc.more {
        let p = sc.current_pos as isize;
        if kind == 0 {
            match sc.state {
                DEFAULT => {
                    if sc.at_line_start && sc.ch == 83 {
                        sc.set_state(START);
                    }
                    forward(&mut sc, 1);
                }
                START => {
                    let address = s_address(s, p - 1);
                    sc.set_state(if address == UNKNOWN_ADDRESS {
                        UNKNOWN_TYPE
                    } else {
                        TYPE
                    });
                    forward(&mut sc, 1);
                }
                TYPE | UNKNOWN_TYPE => {
                    let rec = p - 2;
                    let count = s_count(s, rec) as isize;
                    let required = s_address_size(s, rec) + s_required(s, rec) + 1;
                    sc.set_state(if count == byte_count(s, rec, 4) && count == required {
                        COUNT
                    } else {
                        WRONG_COUNT
                    });
                    forward(&mut sc, 2);
                }
                COUNT | WRONG_COUNT => {
                    let rec = p - 4;
                    sc.set_state(s_address(s, rec));
                    forward(&mut sc, s_address_size(s, rec) * 2);
                }
                NO_ADDRESS | DATA_ADDRESS | RECORD_COUNT | START_ADDRESS | UNKNOWN_ADDRESS => {
                    let rec = rec_start(s, p, b'S');
                    let style = s_data(s, rec);
                    let size = s_required(s, rec);
                    sc.set_state(style);
                    if style == ODD {
                        data(&mut sc, size * 2);
                    } else {
                        forward(&mut sc, size * 2);
                    }
                }
                ODD | EVEN | EMPTY | UNKNOWN_DATA => {
                    let rec = rec_start(s, p, b'S');
                    let count = s_count(s, rec) as isize;
                    set_checksum(
                        &mut sc,
                        checksum(s, rec + 2, count * 2, false),
                        hex(s, rec + 2 + count * 2),
                    );
                }
                CHECKSUM | WRONG_CHECKSUM | GARBAGE => {
                    sc.set_state(GARBAGE);
                    forward(&mut sc, 1);
                }
                _ => sc.set_state(DEFAULT),
            }
        } else if kind == 1 {
            match sc.state {
                DEFAULT => {
                    if sc.at_line_start && sc.ch == 58 {
                        sc.set_state(START);
                    }
                    forward(&mut sc, 1);
                }
                START => {
                    let rec = p - 1;
                    let count = i_count(s, rec) as isize;
                    sc.set_state(
                        if count == byte_count(s, rec, 11) && count == i_required(s, rec) {
                            COUNT
                        } else {
                            WRONG_COUNT
                        },
                    );
                    forward(&mut sc, 2);
                }
                COUNT | WRONG_COUNT => {
                    sc.set_state(i_address(s, p - 3));
                    forward(&mut sc, 4);
                }
                NO_ADDRESS | DATA_ADDRESS | UNKNOWN_ADDRESS => {
                    sc.set_state(if i_address(s, p - 7) == UNKNOWN_ADDRESS {
                        UNKNOWN_TYPE
                    } else {
                        TYPE
                    });
                    forward(&mut sc, 2);
                }
                TYPE | UNKNOWN_TYPE => {
                    let rec = p - 9;
                    let style = i_data(s, rec);
                    let size = i_required(s, rec);
                    sc.set_state(style);
                    if style == ODD {
                        data(&mut sc, size * 2);
                    } else {
                        forward(&mut sc, size * 2);
                    }
                }
                ODD | EVEN | EMPTY | EXTENDED | START_ADDRESS | UNKNOWN_DATA => {
                    let rec = rec_start(s, p, b':');
                    let count = i_count(s, rec) as isize;
                    set_checksum(
                        &mut sc,
                        checksum(s, rec + 1, 8 + count * 2, true),
                        hex(s, rec + 9 + count * 2),
                    );
                }
                CHECKSUM | WRONG_CHECKSUM | GARBAGE => {
                    sc.set_state(GARBAGE);
                    forward(&mut sc, 1);
                }
                _ => sc.set_state(DEFAULT),
            }
        } else {
            match sc.state {
                DEFAULT => {
                    if sc.at_line_start && sc.ch == 37 {
                        sc.set_state(START);
                    }
                    forward(&mut sc, 1);
                }
                START => {
                    let rec = p - 1;
                    let mut end = rec + 1;
                    while !newline(s.byte(end, 10)) {
                        end += 1;
                    }
                    sc.set_state(if t_count(s, rec) as isize == end - (rec + 1) {
                        COUNT
                    } else {
                        WRONG_COUNT
                    });
                    forward(&mut sc, 2);
                }
                COUNT | WRONG_COUNT => {
                    sc.set_state(if t_address(s, p - 3) == UNKNOWN_ADDRESS {
                        UNKNOWN_TYPE
                    } else {
                        TYPE
                    });
                    forward(&mut sc, 1);
                }
                TYPE | UNKNOWN_TYPE => {
                    let rec = p - 4;
                    set_checksum(&mut sc, t_checksum(s, rec), hex(s, rec + 4));
                }
                CHECKSUM | WRONG_CHECKSUM => {
                    sc.set_state(t_address(s, p - 6));
                    forward(&mut sc, 9);
                }
                DATA_ADDRESS | START_ADDRESS | UNKNOWN_ADDRESS => {
                    let rec = p - 15;
                    let count = t_count(s, rec) - 14;
                    sc.set_state(ODD);
                    data(&mut sc, count as isize);
                }
                ODD | EVEN | GARBAGE => {
                    sc.set_state(GARBAGE);
                    forward(&mut sc, 1);
                }
                _ => sc.set_state(DEFAULT),
            }
        }
    }
    sc.complete();
}
unsafe fn notex_ihex_fold(raw: *mut c_void, start: usize, length: usize) {
    let s = Source(raw);
    let end = start + length;
    let mut line = s.line(start as isize);
    let mut current = if line > 0 { s.level(line - 1) } else { 0x400 };
    let mut next_line = s.line_start(line + 1);
    let mut next = 0x400;
    for p in start..end {
        let eol = p as isize == next_line - 1;
        let style = s.style(p as isize);
        if style == EXTENDED {
            next = 0x400 | 0x2000;
        } else if style == DATA_ADDRESS || (style == DEFAULT && p as isize == s.line_start(line)) {
            next = if current & 0x2000 != 0 {
                0x401
            } else {
                current
            };
        }
        if eol || p == end - 1 {
            s.set_level(line, next);
            line += 1;
            next_line = s.line_start(line + 1);
            current = next;
            next = 0x400;
        }
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_srec(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_hex_lex(support::Source::of(styler).0, start, length as usize, init, 0) }
    }
}

fn lexilla_lex_ihex(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_hex_lex(support::Source::of(styler).0, start, length as usize, init, 1) }
    }
}

fn lexilla_lex_tehex(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_hex_lex(support::Source::of(styler).0, start, length as usize, init, 2) }
    }
}

fn lexilla_fold_ihex(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_ihex_fold(support::Source::of(styler).0, start, length as usize) }
    }
}

pub static MODULE_SREC: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 117, // SCLEX_SREC
    name: c"srec",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_srec, folder: None, classes: &[] },
    word_list_descriptions: None,
};

pub static MODULE_IHEX: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 118, // SCLEX_IHEX
    name: c"ihex",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_ihex, folder: Some(lexilla_fold_ihex), classes: &[] },
    word_list_descriptions: None,
};

pub static MODULE_TEHEX: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 119, // SCLEX_TEHEX
    name: c"tehex",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_tehex, folder: None, classes: &[] },
    word_list_descriptions: None,
};
