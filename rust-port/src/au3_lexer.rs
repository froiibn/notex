//! AutoIt3 lexical, SendKey and folding logic from LexAU3.cxx.
//! Copyright Jos van der Zande and Neil Hodgson. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const BLOCK: i32 = 2;
const NUMBER: i32 = 3;
const FUNCTION: i32 = 4;
const KEYWORD: i32 = 5;
const MACRO: i32 = 6;
const STRING: i32 = 7;
const OPERATOR: i32 = 8;
const VARIABLE: i32 = 9;
const SENT: i32 = 10;
const PREPROC: i32 = 11;
const SPECIAL: i32 = 12;
const EXPAND: i32 = 13;
const COMOBJ: i32 = 14;
const UDF: i32 = 15;
fn word(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || ch == 95)
}
fn start_word(ch: i32) -> bool {
    word(ch) || matches!(ch, 64 | 35 | 36 | 46)
}
fn operator(ch: i32) -> bool {
    (0..128).contains(&ch) && b"+-*/&^=<>()[],".contains(&(ch as u8))
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn space(ch: u8) -> bool {
    ch == b' ' || (9..=13).contains(&ch)
}
fn send_start(ch: i32) -> bool {
    matches!(ch, 123 | 43 | 33 | 94 | 35)
}
fn continuation(source: Source, line: isize) -> bool {
    let start = source.line_start(line);
    let mut end = source.line_start(line + 1) - 2;
    while start < end {
        if source.style(start) != COMMENT {
            let ch = source.byte(end, b' ');
            if !space(ch) {
                return ch == b'_';
            }
        }
        end -= 1
    }
    false
}
fn sendkey(text: &[u8]) -> (bool, Vec<u8>) {
    let mut flag = false;
    let mut found = false;
    let mut key = Vec::new();
    let mut special = Vec::new();
    let mut numeric = true;
    for &ch in text {
        if ch == 0 {
            break;
        }
        if ch == b'{' {
            found = true
        }
        if found {
            if ch == b' ' && !flag {
                flag = true;
                key.push(b'}')
            } else if ch == b' ' {
            } else if !flag {
                key.push(ch)
            } else if ch != b'}' {
                special.push(ch);
                if !ch.is_ascii_digit() {
                    numeric = false
                }
            }
        }
    }
    let valid = numeric
        || matches!(
            special.as_slice(),
            b"down" | b"up" | b"on" | b"off" | b"toggle"
        );
    (valid, key)
}
fn send_style(words: *const c_void, text: &[u8]) -> i32 {
    let (valid, key) = sendkey(text);
    if valid && (key.len() == 3 || keyword(words, 3, &key)) {
        SENT
    } else {
        STRING
    }
}
fn classified(words: *const c_void, text: &[u8], ch: i32, eof: bool, at_end: bool) -> Option<i32> {
    for (slot, style) in [
        (0, KEYWORD),
        (1, FUNCTION),
        (2, MACRO),
        (4, PREPROC),
        (5, SPECIAL),
        (6, EXPAND),
        (7, UDF),
    ] {
        if slot == 6 && if eof { !at_end } else { operator(ch) } {
            continue;
        }
        if keyword(words, slot, text) {
            return Some(style);
        }
    }
    None
}
unsafe fn notex_au3_lex(
    raw: *mut c_void,
    words: *const c_void,
    mut start: usize,
    length: usize,
    mut initial: i32,
) {
    let source = Source(raw);
    let end = start + length;
    let mut line = source.line(start as isize);
    if initial != BLOCK {
        while line > 0 && continuation(source, line) || line > 1 && continuation(source, line - 1) {
            line -= 1;
            start = source.line_start(line) as usize;
            initial = 0
        }
    }
    source.start_at(start);
    let mut sc = Context::new(source, start, end - start, initial);
    let mut string_indicator = 0;
    let mut numeric = 0;
    let mut comment_indicator = 0;
    let mut saved = Vec::new();
    while sc.more {
        let text = sc.current(100, true);
        if word(sc.ch) || sc.ch == 125 {
            saved = text.clone();
            if saved.len() < 99 {
                saved.push((sc.ch as u8).to_ascii_lowercase())
            }
        }
        match sc.state {
            BLOCK => {
                if sc.at_line_end {
                    comment_indicator = 0;
                    if matches!(text.as_slice(), b"#ce" | b"#comments-end") {
                        sc.set_state(DEFAULT)
                    }
                } else {
                    if sc.ch_prev == 59 {
                        comment_indicator = 2;
                        sc.set_state(BLOCK)
                    }
                    if comment_indicator != 2 {
                        if comment_indicator == 0 {
                            let ch = sc.ch as u8 as i8 as i32;
                            if start_word(ch) || operator(ch) {
                                comment_indicator = 1;
                                sc.set_state(BLOCK)
                            }
                        } else if !(word(sc.ch) || sc.ch == 45 && text == b"#comments") {
                            if matches!(text.as_slice(), b"#ce" | b"#comments-end") {
                                sc.set_state(COMMENT)
                            } else {
                                comment_indicator = 2
                            }
                        }
                    }
                }
            }
            COMMENT => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT)
                }
            }
            OPERATOR => sc.set_state(if sc.ch_prev == 46 && word(sc.ch) {
                COMOBJ
            } else {
                DEFAULT
            }),
            SPECIAL => {
                if sc.ch == 59 {
                    sc.set_state(COMMENT)
                }
                if sc.at_line_end {
                    sc.set_state(DEFAULT)
                }
            }
            KEYWORD => {
                if !(word(sc.ch)
                    || sc.ch == 45 && matches!(text.as_slice(), b"#comments" | b"#include"))
                    && sc.ch != 36
                {
                    if matches!(text.as_slice(), b"#cs" | b"#comments-start") {
                        sc.change_state(BLOCK);
                        sc.set_state(BLOCK)
                    } else if let Some(style) =
                        classified(words, &text, sc.ch, false, sc.at_line_end)
                    {
                        sc.change_state(style);
                        sc.set_state(if style == SPECIAL { SPECIAL } else { DEFAULT });
                        if style == PREPROC && text == b"#include" {
                            string_indicator = 3
                        }
                    } else if text == b"_" {
                        sc.change_state(OPERATOR);
                        sc.set_state(DEFAULT)
                    } else if !word(sc.ch) {
                        sc.change_state(DEFAULT);
                        sc.set_state(DEFAULT)
                    }
                }
                if sc.at_line_end && sc.state != BLOCK {
                    sc.set_state(DEFAULT)
                }
            }
            NUMBER => {
                if text == b"0" && matches!(sc.ch, 120 | 88) && numeric == 0 {
                    numeric = 2
                } else if digit(sc.ch_prev) && matches!(sc.ch, 101 | 69) && numeric <= 1 {
                    numeric = 3
                } else if numeric == 2 && matches!(sc.ch,97..=102|65..=70) {
                } else if sc.ch == 46 {
                    numeric = if numeric == 0 { 1 } else { 9 }
                } else if !digit(sc.ch) {
                    if numeric == 9 {
                        sc.change_state(DEFAULT)
                    }
                    sc.set_state(DEFAULT)
                }
            }
            VARIABLE => {
                if sc.ch == 46 && !digit(sc.ch_next) {
                    sc.set_state(OPERATOR)
                } else if !word(sc.ch) {
                    sc.set_state(DEFAULT)
                }
            }
            COMOBJ => {
                if !word(sc.ch) {
                    sc.set_state(DEFAULT)
                }
            }
            STRING => {
                if string_indicator == 1 && sc.ch == 34
                    || string_indicator == 2 && sc.ch == 39
                    || string_indicator == 3 && sc.ch == 62
                {
                    sc.forward_set_state(DEFAULT);
                    string_indicator = 0
                } else {
                    let mut ended = false;
                    if sc.at_line_end {
                        string_indicator = 0;
                        if !continuation(source, source.line(sc.current_pos as isize)) {
                            sc.set_state(DEFAULT);
                            ended = true
                        }
                    }
                    if !ended && send_start(sc.ch) {
                        sc.set_state(SENT)
                    }
                }
            }
            SENT => {
                if sc.ch_prev == 125 && sc.ch != 125 {
                    sc.change_state(send_style(words, &text));
                    sc.set_state(STRING)
                } else {
                    let mut state = 1;
                    for &ch in &text {
                        if ch == b'{' && state == 1 {
                            state = 2
                        }
                        if state == 1 && !matches!(ch, b'+' | b'!' | b'^' | b'#') {
                            state = 0
                        }
                        if state == 2 {
                            break;
                        }
                    }
                    if state == 1 && !send_start(sc.ch) || state == 0 {
                        sc.change_state(STRING);
                        sc.set_state(STRING)
                    }
                }
                if sc.at_line_end {
                    sc.change_state(STRING);
                    sc.set_state(DEFAULT);
                    string_indicator = 0
                }
                if sc.state == STRING && send_start(sc.ch) {
                    sc.set_state(SENT)
                }
                if string_indicator == 1 && sc.ch == 34 || string_indicator == 2 && sc.ch == 39 {
                    sc.change_state(STRING);
                    sc.forward_set_state(DEFAULT)
                }
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.ch == 59 {
                sc.set_state(COMMENT)
            } else if sc.ch == 35 {
                sc.set_state(KEYWORD)
            } else if sc.ch == 36 {
                sc.set_state(VARIABLE)
            } else if sc.ch == 46 && !digit(sc.ch_next) {
                sc.set_state(OPERATOR)
            } else if sc.ch == 64 {
                sc.set_state(KEYWORD)
            } else if sc.ch == 60 && string_indicator == 3 {
                sc.set_state(STRING)
            } else if sc.ch == 34 {
                sc.set_state(STRING);
                string_indicator = 1
            } else if sc.ch == 39 {
                sc.set_state(STRING);
                string_indicator = 2
            } else if digit(sc.ch) || sc.ch == 46 && digit(sc.ch_next) {
                sc.set_state(NUMBER);
                numeric = 0
            } else if start_word(sc.ch) {
                sc.set_state(KEYWORD)
            } else if operator(sc.ch as u8 as i8 as i32) {
                sc.set_state(OPERATOR)
            } else if sc.at_line_end {
                sc.set_state(DEFAULT)
            }
        }
        sc.forward(1)
    }
    if sc.state == KEYWORD {
        let style = if matches!(saved.as_slice(), b"#cs" | b"#comments-start") {
            BLOCK
        } else {
            classified(words, &saved, sc.ch, true, sc.at_line_end).unwrap_or(DEFAULT)
        };
        sc.change_state(style);
        sc.set_state(style)
    }
    if sc.state == SENT {
        if sc.ch_prev == 125 && sc.ch != 125 {
            sc.change_state(send_style(words, &saved));
            sc.set_state(STRING)
        }
        if sc.at_line_end {
            sc.change_state(STRING);
            sc.set_state(DEFAULT)
        }
    }
    sc.complete();
}
fn stream(style: i32) -> bool {
    matches!(style, COMMENT | BLOCK)
}
fn first_style(source: Source, line: isize) -> i32 {
    let mut pos = source.line_start(line);
    let end = source.line_start(line + 1) - 1;
    while space(source.byte(pos, b' ')) && pos < end {
        pos += 1
    }
    source.style(pos)
}
unsafe fn notex_au3_fold(
    raw: *mut c_void,
    mut start: usize,
    length: usize,
    _initial: i32,
) {
    let source = Source(raw);
    let end = start + length;
    let comments = source.property("fold.comment", 0) != 0;
    let in_comment = source.property("fold.comment", 0) == 2;
    let compact = source.property("fold.compact", 1) != 0;
    let preprocessor = source.property("fold.preprocessor", 0) != 0;
    let mut line = source.line(start as isize);
    if start > 0 && line > 0 {
        line -= 1;
        start = source.line_start(line) as usize
    }
    let mut style = first_style(source, line);
    let mut previous_style = 0;
    while line > 0 && continuation(source, line) || line > 1 && continuation(source, line - 1) {
        line -= 1;
        start = source.line_start(line) as usize
    }
    if line > 0 {
        previous_style = first_style(source, line - 1)
    }
    let mut started = false;
    let mut ended = false;
    let mut text = Vec::new();
    let mut then_text = Vec::new();
    let mut then_last = false;
    let mut current = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next = current;
    let mut visible = 0;
    let mut previous = b' ';
    for i in start..end {
        let pos = i as isize;
        let ch = source.byte(pos, b' ');
        let following = source.byte(pos + 1, b' ');
        if word(ch as i8 as i32) {
            visible += 1
        }
        let char_style = source.style(pos);
        if started && !ended {
            if !word(ch as i8 as i32) {
                ended = true
            } else if text.len() < 10 {
                text.push(ch.to_ascii_lowercase())
            }
        }
        if !started && (word(ch as i8 as i32) || start_word(ch as i8 as i32) || ch == b';') {
            started = true;
            text.push(ch.to_ascii_lowercase())
        }
        if char_style != COMMENT {
            if then_last && word(ch as i8 as i32) {
                then_last = false
            }
            if ended && text == b"if" {
                if then_text.len() == 4 {
                    then_text.rotate_left(1);
                    then_text[3] = ch.to_ascii_lowercase();
                    if then_text == b"then" {
                        then_last = true
                    }
                } else {
                    then_text.push(ch.to_ascii_lowercase())
                }
            }
        }
        if ch == b'\r' && following != b'\n' || ch == b'\n' {
            if !text.is_empty() && previous != b'_' && (!stream(style) || in_comment) {
                if text == b"if" && then_last {
                    next += 1
                }
                if matches!(
                    text.as_slice(),
                    b"do" | b"for" | b"func" | b"while" | b"with" | b"#region"
                ) {
                    next += 1
                }
                if matches!(text.as_slice(), b"select" | b"switch") {
                    next += 2
                }
                if matches!(
                    text.as_slice(),
                    b"endfunc" | b"endif" | b"next" | b"until" | b"endwith" | b"wend"
                ) {
                    next -= 1;
                    current -= 1
                }
                if matches!(text.as_slice(), b"case" | b"else" | b"elseif") {
                    current -= 1
                }
                if matches!(text.as_slice(), b"endselect" | b"endswitch") {
                    next -= 2;
                    current -= 2
                }
                if text == b"#endregion" {
                    next -= 1
                }
            }
            let following_style = first_style(source, line + 1);
            if preprocessor && style == PREPROC {
                if previous_style != PREPROC && following_style == PREPROC {
                    next += 1
                } else if previous_style == PREPROC && following_style != PREPROC {
                    next -= 1
                }
            }
            if comments && stream(style) {
                if previous_style != style && stream(following_style) && following_style == style {
                    next += 1
                } else if stream(previous_style)
                    && following_style != COMMENT
                    && previous_style == COMMENT
                    && style == COMMENT
                {
                    next -= 1
                } else if stream(previous_style) && following_style != BLOCK && style == BLOCK {
                    next -= 1;
                    current -= 1
                }
            }
            let level = current
                | (next << 16)
                | if visible == 0 && compact { 0x1000 } else { 0 }
                | if current < next { 0x2000 } else { 0 };
            if level != source.level(line) {
                source.set_level(line, level)
            }
            line += 1;
            previous_style = style;
            style = following_style;
            current = next;
            visible = 0;
            if previous != b'_' {
                text.clear();
                then_text.clear();
                started = false;
                ended = false;
                then_last = false
            }
        }
        if !space(ch) {
            previous = ch;
            visible += 1
        }
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_au3(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_au3_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_au3(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_au3_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 60, // SCLEX_AU3
    name: c"au3",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_au3, folder: Some(lexilla_fold_au3), classes: &[] },
    word_list_descriptions: Some(&[c"#autoit keywords", c"#autoit functions", c"#autoit macros", c"#autoit Sent keys", c"#autoit Pre-processors", c"#autoit Special", c"#autoit Expand", c"#autoit UDF"]),
};
