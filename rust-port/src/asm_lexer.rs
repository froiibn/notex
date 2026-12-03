//! MASM/NASM and GNU assembler scanner and folding ported from Lexilla.
use std::ffi::c_void;
use crate::lexer_support as support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const STRING: i32 = 3;
const OP: i32 = 4;
const IDENT: i32 = 5;
const DIRECTIVE: i32 = 9;
const CHARACTER: i32 = 12;
const EOL: i32 = 13;
const COMMENT_DIRECTIVE: i32 = 15;
const BACKQUOTE: i32 = 16;
fn alnum(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphanumeric()
}
fn word(ch: i32) -> bool {
    alnum(ch) || matches!(ch, 46 | 95 | 63)
}
fn start_word(ch: i32) -> bool {
    alnum(ch) || matches!(ch, 95 | 46 | 37 | 64 | 36 | 63)
}
fn op(ch: i32) -> bool {
    (0..128).contains(&ch) && !alnum(ch) && b"*/-+()=^[]<&>,|~%:".contains(&(ch as u8))
}
fn space(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}
#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_asm_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    mut init: i32,
    comment: i32,
    delimiter: i32,
) {
    if init == EOL {
        init = DEFAULT;
    }
    let mut sc = Context::new(Source(raw), start, length, init);
    while sc.more {
        if sc.at_line_start {
            match sc.state {
                STRING | CHARACTER | BACKQUOTE => {
                    let state = sc.state;
                    sc.set_state(state);
                }
                COMMENT => sc.set_state(DEFAULT),
                _ => {}
            }
        }
        if sc.ch == 92 && matches!(sc.ch_next, 10 | 13) {
            sc.forward(1);
            if sc.ch == 13 && sc.ch_next == 10 {
                sc.forward(1);
            }
            sc.forward(1);
            continue;
        }
        match sc.state {
            OP => {
                if !op(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            NUMBER => {
                if !word(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            IDENT => {
                if !word(sc.ch) {
                    let token = sc.current(100, true);
                    let mut directive = false;
                    for (slot, state) in [(0, 6), (1, 7), (2, 8), (3, DIRECTIVE), (4, 10), (5, 14)]
                    {
                        if keyword(words, slot, &token) {
                            sc.change_state(state);
                            directive = state == DIRECTIVE;
                            break;
                        }
                    }
                    sc.set_state(DEFAULT);
                    if directive && token == b"comment" {
                        while matches!(sc.ch, 9 | 32) && !sc.at_line_end {
                            sc.forward_set_state(DEFAULT);
                        }
                        if sc.ch == delimiter {
                            sc.set_state(COMMENT_DIRECTIVE);
                        }
                    }
                }
            }
            COMMENT_DIRECTIVE => {
                if sc.ch == delimiter {
                    // Native Forward stalls at request end; bound its delimiter scan for incremental calls.
                    while sc.more && sc.current_pos as isize != sc.line_end {
                        sc.forward(1);
                    }
                    sc.set_state(DEFAULT);
                }
            }
            STRING | CHARACTER | BACKQUOTE => {
                let quote = match sc.state {
                    STRING => 34,
                    CHARACTER => 39,
                    _ => 96,
                };
                if sc.ch == 92 {
                    if matches!(sc.ch_next, 34 | 39 | 92) || (quote == 96 && sc.ch_next == 96) {
                        sc.forward(1);
                    }
                } else if sc.ch == quote {
                    sc.forward_set_state(DEFAULT);
                } else if sc.at_line_end {
                    sc.change_state(EOL);
                    sc.forward_set_state(DEFAULT);
                }
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.ch == comment {
                sc.set_state(COMMENT);
            } else if (48..=57).contains(&sc.ch) || (sc.ch == 46 && (48..=57).contains(&sc.ch_next))
            {
                sc.set_state(NUMBER);
            } else if start_word(sc.ch) {
                sc.set_state(IDENT);
            } else if sc.ch == 34 {
                sc.set_state(STRING);
            } else if sc.ch == 39 {
                sc.set_state(CHARACTER);
            } else if sc.ch == 96 {
                sc.set_state(BACKQUOTE);
            } else if op(sc.ch) {
                sc.set_state(OP);
            }
        }
        sc.forward(1);
    }
    sc.complete();
}
fn stream(style: i32) -> bool {
    matches!(style, COMMENT_DIRECTIVE | 11)
}
#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_asm_fold(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
    flags: i32,
    explicit_start: *const u8,
    start_len: usize,
    explicit_end: *const u8,
    end_len: usize,
) {
    if flags & 1 == 0 {
        return;
    }
    let begin = unsafe { std::slice::from_raw_parts(explicit_start, start_len) };
    let finish = unsafe { std::slice::from_raw_parts(explicit_end, end_len) };
    let custom = !begin.is_empty() && !finish.is_empty();
    let s = Source(raw);
    let end = start + length;
    let mut visible = 0;
    let mut line = s.line(start as isize);
    let mut current = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next = current;
    let mut ch_next = s.byte(start as isize, 32);
    let mut style_next = s.style(start as isize);
    let mut style = init;
    let mut word = Vec::new();
    for p in start..end {
        let ch = ch_next;
        ch_next = s.byte(p as isize + 1, 32);
        let previous = style;
        style = style_next;
        style_next = s.style(p as isize + 1);
        let eol = (ch == 13 && ch_next != 10) || ch == 10;
        if flags & 4 != 0 && stream(style) {
            if !stream(previous) {
                next += 1;
            } else if !stream(style_next) && !eol {
                next -= 1;
            }
        }
        if flags & 8 != 0 && (style == COMMENT || flags & 16 != 0) {
            if custom {
                if s.matches(p as isize, begin) {
                    next += 1;
                } else if s.matches(p as isize, finish) {
                    next -= 1;
                }
            } else if ch == b';' {
                if ch_next == b'{' {
                    next += 1;
                } else if ch_next == b'}' {
                    next -= 1;
                }
            }
        }
        if flags & 2 != 0 && style == DIRECTIVE {
            word.push(ch.to_ascii_lowercase());
            if style_next != DIRECTIVE {
                if keyword(words, 6, &word) {
                    next += 1;
                } else if keyword(words, 7, &word) {
                    next -= 1;
                }
                word.clear();
            }
        }
        if !space(ch as i8 as i32) {
            visible += 1;
        }
        if eol || p == end - 1 {
            let mut level = current | (next << 16);
            if visible == 0 && flags & 32 != 0 {
                level |= 0x1000;
            }
            if current < next {
                level |= 0x2000;
            }
            if s.level(line) != level {
                s.set_level(line, level);
            }
            line += 1;
            current = next;
            if eol && p == s.length() - 1 {
                s.set_level(line, current | (current << 16) | 0x1000);
            }
            visible = 0;
        }
    }
}
