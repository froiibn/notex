//! Nimrod lexer and indentation folding, ported from LexNimrod.cxx.
//! Copyright Andreas Rumpf and Neil Hodgson. See ../../lexilla/License.txt.

use crate::lexlib::support;

use std::ffi::c_void;
use support::{Source, keyword};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const STRING: i32 = 3;
const CHARACTER: i32 = 4;
const WORD: i32 = 5;
const TRIPLE: i32 = 6;
const TRIPLE_DOUBLE: i32 = 7;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const DOC_COMMENT: i32 = 15;
const FOLD_BASE: i32 = 0x400;
const FOLD_MASK: i32 = 0xfff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

fn word(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}

fn triple_end(source: Source, mut pos: isize, end: isize) -> isize {
    loop {
        if source.byte(pos, 0) == 0 || pos >= end {
            return pos;
        }
        if source.matches(pos, b"\"\"\"") {
            return pos + 2;
        }
        pos += 1;
    }
}

fn string_end(source: Source, mut pos: isize, end: isize, raw: bool) -> isize {
    while pos < end {
        let ch = source.byte(pos, 0);
        if matches!(ch, 0 | b'\r' | b'\n' | b'"') {
            break;
        }
        pos += if ch == b'\\' && !raw { 2 } else { 1 };
    }
    pos
}

fn char_end(source: Source, mut pos: isize, end: isize) -> isize {
    while pos < end {
        let ch = source.byte(pos, 0);
        if matches!(ch, 0 | b'\r' | b'\n')
            || (ch == b'\'' && !source.byte(pos + 1, 0).is_ascii_alphanumeric())
        {
            break;
        }
        pos += if ch == b'\\' { 2 } else { 1 };
    }
    pos
}

fn identifier(source: Source, words: *const c_void, mut pos: isize) -> isize {
    let mut token = Vec::with_capacity(100);
    while word(source.byte(pos, 0)) {
        let ch = source.byte(pos, 0);
        if ch != b'_' && token.len() < 99 {
            token.push(ch.to_ascii_lowercase());
        }
        pos += 1;
    }
    source.colour_to(
        pos - 1,
        if keyword(words, 0, &token) {
            WORD
        } else {
            IDENTIFIER
        },
    );
    pos
}

fn number(source: Source, mut pos: isize) -> isize {
    let mut ch = source.byte(pos, 0);
    let next = source.byte(pos + 1, 0);
    let base = if ch == b'0' {
        match next {
            b'b' | b'B' => 2,
            b'o' | b'O' | b'c' | b'C' => 8,
            b'x' | b'X' => 16,
            _ => 10,
        }
    } else {
        10
    };
    if base != 10 {
        pos += 2;
    }
    loop {
        ch = source.byte(pos, 0);
        let digit = match base {
            2 => matches!(ch, b'0'..=b'1'),
            8 => matches!(ch, b'0'..=b'7'),
            16 => ch.is_ascii_hexdigit(),
            _ => ch.is_ascii_digit(),
        };
        if ch != b'_' && !digit {
            break;
        }
        pos += 1;
    }
    if base == 10 {
        if ch == b'.' && source.byte(pos + 1, 0).is_ascii_digit() {
            pos += 1;
            while {
                ch = source.byte(pos, 0);
                ch == b'_' || ch.is_ascii_digit()
            } {
                pos += 1;
            }
        }
        if matches!(ch, b'e' | b'E') {
            pos += 1;
            ch = source.byte(pos, 0);
            if matches!(ch, b'-' | b'+') {
                pos += 1;
            }
            while {
                ch = source.byte(pos, 0);
                ch == b'_' || ch.is_ascii_digit()
            } {
                pos += 1;
            }
        }
    }
    if ch == b'\'' {
        pos += 1;
        while word(source.byte(pos, b' ')) {
            pos += 1;
        }
    }
    source.colour_to(pos - 1, NUMBER);
    pos
}

unsafe fn notex_nimrod_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(raw);
    let mut pos = start as isize;
    let end = (start + length) as isize;
    source.start_at(start);
    source.start_segment(start);
    if init == TRIPLE_DOUBLE {
        pos = triple_end(source, pos, end);
        source.colour_to(pos, TRIPLE_DOUBLE);
        pos += 1;
    }
    while pos < end {
        match source.byte(pos, 0) {
            0 => return,
            b'#' => {
                let documentation = source.byte(pos + 1, b' ') == b'#';
                while pos < end && !matches!(source.byte(pos, b'\n'), b'\r' | b'\n') {
                    pos += 1;
                }
                source.colour_to(pos, if documentation { DOC_COMMENT } else { COMMENT });
            }
            b'r' | b'R' if source.byte(pos + 1, b' ') == b'"' => {
                pos = string_end(source, pos + 2, end, true);
                source.colour_to(pos, STRING);
                pos += 1;
            }
            b'"' => {
                if source.matches(pos + 1, b"\"\"") {
                    pos = triple_end(source, pos + 3, end);
                    source.colour_to(pos, TRIPLE_DOUBLE);
                } else {
                    pos = string_end(source, pos + 1, end, false);
                    source.colour_to(pos, STRING);
                }
                pos += 1;
            }
            b'\'' => {
                pos = char_end(source, pos + 1, end);
                source.colour_to(pos, CHARACTER);
                pos += 1;
            }
            ch if ch.is_ascii_digit() => pos = number(source, pos),
            ch if word(ch) => pos = identifier(source, words, pos),
            b'`' => {
                pos += 1;
                while pos < end {
                    let ch = source.byte(pos, b'\n');
                    if ch == b'`' {
                        pos += 1;
                        break;
                    }
                    if matches!(ch, b'\r' | b'\n') {
                        break;
                    }
                    pos += 1;
                }
                source.colour_to(pos, IDENTIFIER);
            }
            ch => {
                source.colour_to(
                    pos,
                    if b"()[]{}:=;-\\/&%$!+<>|^?,.*~@".contains(&ch) {
                        OPERATOR
                    } else {
                        DEFAULT
                    },
                );
                pos += 1;
            }
        }
    }
}

fn comment(source: Source, line: isize) -> bool {
    let start = source.line_start(line);
    let end = source.line_start(line + 1) - 1;
    for pos in start..end {
        match source.byte(pos, b' ') {
            b'#' => return true,
            b' ' | b'\t' => {}
            _ => return false,
        }
    }
    false
}

fn quote(source: Source, line: isize) -> bool {
    matches!(
        source.style(source.line_start(line)) & 31,
        TRIPLE | TRIPLE_DOUBLE
    )
}

unsafe fn notex_nimrod_fold(raw: *mut c_void, start: usize, length: usize) {
    let source = Source(raw);
    let max_line = source.line((start + length) as isize - 1);
    let doc_lines = source.line(source.length() as isize - 1);
    let fold_comment = source.property("fold.comment.nimrod", 0) != 0;
    let fold_quotes = source.property("fold.quotes.nimrod", 0) != 0;
    let mut current = source.line(start as isize);
    let mut indent = source.indent(current);
    while current > 0 {
        current -= 1;
        indent = source.indent(current);
        if indent & FOLD_WHITE == 0 && !comment(source, current) && !quote(source, current) {
            break;
        }
    }
    let mut current_level = indent & FOLD_MASK;
    let previous_style = if current >= 1 {
        source.style(source.line_start(current) - 1) & 31
    } else {
        DEFAULT
    };
    let mut previous_quote = fold_quotes && matches!(previous_style, TRIPLE | TRIPLE_DOUBLE);
    let mut previous_comment = current >= 1 && fold_comment && comment(source, current - 1);
    while current <= doc_lines && (current <= max_line || previous_quote || previous_comment) {
        let mut level = indent;
        let mut next = current + 1;
        let mut next_indent = indent;
        let next_quote = if next <= doc_lines {
            next_indent = source.indent(next);
            fold_quotes && quote(source, next)
        } else {
            false
        };
        let quote_start = next_quote && !previous_quote;
        let quote_continue = next_quote && previous_quote;
        let is_comment = fold_comment && comment(source, current);
        let comment_start = is_comment
            && !previous_comment
            && next <= doc_lines
            && comment(source, next)
            && level > FOLD_BASE;
        let comment_continue = is_comment && previous_comment;
        if (!next_quote || !previous_quote) && !is_comment {
            current_level = indent & FOLD_MASK;
        }
        if next_quote {
            next_indent = current_level;
        }
        if next_indent & FOLD_WHITE != 0 {
            next_indent = FOLD_WHITE | current_level;
        }
        if quote_start || (!quote_continue && !previous_quote && comment_start) {
            level |= FOLD_HEADER;
        } else if quote_continue || previous_quote || comment_continue {
            level += 1;
        }
        while !next_quote
            && next < doc_lines
            && (next_indent & FOLD_WHITE != 0 || (next <= doc_lines && comment(source, next)))
        {
            next += 1;
            next_indent = source.indent(next);
        }
        let after_comments = next_indent & FOLD_MASK;
        let before_comments = current_level.max(after_comments);
        let mut skip = next;
        let mut skip_level = after_comments;
        loop {
            skip -= 1;
            if skip <= current {
                break;
            }
            let skipped_indent = source.indent(skip);
            if skipped_indent & FOLD_MASK > after_comments {
                skip_level = before_comments;
            }
            source.set_level(skip, skip_level | (skipped_indent & FOLD_WHITE));
        }
        if !next_quote
            && !is_comment
            && indent & FOLD_WHITE == 0
            && indent & FOLD_MASK < next_indent & FOLD_MASK
        {
            level |= FOLD_HEADER;
        }
        previous_quote = next_quote;
        previous_comment = comment_start || comment_continue;
        source.set_level(current, level);
        indent = next_indent;
        current = next;
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_nimrod(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    unsafe { notex_nimrod_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
}

fn lexilla_fold_nimrod(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    unsafe { notex_nimrod_fold(support::Source::of(styler).0, start, length as usize) }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 96, // SCLEX_NIMROD
    name: c"nimrod",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_nimrod, folder: Some(lexilla_fold_nimrod), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords"]),
};
