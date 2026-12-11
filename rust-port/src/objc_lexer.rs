//! Objective-C lexer and folding from LexObjC.cxx.
//! Copyright Neil Hodgson and Don Ho. See ../../lexilla/License.txt.
use std::ffi::{CStr, c_char, c_void};
use crate::lexlib::support;
use support::{Context, Source, keyword, operator};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const DOC: i32 = 3;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const UUID: i32 = 8;
const PREPROCESSOR: i32 = 9;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const STRING_EOL: i32 = 12;
const VERBATIM: i32 = 13;
const REGEX: i32 = 14;
const LINE_DOC: i32 = 15;
const WORD2: i32 = 16;
const DOC_KEYWORD: i32 = 17;
const DOC_ERROR: i32 = 18;
const DIRECTIVE: i32 = 20;
const QUALIFIER: i32 = 21;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
// The native adapter's callback: `words[3]->WordAt(index)` over the Rust
// word lists, whose words are stored NUL-terminated.
unsafe fn notex_objc_word_at(words: *const c_void, index: usize) -> *const c_char {
    let list = unsafe { &**words.cast::<*const crate::lexlib::word_list::WordList>().add(3) };
    // A list that was never set has no word array; read it as the empty list.
    if list.is_empty() { c"".as_ptr() } else { list.word_at(index).as_ptr().cast() }
}

fn word(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || matches!(ch, 46 | 95))
}
fn word_start(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || ch == 95)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn stream(style: i32) -> bool {
    matches!(style, COMMENT | DOC | DOC_KEYWORD | DOC_ERROR)
}
fn doxygen(ch: i32) -> bool {
    (97..=122).contains(&ch) || b"$@\\&<>#{}[]".contains(&(ch as u8))
}

unsafe fn notex_objc_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    mut initial: i32,
) {
    let source = Source(accessor);
    let within_preprocessor = source.property("styling.within.preprocessor", 0) != 0;
    if initial == STRING_EOL {
        initial = DEFAULT;
    }
    let mut previous_nonwhite = 32;
    let mut visible = 0;
    let mut was_uuid = false;
    let mut context = Context::new(source, start, length, initial);
    while context.more {
        if context.at_line_start && context.state == STRING {
            context.set_state(STRING);
        }
        if context.ch == 92 && matches!(context.ch_next, 10 | 13) {
            context.forward(1);
            if context.ch == 13 && context.ch_next == 10 {
                context.forward(1);
            }
            context.forward(1);
            continue;
        }
        match context.state {
            OPERATOR => context.set_state(DEFAULT),
            NUMBER if !word(context.ch) => context.set_state(DEFAULT),
            IDENTIFIER if !word(context.ch) || context.ch == 46 => {
                let token = context.current(100, false);
                if token.first() == Some(&b'@') {
                    if keyword(words, 3, &token[1..]) {
                        context.change_state(DIRECTIVE);
                    }
                } else if keyword(words, 0, &token) {
                    was_uuid = token == b"uuid";
                    context.change_state(WORD);
                } else if keyword(words, 1, &token) {
                    context.change_state(WORD2);
                } else if keyword(words, 4, &token) {
                    context.change_state(QUALIFIER);
                }
                context.set_state(DEFAULT);
            }
            PREPROCESSOR => {
                if within_preprocessor {
                    if space(context.ch) {
                        context.set_state(DEFAULT);
                    }
                } else if context.at_line_end || context.matches(b"/*") || context.matches(b"//") {
                    context.set_state(DEFAULT);
                }
            }
            COMMENT | DOC => {
                if context.matches(b"*/") {
                    context.forward(1);
                    context.forward_set_state(DEFAULT);
                } else if context.state == DOC && matches!(context.ch, 64 | 92) {
                    context.set_state(DOC_KEYWORD);
                }
            }
            LINE_COMMENT | LINE_DOC if context.at_line_end => {
                context.set_state(DEFAULT);
                visible = 0;
            }
            DOC_KEYWORD => {
                if context.matches(b"*/") {
                    context.change_state(DOC_ERROR);
                    context.forward(1);
                    context.forward_set_state(DEFAULT);
                } else if !doxygen(context.ch) {
                    let token = context.current(100, false);
                    if !space(context.ch) || !keyword(words, 2, token.get(1..).unwrap_or_default())
                    {
                        context.change_state(DOC_ERROR);
                    }
                    context.set_state(DOC);
                }
            }
            STRING => {
                if context.ch == 92 && matches!(context.ch_next, 34 | 39 | 92) {
                    context.forward(1);
                } else if context.ch == 34 {
                    context.forward_set_state(DEFAULT);
                } else if context.at_line_end {
                    context.change_state(STRING_EOL);
                    context.forward_set_state(DEFAULT);
                    visible = 0;
                }
            }
            CHARACTER => {
                if context.at_line_end {
                    context.change_state(STRING_EOL);
                    context.forward_set_state(DEFAULT);
                    visible = 0;
                } else if context.ch == 92 && matches!(context.ch_next, 34 | 39 | 92) {
                    context.forward(1);
                } else if context.ch == 39 {
                    context.forward_set_state(DEFAULT);
                }
            }
            REGEX => {
                if matches!(context.ch, 10 | 13 | 47) {
                    context.forward_set_state(DEFAULT);
                } else if context.ch == 92 && matches!(context.ch_next, 92 | 47) {
                    context.forward(1);
                }
            }
            VERBATIM if context.ch == 34 => {
                if context.ch_next == 34 {
                    context.forward(1);
                } else {
                    context.forward_set_state(DEFAULT);
                }
            }
            UUID if matches!(context.ch, 10 | 13 | 41) => context.set_state(DEFAULT),
            _ => {}
        }
        if context.state == DEFAULT {
            if context.matches(b"@\"") {
                context.set_state(VERBATIM);
                context.forward(1);
            } else if (48..=57).contains(&context.ch)
                || context.ch == 46 && (48..=57).contains(&context.ch_next)
            {
                if was_uuid {
                    context.set_state(UUID);
                    was_uuid = false;
                } else {
                    context.set_state(NUMBER);
                }
            } else if word_start(context.ch) || context.ch == 64 {
                if was_uuid {
                    context.set_state(UUID);
                    was_uuid = false;
                } else {
                    context.set_state(IDENTIFIER);
                }
            } else if context.matches(b"/*") {
                context.set_state(if context.matches(b"/**") || context.matches(b"/*!") {
                    DOC
                } else {
                    COMMENT
                });
                context.forward(1);
            } else if context.matches(b"//") {
                context.set_state(if context.matches(b"///") || context.matches(b"//!") {
                    LINE_DOC
                } else {
                    LINE_COMMENT
                });
            } else if context.ch == 47 && matches!(previous_nonwhite, 40 | 61 | 44) {
                context.set_state(REGEX);
            } else if context.ch == 34 {
                context.set_state(STRING);
            } else if context.ch == 39 {
                context.set_state(CHARACTER);
            } else if context.ch == 35 && visible == 0 {
                context.set_state(PREPROCESSOR);
                context.forward(1);
                while matches!(context.ch, 9 | 32) && context.more {
                    context.forward(1);
                }
                if context.at_line_end {
                    context.set_state(DEFAULT);
                }
            } else if operator(context.ch as u8 as i8 as i32) {
                context.set_state(OPERATOR);
            }
        }
        if context.at_line_end {
            previous_nonwhite = 32;
            visible = 0;
            was_uuid = false;
        }
        if !space(context.ch) {
            previous_nonwhite = context.ch;
            visible += 1;
        }
        context.forward(1);
    }
    context.complete();
}

fn comment_line(source: Source, line: isize) -> bool {
    let mut pos = source.line_start(line);
    while source.line(pos) == line {
        let style = source.style(pos);
        if !stream(style)
            && !matches!(style, LINE_DOC | LINE_COMMENT)
            && !space(i32::from(source.byte(pos, b' ')))
        {
            return false;
        }
        pos += 1;
        if pos > source.length() as isize {
            break;
        }
    }
    true
}

fn header_keyword(source: Source, words: *const c_void, start: usize) -> bool {
    let mut index = 0;
    loop {
        let pointer = unsafe { notex_objc_word_at(words, index) };
        let word = unsafe { CStr::from_ptr(pointer) }.to_bytes();
        if word.is_empty() {
            return false;
        }
        let mut number_start = 0;
        while number_start < word.len() && word[number_start].is_ascii_whitespace() {
            number_start += 1;
        }
        let mut sign = 1i32;
        if word.get(number_start) == Some(&b'-') {
            sign = -1;
            number_start += 1;
        } else if word.get(number_start) == Some(&b'+') {
            number_start += 1;
        }
        let mut number = 0i32;
        while let Some(&ch) = word.get(number_start) {
            if !ch.is_ascii_digit() {
                break;
            }
            number = number.wrapping_mul(10).wrapping_add(i32::from(ch - b'0'));
            number_start += 1;
        }
        if number.wrapping_mul(sign) == 1
            && source.matches(start as isize, word.get(2..).unwrap_or_default())
        {
            return true;
        }
        index += 1;
    }
}

unsafe fn notex_objc_fold(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
) {
    let source = Source(accessor);
    let comments = source.property("fold.comment", 0) != 0;
    let preprocessors = source.property("fold.preprocessor", 0) != 0;
    let compact = source.property("fold.compact", 1) != 0;
    let end = start + length;
    let mut first = true;
    let mut visible = 0;
    let mut line = source.line(start as isize);
    let mut previous = source.level(line) & FOLD_MASK;
    let mut level = previous;
    let mut previous_previous = if line == 0 {
        previous
    } else {
        source.level(line - 1) & FOLD_MASK
    };
    let mut unindent = 0;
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
        if comments && stream(style) {
            if !stream(previous_style) {
                level += 1;
            } else if !stream(next_style) && !at_end {
                level -= 1;
            }
        }
        if preprocessors && style == PREPROCESSOR && ch == b'#' {
            let mut next = pos + 1;
            while next < end && matches!(source.byte(next as isize, b' '), b' ' | b'\t') {
                next += 1;
            }
            if source.matches(next as isize, b"region") || source.matches(next as isize, b"if") {
                level += 1;
            } else if source.matches(next as isize, b"end") {
                level -= 1;
            }
        }
        if matches!(style, OPERATOR | COMMENT | LINE_COMMENT) {
            if ch == b'{' {
                level += 1;
                if level == previous {
                    unindent = if first { 1 } else { -1 };
                }
            } else if ch == b'}' {
                level -= 1;
            }
        }
        if style == DIRECTIVE && ch == b'@' {
            let next = pos as isize + 1;
            if source.matches(next, b"interface")
                || source.matches(next, b"implementation")
                || source.matches(next, b"protocol")
            {
                level += 1;
            } else if source.matches(next, b"end") {
                level -= 1;
            }
        }
        if matches!(style, WORD | COMMENT | LINE_COMMENT)
            && style != previous_style
            && header_keyword(source, words, pos)
        {
            let mut previous_line = line - 1;
            while previous_line >= 0
                && level == source.level(previous_line) & FOLD_MASK
                && comment_line(source, previous_line)
            {
                previous_line -= 1;
            }
            previous_line += 1;
            if previous_line != line {
                source.set_level(previous_line, source.level(previous_line));
            }
        }
        if at_end {
            if unindent < 0 {
                previous += unindent;
            } else {
                level += unindent;
            }
            let mut stored = previous;
            if visible == 0 && compact {
                stored |= FOLD_WHITE;
            }
            if previous < previous_previous {
                source.set_level(line - 1, source.level(line - 1));
            }
            if level > previous && visible > 0 {
                stored |= FOLD_HEADER;
            }
            if source.level(line) != stored {
                source.set_level(line, stored);
            }
            line += 1;
            previous_previous = previous;
            previous = level;
            unindent = 0;
            visible = 0;
            first = false;
        }
        if !space(i32::from(ch)) {
            visible += 1;
        }
    }
    let flags = source.level(line) & !FOLD_MASK;
    source.set_level(line, previous | flags);
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_objc(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_objc_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_objc(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_objc_fold(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 151, // SCLEX_OBJC
    name: c"objc",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_objc, folder: Some(lexilla_fold_objc), classes: &[] },
    word_list_descriptions: Some(&[c"Primary keywords and identifiers", c"Secondary keywords and identifiers", c"Documentation comment keywords", c"Fold header keywords"]),
};
