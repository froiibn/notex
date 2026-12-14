//! COBOL lexer and folder ported from Lexilla's LexCOBOL.cxx.
//! Copyright Laurent le Tynevez, Simon Steele, Mathias Rauen and Rod Falck.
//! See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    support::{self, Source, keyword},
};

fn lex_cobol(start: usize, length: isize, init: i32, words: Keywords, styler: &mut Accessor) {
    if valid_range(start, length, styler.length()) {
        unsafe { notex_cobol_lex(Source::of(styler).0, words_pointer(words), start, length as usize, init) }
    }
}

fn fold_cobol(start: usize, length: isize, _: i32, words: Keywords, styler: &mut Accessor) {
    if valid_range(start, length, styler.length()) {
        unsafe { notex_cobol_fold(Source::of(styler).0, words_pointer(words), start, length as usize) }
    }
}

pub static MODULE: LexerModule = LexerModule {
    language: 92, // SCLEX_COBOL
    name: c"COBOL",
    create: Create::Functions { lexer: lex_cobol, folder: Some(fold_cobol), classes: &[] },
    word_list_descriptions: Some(&[c"A Keywords", c"B Keywords", c"Extended Keywords"]),
};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const DOC_COMMENT: i32 = 3;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const WORD3: i32 = 8;
const PREPROCESSOR: i32 = 9;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const WORD2: i32 = 16;
const DIVISION: i32 = 1;
const DECLARATIVES: i32 = 2;
const SECTION: i32 = 4;
const PARAGRAPH: i32 = 8;
const NOT_HEADER: i32 = 16;
const FOLD_BASE: i32 = 0x400;
const FOLD_MASK: i32 = 0xfff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
fn space(ch: u8) -> bool {
    ch == b' ' || (b'\t'..=b'\r').contains(&ch)
}
fn word(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'-'
}
fn operator(ch: u8) -> bool {
    support::operator(ch as i8 as i32)
}

fn classify(
    source: Source,
    words: *const c_void,
    end: usize,
    containment: i32,
    area: &mut bool,
) -> i32 {
    let token = source.range(source.segment(), end, 100, true);
    let mut style = IDENTIFIER;
    let first = token.first().copied().unwrap_or(0);
    if first.is_ascii_digit() || matches!(first, b'.' | b'v') {
        style = NUMBER;
        if token
            .iter()
            .skip(1)
            .any(|&ch| !ch.is_ascii_digit() && ch != b'v' && word(ch))
        {
            style = IDENTIFIER;
        }
    }
    if style == IDENTIFIER {
        if keyword(words, 0, &token) {
            style = WORD;
        } else if keyword(words, 1, &token) {
            style = WORD2;
        } else if keyword(words, 2, &token) {
            style = WORD3;
        }
    }
    let mut result = 0;
    if *area {
        if token == b"division" {
            result = DIVISION;
            *area = false;
        } else if token == b"declaratives" {
            result = DIVISION | DECLARATIVES;
            if containment & DECLARATIVES != 0 {
                result |= NOT_HEADER | SECTION;
            }
            *area = false;
        } else if token == b"section" {
            result = (containment & !PARAGRAPH) | SECTION;
            *area = false;
        } else if token == b"end" && containment & DECLARATIVES != 0 {
            result = DIVISION | DECLARATIVES | SECTION | NOT_HEADER;
        } else {
            result = containment | PARAGRAPH;
        }
    }
    source.colour_to(end as isize - 1, style);
    result
}

unsafe fn notex_cobol_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(accessor);
    source.start_at(start);
    let mut state = if init == CHARACTER { DEFAULT } else { init };
    let mut previous = b' ';
    let mut line = source.line(start as isize);
    let mut containment = if line > 0 {
        let state = source.line_state(line - 1);
        source.set_line_state(line, state);
        state & !NOT_HEADER
    } else {
        source.set_line_state(line, 0);
        0
    };
    source.start_segment(start);
    let mut new_line = true;
    let mut area = !space(source.byte(start as isize, 0));
    let mut column = 0;
    let end = start + length;
    let mut pos = start;
    while pos < end {
        let ch = source.byte(pos as isize, 0);
        let following = source.byte(pos as isize + 1, 0);
        column += 1;
        if new_line {
            column = 0;
        }
        if column <= 1 && !area {
            area = !space(ch);
        }
        let set_new_line = ch == b'\n' || (ch == b'\r' && following != b'\n');
        if set_new_line {
            if state == CHARACTER {
                source.colour_to(pos as isize, state);
                state = DEFAULT;
            }
            source.set_line_state(line, containment);
            line += 1;
            if containment & NOT_HEADER != 0 {
                containment &= !(NOT_HEADER | DECLARATIVES | SECTION);
            }
        }
        if source.lead(ch) {
            previous = b' ';
            pos += 2;
            continue;
        }
        if state == DEFAULT {
            let entered =
                if ch.is_ascii_alphanumeric() || (ch == b'$' && following.is_ascii_alphabetic()) {
                    IDENTIFIER
                } else if (column == 6 && matches!(ch, b'*' | b'/'))
                    || (ch == b'*' && following == b'>')
                    || (column == 0 && matches!(ch, b'*' | b'/') && following != b'*')
                {
                    LINE_COMMENT
                } else if column == 0 && matches!(ch, b'*' | b'/') && following == b'*' {
                    DOC_COMMENT
                } else if ch == b'"' {
                    STRING
                } else if ch == b'\'' {
                    CHARACTER
                } else if ch == b'?' && column == 0 {
                    PREPROCESSOR
                } else {
                    DEFAULT
                };
            if entered != DEFAULT {
                source.colour_to(pos as isize - 1, state);
                state = entered;
            } else if operator(ch) {
                source.colour_to(pos as isize - 1, state);
                source.colour_to(pos as isize, OPERATOR);
            }
        } else if state == IDENTIFIER {
            if !word(ch) {
                let change = classify(source, words, pos, containment, &mut area);
                if change != 0 {
                    source.set_line_state(line, change);
                    containment = change;
                }
                state = DEFAULT;
                if column == 6 && matches!(ch, b'*' | b'/') {
                    state = LINE_COMMENT;
                } else if ch == b'"' {
                    state = STRING;
                } else if ch == b'\'' {
                    state = CHARACTER;
                } else if operator(ch) {
                    source.colour_to(pos as isize, OPERATOR);
                }
            }
        } else {
            match state {
                PREPROCESSOR
                    if matches!(ch, b'\r' | b'\n') && !matches!(previous, b'\\' | b'\r') =>
                {
                    source.colour_to(pos as isize - 1, state);
                    state = DEFAULT;
                }
                COMMENT | LINE_COMMENT if matches!(ch, b'\r' | b'\n') => {
                    source.colour_to(pos as isize - 1, state);
                    state = DEFAULT;
                }
                DOC_COMMENT
                    if matches!(ch, b'\r' | b'\n')
                        && (pos > source.segment() + 2
                            || (init == DOC_COMMENT && source.segment() == start)) =>
                {
                    source.colour_to(pos as isize - 1, state);
                    state = DEFAULT;
                }
                STRING if ch == b'"' => {
                    source.colour_to(pos as isize, state);
                    state = DEFAULT;
                }
                STRING if matches!(ch, b'\r' | b'\n') => {
                    source.colour_to(pos as isize - 1, state);
                    state = DEFAULT;
                }
                CHARACTER if ch == b'\'' => {
                    source.colour_to(pos as isize, state);
                    state = DEFAULT;
                }
                _ => {}
            }
        }
        previous = ch;
        new_line = set_new_line;
        if new_line {
            area = false;
        }
        pos += 1;
    }
    source.colour_to(end as isize - 1, state);
}

unsafe fn notex_cobol_fold(
    accessor: *mut c_void,
    _: *const c_void,
    start: usize,
    length: usize,
) {
    let source = Source(accessor);
    let compact = source.property("fold.compact", 1) != 0;
    let mut line = source.line(start as isize);
    let mut previous = if line > 0 {
        source.level(line - 1) & FOLD_MASK
    } else {
        FOLD_MASK
    };
    let mut new_line = true;
    let mut area = !space(source.byte(start as isize, 0));
    let mut column = 0;
    let mut comment = false;
    let mut visible = 0;
    for pos in start..start + length {
        let ch = source.byte(pos as isize, 0);
        let following = source.byte(pos as isize + 1, 0);
        column += 1;
        if new_line {
            column = 0;
            comment = matches!(ch, b'*' | b'/' | b'?');
        }
        if column <= 1 && !area {
            area = !space(ch);
        }
        if ch == b'\n' || (ch == b'\r' && following != b'\n') {
            let containment = source.line_state(line);
            let mut level = (containment & 15).count_ones() as i32 | FOLD_BASE;
            if area && !comment {
                level -= 1;
            }
            if visible == 0 && compact {
                level |= FOLD_WHITE;
            }
            if area && visible > 0 && containment & NOT_HEADER == 0 && !comment {
                level |= FOLD_HEADER;
            }
            if level != source.level(line) {
                source.set_level(line, level);
            }
            if level & FOLD_MASK <= previous & FOLD_MASK {
                source.set_level(line - 1, previous & !FOLD_HEADER);
            }
            previous = level;
            visible = 0;
            area = false;
            new_line = true;
            line += 1;
        } else {
            new_line = false;
        }
        if !space(ch) {
            visible += 1;
        }
    }
    source.set_level(line, previous | (source.level(line) & !FOLD_MASK));
}
