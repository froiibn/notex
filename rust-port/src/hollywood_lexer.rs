//! Hollywood lexer and folding ported from Lexilla. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexer_support as support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const BLOCK_COMMENT: i32 = 2;
const NUMBER: i32 = 3;
const STRING: i32 = 8;
const BLOCK_STRING: i32 = 9;
const PREPROCESSOR: i32 = 10;
const OPERATOR: i32 = 11;
const IDENTIFIER: i32 = 12;
const CONSTANT: i32 = 13;
const HEX_NUMBER: i32 = 14;
const FOLD_MASK: i32 = 0xfff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
fn classification(ch: i32) -> u8 {
    match ch {
        9 | 10 | 13 | 32 => 1,
        33 | 36 | 46 => 4,
        48..=57 => 28,
        65..=70 | 97..=102 => 84,
        71..=90 | 103..=122 | 95 => 68,
        37..=45 | 47 | 58..=63 | 91..=94 | 96 | 123..=126 => 2,
        _ => 0,
    }
}
fn identifier(ch: i32) -> bool {
    classification(ch) & 4 != 0
}
fn digit(ch: i32) -> bool {
    classification(ch) & 8 != 0
}
fn hex(ch: i32) -> bool {
    classification(ch) & 16 != 0
}
fn space(ch: i32) -> bool {
    classification(ch) & 1 != 0
}

#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_hollywood_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(accessor);
    source.start_at(start);
    let mut sc = Context::new(source, start, length, init);
    let mut in_string = false;
    loop {
        if sc.at_line_start {
            in_string = false;
        }
        if sc.ch == 34 && sc.ch_prev != 92 {
            in_string = !in_string;
        }
        match sc.state {
            IDENTIFIER if !identifier(sc.ch) => {
                let token = sc.current(100, true);
                for slot in 0..4 {
                    if keyword(words, slot, &token) {
                        sc.change_state(4 + slot as i32);
                    }
                }
                sc.set_state(DEFAULT);
            }
            OPERATOR => sc.set_state(DEFAULT),
            PREPROCESSOR | CONSTANT if !identifier(sc.ch) => sc.set_state(DEFAULT),
            NUMBER if !digit(sc.ch) && sc.ch != 46 => sc.set_state(DEFAULT),
            HEX_NUMBER if !hex(sc.ch) => sc.set_state(DEFAULT),
            STRING => {
                if sc.ch == 34 {
                    sc.forward_set_state(DEFAULT);
                }
                if sc.at_line_end {
                    sc.set_state(DEFAULT);
                }
            }
            COMMENT if sc.at_line_end => sc.set_state(DEFAULT),
            BLOCK_COMMENT if sc.matches(b"*/") && !in_string => {
                sc.forward(1);
                sc.forward_set_state(DEFAULT);
            }
            BLOCK_STRING if sc.matches(b"]]") && !in_string => {
                sc.forward(1);
                sc.forward_set_state(DEFAULT);
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.ch == 59 {
                sc.set_state(COMMENT);
            } else if sc.matches(b"/*") {
                sc.set_state(BLOCK_COMMENT);
                sc.forward(1);
            } else if sc.matches(b"[[") {
                sc.set_state(BLOCK_STRING);
                sc.forward(1);
            } else if sc.ch == 34 {
                sc.set_state(STRING);
            } else if sc.ch == 36 {
                sc.set_state(HEX_NUMBER);
            } else if sc.matches(b"0x") || sc.matches(b"0X") {
                sc.set_state(HEX_NUMBER);
                sc.forward(1);
            } else if sc.ch == 46 && (48..=57).contains(&sc.ch_next) {
                sc.set_state(NUMBER);
                sc.forward(1);
            } else if digit(sc.ch) {
                sc.set_state(NUMBER);
            } else if sc.ch == 35 {
                sc.set_state(CONSTANT);
            } else if sc.ch == 64 {
                sc.set_state(PREPROCESSOR);
            } else if classification(sc.ch) & 2 != 0 {
                sc.set_state(OPERATOR);
            } else if identifier(sc.ch) {
                sc.set_state(IDENTIFIER);
            }
        }
        if !sc.more {
            break;
        }
        sc.forward(1);
    }
    sc.complete();
}

#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_hollywood_fold(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    enabled: bool,
    compact: bool,
) {
    if !enabled {
        return;
    }
    let source = Source(accessor);
    let mut line = source.line(start as isize);
    let mut previous = source.level(line) & FOLD_MASK;
    let mut level = previous;
    let mut visible = 0;
    let mut done = false;
    let mut token = Vec::new();
    for position in start..start + length {
        let ch = source.byte(position as isize, 0);
        if !done {
            if !token.is_empty() {
                if !identifier(ch as i32) {
                    if token == b"function" {
                        level += 1;
                    } else if token == b"endfunction" {
                        level -= 1;
                    }
                    done = true;
                } else if token.len() < 255 {
                    token.push(ch.to_ascii_lowercase());
                }
            } else if !space(ch as i32) {
                if source.style(position as isize) != BLOCK_COMMENT && identifier(ch as i32) {
                    token.push(ch.to_ascii_lowercase());
                } else {
                    done = true;
                }
            }
        }
        if ch == b'\n' || (ch == b'\r' && source.byte(position as isize + 1, 0) != b'\n') {
            let mut current = previous;
            if visible == 0 && compact {
                current |= FOLD_WHITE;
            }
            if level > previous && visible > 0 {
                current |= FOLD_HEADER;
            }
            if current != source.level(line) {
                source.set_level(line, current);
            }
            line += 1;
            previous = level;
            visible = 0;
            done = false;
            token.clear();
        }
        if !space(ch as i32) {
            visible += 1;
        }
    }
    source.set_level(line, previous | (source.level(line) & !FOLD_MASK));
}
