//! Matlab and Octave lexer/folder ported from Lexilla. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMAND: i32 = 2;
const NUMBER: i32 = 3;
const KEYWORD: i32 = 4;
const STRING: i32 = 5;
const OPERATOR: i32 = 6;
const IDENTIFIER: i32 = 7;
const DOUBLE_STRING: i32 = 8;
const EXPECTING: i32 = 1 << 16;
const CLASS: i32 = 1 << 17;
const ARGUMENTS: i32 = 1 << 18;
const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[derive(Default)]
struct LineState {
    depth: i32,
    fold: i32,
    expecting: i32,
    class: i32,
    arguments: i32,
}
impl LineState {
    fn from_bits(bits: i32) -> Self {
        Self {
            depth: bits & 0xff,
            fold: (bits & 0xff00) >> 8,
            expecting: bits & EXPECTING,
            class: bits & CLASS,
            arguments: bits & ARGUMENTS,
        }
    }
    fn store(&self, source: Source, line: isize) {
        source.set_line_state(
            line,
            (self.depth & 0xff)
                | ((self.fold << 8) & 0xff00)
                | self.expecting
                | self.class
                | self.arguments,
        );
    }
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn alnum(ch: i32) -> bool {
    alpha(ch) || digit(ch)
}
fn comment(ch: i32, matlab: bool) -> bool {
    ch == 37 || (!matlab && ch == 35)
}
fn space_to_eol(source: Source, start: usize) -> bool {
    let end = source.line_start(source.line(start as isize) + 1) - 1;
    (start as isize..end).all(|pos| space(source.byte(pos, 0) as i8 as i32))
}
fn fold_word(token: &[u8]) -> i32 {
    if [
        b"if".as_slice(),
        b"for",
        b"switch",
        b"while",
        b"try",
        b"do",
        b"parfor",
        b"classdef",
        b"spmd",
        b"arguments",
        b"methods",
        b"properties",
        b"events",
        b"function",
    ]
    .contains(&token)
    {
        1
    } else if token.starts_with(b"end") || token == b"until" {
        -1
    } else {
        0
    }
}

unsafe fn notex_matlab_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
    matlab: bool,
) {
    let source = Source(accessor);
    source.start_at(start);
    let mut transpose = false;
    let mut allow_end = 0;
    let mut non_space_column = -1;
    let mut column = 0;
    let mut function_line = false;
    let mut line = source.line(start as isize);
    let mut state = if line > 0 {
        LineState::from_bits(source.line_state(line - 1))
    } else {
        LineState::default()
    };
    let mut sc = Context::new(source, start, length, init);
    while sc.more {
        if sc.at_line_start {
            line = source.line(sc.current_pos as isize);
            state.store(source, line);
            column = 0;
            non_space_column = -1;
            function_line = false;
        }
        if sc.ch_prev == 59 {
            function_line = false;
        }
        if state.expecting != 0
            && !function_line
            && state.arguments == 0
            && !matches!(sc.state, KEYWORD | COMMENT | DEFAULT)
            && !(sc.state == OPERATOR && sc.ch_prev == 59)
        {
            state.expecting = 0;
            state.store(source, line);
        }
        if state.fold == 0 && state.class != 0 {
            state.class = 0;
        }
        if non_space_column == -1 && !space(sc.ch) {
            non_space_column = column;
        }
        match sc.state {
            OPERATOR => {
                if sc.ch_prev == 46 {
                    if matches!(sc.ch, 42 | 47 | 92 | 94) {
                        sc.forward_set_state(DEFAULT);
                        transpose = false;
                    } else if sc.ch == 39 {
                        sc.forward_set_state(DEFAULT);
                        transpose = true;
                    } else if sc.ch == 46 && sc.ch_next == 46 {
                        sc.change_state(COMMENT);
                        transpose = false;
                    } else {
                        sc.set_state(DEFAULT);
                    }
                } else {
                    sc.set_state(DEFAULT);
                }
            }
            KEYWORD => {
                if !alnum(sc.ch) && sc.ch != 95 {
                    let token = sc.current(100, false);
                    let mut not_keyword = false;
                    transpose = false;
                    if keyword(words, 0, &token) {
                        if !function_line && state.arguments == 0 {
                            state.expecting = 0;
                        }
                        if token == b"end" && allow_end != 0 {
                            sc.change_state(NUMBER);
                            not_keyword = true;
                        } else if token == b"end" {
                            state.arguments = 0;
                        } else if token == b"function" {
                            function_line = true;
                            state.expecting = if matlab { EXPECTING } else { 0 };
                        } else if token == b"classdef" {
                            state.class = CLASS;
                        }
                    } else if state.expecting != 0
                        && !function_line
                        && state.arguments == 0
                        && token == b"arguments"
                    {
                        state.arguments = ARGUMENTS;
                    } else {
                        if !function_line && state.arguments == 0 {
                            state.expecting = 0;
                        }
                        if !(state.class != 0
                            && state.fold <= 2
                            && [b"properties".as_slice(), b"methods", b"events"]
                                .contains(&token.as_slice()))
                        {
                            sc.change_state(IDENTIFIER);
                            transpose = true;
                            not_keyword = true;
                        }
                    }
                    sc.set_state(DEFAULT);
                    if !not_keyword {
                        state.fold += fold_word(&token);
                    }
                }
                state.store(source, line);
            }
            NUMBER => {
                if !digit(sc.ch)
                    && sc.ch != 46
                    && !matches!(sc.ch, 101 | 69)
                    && !(matches!(sc.ch, 43 | 45) && matches!(sc.ch_prev, 101 | 69))
                    && !(matches!(sc.ch, 120 | 88) && sc.ch_prev == 48)
                    && !(97..=102).contains(&sc.ch)
                    && !(65..=70).contains(&sc.ch)
                    && !matches!(sc.ch, 115 | 83 | 117 | 85 | 105 | 73 | 106 | 74 | 95)
                {
                    sc.set_state(DEFAULT);
                    transpose = true;
                }
            }
            STRING => {
                if sc.ch == 39 {
                    if sc.ch_next == 39 {
                        sc.forward(1);
                    } else {
                        sc.forward_set_state(DEFAULT);
                    }
                } else if sc.current_pos as isize == sc.line_end {
                    sc.set_state(DEFAULT);
                }
            }
            DOUBLE_STRING => {
                if sc.ch == 92 && !matlab {
                    sc.forward(1);
                } else if sc.ch == 34 {
                    sc.forward_set_state(DEFAULT);
                } else if sc.current_pos as isize == sc.line_end {
                    sc.set_state(DEFAULT);
                }
            }
            COMMAND if sc.at_line_end => {
                sc.set_state(DEFAULT);
                transpose = false;
            }
            COMMENT => {
                if comment(sc.ch, matlab)
                    && sc.ch_next == 125
                    && non_space_column == column
                    && space_to_eol(source, sc.current_pos + 2)
                {
                    if state.depth > 0 {
                        state.depth -= 1;
                    }
                    line = source.line(sc.current_pos as isize);
                    state.store(source, line);
                    sc.forward(1);
                    if state.depth == 0 {
                        sc.forward_set_state(DEFAULT);
                        transpose = false;
                    }
                } else if comment(sc.ch, matlab)
                    && sc.ch_next == 123
                    && non_space_column == column
                    && space_to_eol(source, sc.current_pos + 2)
                {
                    state.depth += 1;
                    line = source.line(sc.current_pos as isize);
                    state.store(source, line);
                    sc.forward(1);
                    transpose = false;
                } else if state.depth == 0 && (sc.at_line_end || matches!(sc.ch, 10 | 13)) {
                    sc.set_state(DEFAULT);
                    transpose = false;
                }
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            if comment(sc.ch, matlab) {
                if sc.ch_next == 123
                    && non_space_column == column
                    && space_to_eol(source, sc.current_pos + 2)
                {
                    state.depth += 1;
                }
                line = source.line(sc.current_pos as isize);
                state.store(source, line);
                sc.set_state(COMMENT);
            } else if sc.ch == 33 && sc.ch_next != 61 {
                sc.set_state(if matlab { COMMAND } else { OPERATOR });
            } else if sc.ch == 39 {
                sc.set_state(if transpose { OPERATOR } else { STRING });
            } else if sc.ch == 34 {
                sc.set_state(DOUBLE_STRING);
            } else if digit(sc.ch) || (sc.ch == 46 && digit(sc.ch_next)) {
                sc.set_state(NUMBER);
            } else if alpha(sc.ch) {
                sc.set_state(KEYWORD);
            } else if support::operator(sc.ch as i8 as i32) || matches!(sc.ch, 64 | 92) {
                if matches!(sc.ch, 40 | 91 | 123) {
                    allow_end += 1;
                } else if matches!(sc.ch, 41 | 93 | 125) && allow_end > 0 {
                    allow_end -= 1;
                }
                transpose = matches!(sc.ch, 41 | 93 | 125);
                sc.set_state(OPERATOR);
            } else {
                transpose = false;
            }
        }
        sc.forward(1);
        column += 1;
    }
    sc.complete();
}

unsafe fn notex_matlab_fold(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    matlab: bool,
) {
    let source = Source(accessor);
    if source.property("fold", 0) == 0 {
        return;
    }
    let fold_comment = source.property("fold.comment", 0) != 0;
    let compact = source.property("fold.compact", 1) != 0;
    let mut line = source.line(start as isize);
    let mut current = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut next = current;
    let mut visible = 0;
    let mut token = [0u8; 100];
    let mut token_len = 0;
    for pos in start..start + length {
        let ch = source.byte(pos as isize, 0);
        let following = source.byte(pos as isize + 1, 0);
        let style = source.style(pos as isize);
        let next_style = source.style(pos as isize + 1);
        let at_eol = ch == b'\n' || (ch == b'\r' && following != b'\n');
        if fold_comment && style == COMMENT && comment(ch as i8 as i32, matlab) && visible == 0 {
            if following == b'{' && space_to_eol(source, pos + 2) {
                next += 1;
            }
            if following == b'}' && space_to_eol(source, pos + 2) {
                next -= 1;
            }
        }
        if style == KEYWORD {
            token[token_len] = ch.to_ascii_lowercase();
            token_len += 1;
            if token_len == 100 {
                token[0] = 0;
                token_len = 1;
            }
            if next_style != KEYWORD {
                token[token_len] = 0;
                token_len = 0;
                let end = token.iter().position(|&ch| ch == 0).unwrap_or(token.len());
                next += fold_word(&token[..end]);
            }
        }
        if !space(ch as i8 as i32) {
            visible += 1;
        }
        if at_eol || pos == start + length - 1 {
            let mut level = current | (next << 16);
            if visible == 0 && compact {
                level |= FOLD_WHITE;
            }
            if current < next {
                level |= FOLD_HEADER;
            }
            if level != source.level(line) {
                source.set_level(line, level);
            }
            line += 1;
            current = next;
            if at_eol && pos == source.length() - 1 {
                source.set_level(line, current | (current << 16) | FOLD_WHITE);
            }
            visible = 0;
        }
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_matlab(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_matlab_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init, true) }
    }
}

fn lexilla_lex_octave(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_matlab_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init, false) }
    }
}

fn lexilla_fold_matlab(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_matlab_fold(support::Source::of(styler).0, start, length as usize, true) }
    }
}

fn lexilla_fold_octave(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_matlab_fold(support::Source::of(styler).0, start, length as usize, false) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 32, // SCLEX_MATLAB
    name: c"matlab",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_matlab, folder: Some(lexilla_fold_matlab), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords"]),
};

pub static MODULE_OCTAVE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 54, // SCLEX_OCTAVE
    name: c"octave",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_octave, folder: Some(lexilla_fold_octave), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords"]),
};
