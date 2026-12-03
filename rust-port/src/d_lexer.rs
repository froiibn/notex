//! D styling and folding ported from LexD.cxx.
//! Copyright Waldemar Augustyn, Udo Lechner and Neil Hodgson.
//! See ../../lexilla/License.txt.

use std::ffi::{CStr, c_char, c_void};
use crate::lexer_support as support;
use support::{Context, Source, keyword, operator};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const DOC_COMMENT: i32 = 3;
const NESTED_COMMENT: i32 = 4;
const NUMBER: i32 = 5;
const WORD: i32 = 6;
const WORD2: i32 = 7;
const TYPEDEF: i32 = 9;
const STRING: i32 = 10;
const STRING_EOL: i32 = 11;
const CHARACTER: i32 = 12;
const OPERATOR: i32 = 13;
const IDENTIFIER: i32 = 14;
const LINE_DOC: i32 = 15;
const DOC_KEYWORD: i32 = 16;
const DOC_ERROR: i32 = 17;
const BACKTICK: i32 = 18;
const RAW: i32 = 19;
const WORD5: i32 = 20;
const WORD6: i32 = 21;
const WORD7: i32 = 22;
const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

fn word_start(ch: i32) -> bool {
    ch >= 128 || ch == 95 || (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn word(ch: i32) -> bool {
    word_start(ch) || (48..=57).contains(&ch)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn doxygen(ch: i32) -> bool {
    (97..=122).contains(&ch) || (0..128).contains(&ch) && b"$@\\&#<>{}[]".contains(&(ch as u8))
}
fn suffix(ch: i32) -> bool {
    matches!(ch, 99 | 119 | 100)
}
fn stream(style: i32) -> bool {
    matches!(style, COMMENT | DOC_COMMENT | DOC_KEYWORD | DOC_ERROR)
}

#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_d_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
    case_sensitive: bool,
) {
    let source = Source(accessor);
    let mut context = Context::new(source, start, length, initial);
    let mut before_doc_keyword = DEFAULT;
    let first_line = source.line(start as isize);
    let mut nesting = if first_line > 0 {
        source.line_state(first_line - 1)
    } else {
        0
    };
    let mut float = false;
    let mut hex = false;
    while context.more {
        if context.at_line_start {
            source.set_line_state(source.line(context.current_pos as isize), nesting);
        }
        match context.state {
            OPERATOR => context.set_state(DEFAULT),
            NUMBER => {
                if (0..128).contains(&context.ch) && word(context.ch) {
                    context.forward(1);
                    continue;
                } else if context.ch == 46 && context.ch_next != 46 && !float {
                    float = true;
                    context.forward(1);
                    continue;
                } else if matches!(context.ch, 43 | 45)
                    && ((!hex && matches!(context.ch_prev, 101 | 69))
                        || matches!(context.ch_prev, 112 | 80))
                {
                    context.forward(1);
                    continue;
                } else {
                    context.set_state(DEFAULT);
                }
            }
            IDENTIFIER if !word(context.ch) => {
                let token = context.current(1000, !case_sensitive);
                for (slot, style) in [
                    (0, WORD),
                    (1, WORD2),
                    (3, TYPEDEF),
                    (4, WORD5),
                    (5, WORD6),
                    (6, WORD7),
                ] {
                    if keyword(words, slot, &token) {
                        context.change_state(style);
                        break;
                    }
                }
                context.set_state(DEFAULT);
            }
            COMMENT if context.matches(b"*/") => {
                context.forward(1);
                context.forward_set_state(DEFAULT);
            }
            DOC_COMMENT => {
                if context.matches(b"*/") {
                    context.forward(1);
                    context.forward_set_state(DEFAULT);
                } else if matches!(context.ch, 64 | 92)
                    && (space(context.ch_prev) || context.ch_prev == 42)
                    && !space(context.ch_next)
                {
                    before_doc_keyword = DOC_COMMENT;
                    context.set_state(DOC_KEYWORD);
                }
            }
            LINE_COMMENT if context.at_line_start => context.set_state(DEFAULT),
            LINE_DOC => {
                if context.at_line_start {
                    context.set_state(DEFAULT);
                } else if matches!(context.ch, 64 | 92)
                    && (space(context.ch_prev) || matches!(context.ch_prev, 47 | 33))
                    && !space(context.ch_next)
                {
                    before_doc_keyword = LINE_DOC;
                    context.set_state(DOC_KEYWORD);
                }
            }
            DOC_KEYWORD => {
                if before_doc_keyword == DOC_COMMENT && context.matches(b"*/") {
                    context.change_state(DOC_ERROR);
                    context.forward(1);
                    context.forward_set_state(DEFAULT);
                } else if !doxygen(context.ch) {
                    let token = context.current(100, !case_sensitive);
                    if !space(context.ch) || !keyword(words, 2, token.get(1..).unwrap_or_default())
                    {
                        context.change_state(DOC_ERROR);
                    }
                    context.set_state(before_doc_keyword);
                }
            }
            NESTED_COMMENT => {
                if context.matches(b"+/") {
                    if nesting > 0 {
                        nesting -= 1;
                    }
                    source.set_line_state(source.line(context.current_pos as isize), nesting);
                    context.forward(1);
                    if nesting == 0 {
                        context.forward_set_state(DEFAULT);
                    }
                } else if context.matches(b"/+") {
                    nesting += 1;
                    source.set_line_state(source.line(context.current_pos as isize), nesting);
                    context.forward(1);
                }
            }
            STRING => {
                if context.ch == 92 && matches!(context.ch_next, 34 | 92) {
                    context.forward(1);
                } else if context.ch == 34 {
                    if suffix(context.ch_next) {
                        context.forward(1);
                    }
                    context.forward_set_state(DEFAULT);
                }
            }
            CHARACTER => {
                if context.at_line_end {
                    context.change_state(STRING_EOL);
                } else if context.ch == 92 && matches!(context.ch_next, 39 | 92) {
                    context.forward(1);
                } else if context.ch == 39 {
                    context.forward_set_state(DEFAULT);
                }
            }
            STRING_EOL if context.at_line_start => context.set_state(DEFAULT),
            BACKTICK | RAW => {
                let quote = if context.state == BACKTICK { 96 } else { 34 };
                if context.ch == quote {
                    if suffix(context.ch_next) {
                        context.forward(1);
                    }
                    context.forward_set_state(DEFAULT);
                }
            }
            _ => {}
        }
        if context.state == DEFAULT {
            if (48..=57).contains(&context.ch)
                || context.ch == 46 && (48..=57).contains(&context.ch_next)
            {
                context.set_state(NUMBER);
                float = context.ch == 46;
                hex = context.ch == 48 && matches!(context.ch_next, 120 | 88);
            } else if matches!(context.ch, 114 | 120 | 113) && context.ch_next == 34 {
                context.set_state(RAW);
                context.forward(1);
            } else if word_start(context.ch) || context.ch == 36 {
                context.set_state(IDENTIFIER);
            } else if context.matches(b"/+") {
                nesting += 1;
                source.set_line_state(source.line(context.current_pos as isize), nesting);
                context.set_state(NESTED_COMMENT);
                context.forward(1);
            } else if context.matches(b"/*") {
                context.set_state(if context.matches(b"/**") || context.matches(b"/*!") {
                    DOC_COMMENT
                } else {
                    COMMENT
                });
                context.forward(1);
            } else if context.matches(b"//") {
                context.set_state(
                    if context.matches(b"///") && !context.matches(b"////")
                        || context.matches(b"//!")
                    {
                        LINE_DOC
                    } else {
                        LINE_COMMENT
                    },
                );
            } else if context.ch == 34 {
                context.set_state(STRING);
            } else if context.ch == 39 {
                context.set_state(CHARACTER);
            } else if context.ch == 96 {
                context.set_state(BACKTICK);
            } else if operator(context.ch as u8 as i8 as i32) {
                context.set_state(OPERATOR);
                if context.matches(b"..") {
                    context.forward(1);
                }
            }
        }
        context.forward(1);
    }
    context.complete();
}

#[repr(C)]
pub struct FoldOptions {
    flags: u32,
    start: *const c_char,
    end: *const c_char,
}

#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_d_fold(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    initial: i32,
    options: *const FoldOptions,
) {
    let options = unsafe { &*options };
    let has = |flag| options.flags & flag != 0;
    if !has(1) {
        return;
    }
    let explicit_start = unsafe { CStr::from_ptr(options.start) }.to_bytes();
    let explicit_end = unsafe { CStr::from_ptr(options.end) }.to_bytes();
    let source = Source(accessor);
    let end = start + length;
    let mut visible = 0;
    let mut line = source.line(start as isize);
    let mut level = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut minimum = level;
    let mut next_level = level;
    let mut next_ch = source.byte(start as isize, b' ');
    let mut next_style = source.style(start as isize);
    let mut style = initial;
    for pos in start..end {
        let ch = next_ch;
        next_ch = source.byte(pos as isize + 1, b' ');
        let previous_style = style;
        style = next_style;
        next_style = source.style(pos as isize + 1);
        let at_end = ch == b'\n' || ch == b'\r' && next_ch != b'\n';
        if has(4) && has(8) && stream(style) {
            if !stream(previous_style) {
                next_level += 1;
            } else if !stream(next_style) && !at_end {
                next_level -= 1;
            }
        }
        if has(4) && has(16) && (style == LINE_COMMENT || has(32)) {
            if !explicit_start.is_empty() && !explicit_end.is_empty() {
                if source.matches(pos as isize, explicit_start) {
                    next_level += 1;
                } else if source.matches(pos as isize, explicit_end) {
                    next_level -= 1;
                }
            } else if ch == b'/' && next_ch == b'/' {
                match source.byte(pos as isize + 2, b' ') {
                    b'{' => next_level += 1,
                    b'}' => next_level -= 1,
                    _ => {}
                }
            }
        }
        if has(2) && style == OPERATOR {
            if ch == b'{' {
                minimum = minimum.min(next_level);
                next_level += 1;
            } else if ch == b'}' {
                next_level -= 1;
            }
        }
        if at_end || pos == end - 1 {
            if has(4) && has(8) {
                next_level += source.line_state(line)
                    - if line > 0 {
                        source.line_state(line - 1)
                    } else {
                        0
                    };
            }
            let used = if has(2) && has(128) { minimum } else { level };
            let mut stored = used | next_level.wrapping_shl(16);
            if visible == 0 && has(64) {
                stored |= FOLD_WHITE;
            }
            if used < next_level {
                stored |= FOLD_HEADER;
            }
            if source.level(line) != stored {
                source.set_level(line, stored);
            }
            line += 1;
            level = next_level;
            minimum = level;
            visible = 0;
        }
        if !space(i32::from(ch)) {
            visible += 1;
        }
    }
}
