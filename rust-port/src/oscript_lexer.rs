//! OScript lexical and folding logic ported from LexOScript.cxx.
//! Copyright Ferdinand Prantl. See ../../lexilla/License.txt.

use std::ffi::c_void;

use crate::lexlib::support;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const LINE_COMMENT: i32 = 1;
const BLOCK_COMMENT: i32 = 2;
const DOC_COMMENT: i32 = 3;
const PREPROCESSOR: i32 = 4;
const NUMBER: i32 = 5;
const SINGLE_STRING: i32 = 6;
const DOUBLE_STRING: i32 = 7;
const CONSTANT: i32 = 8;
const IDENTIFIER: i32 = 9;
const GLOBAL: i32 = 10;
const KEYWORD: i32 = 11;
const OPERATOR: i32 = 12;
const LABEL: i32 = 13;
const TYPE: i32 = 14;
const FUNCTION: i32 = 15;
const OBJECT: i32 = 16;
const PROPERTY: i32 = 17;
const METHOD: i32 = 18;
const FOLD_BASE: i32 = 0x400;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

fn alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}

fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}

fn identifier(ch: i32) -> bool {
    alpha(ch) || digit(ch) || ch == 95
}

fn identifier_start(ch: i32) -> bool {
    alpha(ch) || ch == 95
}

fn blank(ch: i32) -> bool {
    matches!(ch, 9 | 32)
}

fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}

fn number(ch: i32, next: i32) -> bool {
    digit(ch) || matches!(ch, 69 | 101 | 46) || (matches!(ch, 43 | 45) && matches!(next, 69 | 101))
}

fn classify(context: &mut Context, words: *const c_void) {
    let word = context.current(100, true);
    if context.ch == 40 {
        let style = if keyword(words, 0, &word) {
            KEYWORD
        } else if keyword(words, 2, &word) {
            OPERATOR
        } else if keyword(words, 4, &word) {
            FUNCTION
        } else {
            METHOD
        };
        context.change_state(style);
        context.set_state(OPERATOR);
    } else if context.ch == 46 && keyword(words, 5, &word) {
        context.change_state(OBJECT);
        context.set_state(OPERATOR);
    } else {
        for (slot, style) in [
            (0, KEYWORD),
            (1, CONSTANT),
            (2, OPERATOR),
            (3, TYPE),
            (4, FUNCTION),
        ] {
            if keyword(words, slot, &word) {
                context.change_state(style);
                break;
            }
        }
        context.set_state(DEFAULT);
    }
}

unsafe fn notex_oscript_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
) {
    let source = Source(accessor);
    let initial = if matches!(initial, LINE_COMMENT | PREPROCESSOR) {
        DEFAULT
    } else {
        initial
    };
    source.start_at(start);
    let mut context = Context::new(source, start, length, initial);
    let mut first_token = true;
    let mut first_identifier = true;
    let mut end_documentation = false;
    while context.more {
        if context.at_line_start {
            first_token = true;
            first_identifier = true;
        } else if first_identifier && !matches!(context.state, DEFAULT | IDENTIFIER) {
            first_identifier = false;
        }
        match context.state {
            OPERATOR => context.set_state(DEFAULT),
            IDENTIFIER if !identifier(context.ch) => {
                if context.ch == 58 && first_identifier {
                    context.change_state(LABEL);
                    context.forward_set_state(DEFAULT);
                } else {
                    classify(&mut context, words);
                }
                first_identifier = false;
            }
            GLOBAL if !identifier(context.ch) => context.set_state(DEFAULT),
            PROPERTY if !identifier(context.ch) => {
                if context.ch == 40 {
                    context.change_state(METHOD);
                }
                context.set_state(DEFAULT);
            }
            NUMBER if !number(context.ch, context.ch_next) => context.set_state(DEFAULT),
            SINGLE_STRING | DOUBLE_STRING => {
                let quote = if context.state == SINGLE_STRING {
                    39
                } else {
                    34
                };
                if context.ch == quote {
                    if context.ch_next == quote {
                        context.forward(1);
                    } else {
                        context.forward_set_state(DEFAULT);
                    }
                } else if context.at_line_end {
                    context.forward_set_state(DEFAULT);
                }
            }
            BLOCK_COMMENT if context.matches(b"*/") => {
                context.forward(1);
                context.forward_set_state(DEFAULT);
            }
            LINE_COMMENT if context.at_line_end => context.forward_set_state(DEFAULT),
            PREPROCESSOR => {
                if context.length_current() == 10
                    && !(alpha(context.ch) || digit(context.ch))
                    && context.current(11, true) == b"#ifdef doc"
                {
                    context.change_state(DOC_COMMENT);
                    end_documentation = false;
                } else if context.at_line_end {
                    context.forward_set_state(DEFAULT);
                }
            }
            DOC_COMMENT => {
                if first_token && context.matches(b"#e") {
                    end_documentation = true;
                } else if context.at_line_end && end_documentation {
                    context.forward_set_state(DEFAULT);
                }
            }
            _ => {}
        }
        if context.state == DEFAULT {
            if context.ch == 39 {
                context.set_state(SINGLE_STRING);
            } else if context.ch == 34 {
                context.set_state(DOUBLE_STRING);
            } else if context.matches(b"//") {
                context.set_state(LINE_COMMENT);
                context.forward(1);
            } else if context.matches(b"/*") {
                context.set_state(BLOCK_COMMENT);
                context.forward(1);
            } else if first_token && context.ch == 35 {
                context.set_state(PREPROCESSOR);
            } else if context.ch == 36 {
                context.set_state(GLOBAL);
            } else if digit(context.ch) {
                context.set_state(NUMBER);
            } else if matches!(context.ch, 46 | 43 | 45) && digit(context.ch_next) {
                context.set_state(NUMBER);
                context.forward(1);
            } else if context.ch == 46 && identifier_start(context.ch_next) {
                context.set_state(OPERATOR);
                context.forward(1);
                context.set_state(PROPERTY);
            } else if identifier_start(context.ch) {
                context.set_state(IDENTIFIER);
            } else if context.ch as u8 == 0
                || b"%^&*()-+={}[]:;<>,/?!.~|\\".contains(&(context.ch as u8))
            {
                context.set_state(OPERATOR);
            }
        }
        if first_token && !blank(context.ch) {
            first_token = false;
        }
        context.forward(1);
    }
    context.complete();
}

fn line_comment(source: Source, line: isize) -> bool {
    let first = source.line_start(line);
    let end = source.line_start(line + 1) - 1;
    for pos in first..end {
        let ch = source.byte(pos, b' ');
        if ch == b'/' && source.byte(pos + 1, b' ') == b'/' && source.style(pos) == LINE_COMMENT {
            return true;
        }
        if !blank(i32::from(ch)) {
            return false;
        }
    }
    false
}

fn preprocessor_delta(source: Source, position: isize) -> i32 {
    let mut word = Vec::new();
    for offset in 0..6 {
        let ch = source.byte(position + offset, b' ');
        if !ch.is_ascii_alphabetic() {
            break;
        }
        word.push(ch.to_ascii_lowercase());
    }
    match word.as_slice() {
        b"ifdef" | b"ifndef" => 1,
        b"endif" => -1,
        _ => 0,
    }
}

fn keyword_delta(word: &[u8]) -> i32 {
    match word {
        b"if" | b"for" | b"switch" | b"function" | b"while" | b"repeat" => 1,
        b"end" | b"until" => -1,
        _ => 0,
    }
}

unsafe fn notex_oscript_fold(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    initial: i32,
) {
    let source = Source(accessor);
    let comments = source.property("fold.comment", 0) != 0;
    let preprocessors = source.property("fold.preprocessor", 0) != 0;
    let compact = source.property("fold.compact", 1) != 0;
    let end = start + length;
    let mut visible = 0;
    let mut line = source.line(start as isize);
    let mut previous_level = source.level(line) & FOLD_MASK;
    let mut level = previous_level;
    let mut next_ch = source.byte(start as isize, b' ');
    let mut next_style = source.style(start as isize);
    let mut style = initial;
    let mut word_start = 0;
    for pos in start..end {
        let ch = next_ch;
        next_ch = source.byte(pos as isize + 1, b' ');
        let previous_style = style;
        style = next_style;
        next_style = source.style(pos as isize + 1);
        let at_end = ch == b'\n' || (ch == b'\r' && next_ch != b'\n');
        if comments && style == BLOCK_COMMENT {
            if previous_style != BLOCK_COMMENT {
                level += 1;
            } else if next_style != BLOCK_COMMENT && !at_end {
                level -= 1;
            }
        }
        if comments && at_end && line_comment(source, line) {
            if !line_comment(source, line - 1) && line_comment(source, line + 1) {
                level += 1;
            } else if line_comment(source, line - 1) && !line_comment(source, line + 1) {
                level -= 1;
            }
        }
        if preprocessors && ch == b'#' && matches!(style, PREPROCESSOR | DOC_COMMENT) {
            let delta = preprocessor_delta(source, pos as isize + 1);
            level += delta;
            if delta < 0 {
                level = level.max(FOLD_BASE);
            }
        }
        if previous_style != KEYWORD && style == KEYWORD {
            word_start = pos;
        }
        if previous_style == KEYWORD && identifier(i32::from(ch)) && !identifier(i32::from(next_ch))
        {
            let word = source.range(word_start, pos + 1, 9, true);
            let delta = keyword_delta(&word);
            level += delta;
            if delta < 0 {
                level = level.max(FOLD_BASE);
            }
        }
        if !space(i32::from(ch)) {
            visible += 1;
        }
        if at_end {
            let mut stored = previous_level;
            if visible == 0 && compact {
                stored |= FOLD_WHITE;
            }
            if level > previous_level && visible > 0 {
                stored |= FOLD_HEADER;
            }
            if stored != source.level(line) {
                source.set_level(line, stored);
            }
            line += 1;
            previous_level = level;
            visible = 0;
        }
    }
    let mut stored = previous_level;
    if visible == 0 && compact {
        stored |= FOLD_WHITE;
    }
    source.set_level(line, stored);
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_oscript(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        styler.start_at(start);
        styler.start_segment(start);
        unsafe { notex_oscript_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_oscript(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_oscript_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 106, // SCLEX_OSCRIPT
    name: c"oscript",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_oscript, folder: Some(lexilla_fold_oscript), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords and reserved words", c"Literal constants", c"Literal operators", c"Built-in value and reference types", c"Built-in global functions", c"Built-in static objects"]),
};
