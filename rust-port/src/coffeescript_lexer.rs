//! CoffeeScript lexer ported from LexCoffeeScript.cxx.
//! Copyright Neil Hodgson and Eric Promislow. See ../../lexilla/License.txt.

use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const LINE_COMMENT: i32 = 2;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const STRING_EOL: i32 = 12;
const REGEX: i32 = 14;
const WORD2: i32 = 16;
const GLOBAL_CLASS: i32 = 19;
const INSTANCE: i32 = 25;
const BLOCK_COMMENT: i32 = 22;
const VERBOSE_REGEX: i32 = 23;
const REGEX_COMMENT: i32 = 24;
const FOLD_BASE: i32 = 0x400;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

fn space_equivalent(style: i32) -> bool {
    matches!(
        style,
        DEFAULT | LINE_COMMENT | BLOCK_COMMENT | VERBOSE_REGEX | REGEX_COMMENT | WORD | REGEX
    )
}
fn word_start(ch: i32) -> bool {
    ch >= 128 || (65..=90).contains(&ch) || (97..=122).contains(&ch) || matches!(ch, 95 | 36 | 64)
}
fn word(ch: i32) -> bool {
    ch >= 128
        || (65..=90).contains(&ch)
        || (97..=122).contains(&ch)
        || (48..=57).contains(&ch)
        || matches!(ch, 46 | 95 | 36)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn postfix(source: Source, position: usize) -> bool {
    let mut pos = position as isize - 1;
    while pos > 0 {
        let ch = source.byte(pos, b' ');
        if matches!(ch, b'+' | b'-') {
            return source.byte(pos - 1, b' ') == ch;
        }
        pos -= 1;
    }
    false
}
fn follows_keyword(source: Source, position: usize) -> bool {
    let first = source.line_start(source.line(position as isize));
    let mut pos = position as isize - 1;
    while pos > first {
        if !matches!(source.byte(pos, b' '), b' ' | b'\t') {
            break;
        }
        pos -= 1;
    }
    source.flush();
    source.style(pos) == WORD
}

unsafe fn notex_coffeescript_lex(
    accessor: *mut c_void,
    words: *const c_void,
    mut start: usize,
    length: usize,
    mut initial: i32,
) {
    let source = Source(accessor);
    let end = start + length;
    let mut previous_nonwhite = 32;
    let mut expressions = Vec::<(i32, i32)>::new();
    let mut braces = 0;
    if start > 0 && space_equivalent(initial) {
        let mut back = start;
        source.flush();
        while back > 0 {
            back -= 1;
            if !space_equivalent(source.style(back as isize)) {
                break;
            }
        }
        if source.style(back as isize) == OPERATOR {
            previous_nonwhite = i32::from(source.byte(back as isize, b' '));
        }
        if start != back {
            initial = source.style(back as isize);
            if space_equivalent(initial) {
                initial = DEFAULT;
            }
        }
        start = back;
    }
    let mut context = Context::new(source, start, end - start, initial);
    while context.more {
        match context.state {
            OPERATOR => context.set_state(DEFAULT),
            NUMBER if !word(context.ch) || context.matches(b"..") => context.set_state(DEFAULT),
            IDENTIFIER if !word(context.ch) || matches!(context.ch, 46 | 36) => {
                let token = context.current(1000, false);
                let style = if keyword(words, 0, &token) {
                    WORD
                } else if keyword(words, 1, &token) {
                    WORD2
                } else if keyword(words, 3, &token) {
                    GLOBAL_CLASS
                } else if context.length_current() > 0 && token.first() == Some(&b'@') {
                    INSTANCE
                } else {
                    IDENTIFIER
                };
                context.change_state(style);
                context.set_state(DEFAULT);
            }
            WORD | WORD2 | GLOBAL_CLASS | INSTANCE if !word(context.ch) => {
                context.set_state(DEFAULT)
            }
            LINE_COMMENT | STRING_EOL if context.at_line_start => context.set_state(DEFAULT),
            STRING => {
                if context.ch == 92 {
                    if matches!(context.ch_next, 34 | 39 | 92) {
                        context.forward(1);
                    }
                } else if context.ch == 34 {
                    context.forward_set_state(DEFAULT);
                } else if context.matches(b"#{") && expressions.len() < 5 {
                    expressions.push((context.state, braces));
                    braces = 0;
                    context.set_state(OPERATOR);
                    context.forward_set_state(DEFAULT);
                }
            }
            CHARACTER => {
                if context.ch == 92 {
                    if matches!(context.ch_next, 34 | 39 | 92) {
                        context.forward(1);
                    }
                } else if context.ch == 39 {
                    context.forward_set_state(DEFAULT);
                }
            }
            REGEX => {
                if context.at_line_start {
                    context.set_state(DEFAULT);
                } else if context.ch == 47 {
                    context.forward(1);
                    while (97..=122).contains(&context.ch) {
                        context.forward(1);
                    }
                    context.set_state(DEFAULT);
                } else if context.ch == 92 && matches!(context.ch_next, 92 | 47) {
                    context.forward(1);
                }
            }
            BLOCK_COMMENT => {
                if context.matches(b"###") {
                    context.forward(2);
                    context.forward_set_state(DEFAULT);
                } else if context.ch == 92 {
                    context.forward(1);
                }
            }
            VERBOSE_REGEX => {
                if context.matches(b"///") {
                    context.forward(2);
                    context.forward_set_state(DEFAULT);
                } else if context.ch == 35 {
                    context.set_state(REGEX_COMMENT);
                } else if context.ch == 92 {
                    context.forward(1);
                }
            }
            REGEX_COMMENT if context.at_line_start => context.set_state(VERBOSE_REGEX),
            _ => {}
        }
        if context.state == DEFAULT {
            if (48..=57).contains(&context.ch)
                || context.ch == 46 && (48..=57).contains(&context.ch_next)
            {
                context.set_state(NUMBER);
            } else if word_start(context.ch) {
                context.set_state(IDENTIFIER);
            } else if context.matches(b"///") {
                context.set_state(VERBOSE_REGEX);
                context.forward(2);
            } else if context.ch == 47
                && ((0..128).contains(&previous_nonwhite)
                    && b"([{=,:;!%^&*|?~+-".contains(&(previous_nonwhite as u8))
                    || follows_keyword(source, context.current_pos))
                && (!matches!(previous_nonwhite, 43 | 45) || !postfix(source, context.current_pos))
            {
                context.set_state(REGEX);
            } else if context.ch == 34 {
                context.set_state(STRING);
            } else if context.ch == 39 {
                context.set_state(CHARACTER);
            } else if context.ch == 35 {
                if context.matches(b"###") {
                    context.set_state(BLOCK_COMMENT);
                    context.forward(2);
                } else {
                    context.set_state(LINE_COMMENT);
                }
            } else if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(context.ch as u8)) {
                context.set_state(OPERATOR);
                if context.ch == 46 {
                    for _ in 0..2 {
                        if context.ch_next != 46 {
                            break;
                        }
                        context.forward(1);
                    }
                } else if context.ch == 123 {
                    braces += 1;
                } else if context.ch == 125 {
                    braces -= 1;
                    if braces <= 0
                        && let Some((style, previous_braces)) = expressions.pop()
                    {
                        braces = previous_braces;
                        context.forward_set_state(style);
                        continue;
                    }
                }
            }
        }
        if !space(context.ch) && !space_equivalent(context.state) {
            previous_nonwhite = context.ch;
        }
        context.forward(1);
    }
    context.complete();
}

fn comment_line(source: Source, line: isize) -> bool {
    for pos in source.line_start(line)..source.line_start(line + 1) - 1 {
        match source.byte(pos, b' ') {
            b'#' => return true,
            b' ' | b'\t' => {}
            _ => return false,
        }
    }
    false
}

unsafe fn notex_coffeescript_fold(
    accessor: *mut c_void,
    start: usize,
    length: usize,
) {
    let source = Source(accessor);
    let end_line = source.line((start + length) as isize - 1);
    let last_line = source.line(source.length() as isize - 1);
    let comments = source.property("fold.coffeescript.comment", 0) != 0;
    let compact = source.property("fold.compact", 0) != 0;
    let mut line = source.line(start as isize);
    let mut indent = source.indent(line);
    while line > 0 {
        line -= 1;
        indent = source.indent(line);
        if indent & FOLD_WHITE == 0 && !comment_line(source, line) {
            break;
        }
    }
    let mut current_level = indent & FOLD_MASK;
    let mut previous_comment = line >= 1 && comments && comment_line(source, line - 1);
    while line <= last_line && (line <= end_line || previous_comment) {
        let mut level = indent;
        let mut next = line + 1;
        let mut next_indent = if next <= last_line {
            source.indent(next)
        } else {
            indent
        };
        let comment = comments && comment_line(source, line);
        let comment_start = comment
            && !previous_comment
            && next <= last_line
            && comment_line(source, next)
            && level > FOLD_BASE;
        let comment_continue = comment && previous_comment;
        if !comment {
            current_level = indent & FOLD_MASK;
        }
        if next_indent & FOLD_WHITE != 0 {
            next_indent = FOLD_WHITE | current_level;
        }
        if comment_start {
            level |= FOLD_HEADER;
        } else if comment_continue {
            level += 1;
        }
        while next < last_line && (next_indent & FOLD_WHITE != 0 || comment_line(source, next)) {
            next += 1;
            next_indent = source.indent(next);
        }
        let after_comments = next_indent & FOLD_MASK;
        let before_comments = current_level.max(after_comments);
        let mut skipped = next - 1;
        let mut skipped_level = after_comments;
        while skipped > line {
            let skipped_indent = source.indent(skipped);
            if compact {
                if skipped_indent & FOLD_MASK > after_comments {
                    skipped_level = before_comments;
                }
                source.set_level(skipped, skipped_level | (skipped_indent & FOLD_WHITE));
            } else {
                if skipped_indent & FOLD_MASK > after_comments
                    && skipped_indent & FOLD_WHITE == 0
                    && !comment_line(source, skipped)
                {
                    skipped_level = before_comments;
                }
                source.set_level(skipped, skipped_level);
            }
            skipped -= 1;
        }
        if !comment && indent & FOLD_WHITE == 0 && indent & FOLD_MASK < next_indent & FOLD_MASK {
            level |= FOLD_HEADER;
        }
        previous_comment = comment_start || comment_continue;
        source.set_level(line, level);
        indent = next_indent;
        line = next;
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_coffeescript(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_coffeescript_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_coffeescript(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_coffeescript_fold(support::Source::of(styler).0, start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 102, // SCLEX_COFFEESCRIPT
    name: c"coffeescript",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_coffeescript, folder: Some(lexilla_fold_coffeescript), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords", c"Secondary keywords", c"Unused", c"Global classes"]),
};
