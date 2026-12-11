//! VHDL lexical and folding state machines ported from LexVHDL.cxx.
//! Copyright Phil Reid and Neil Hodgson. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword, operator};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const BANG: i32 = 2;
const NUMBER: i32 = 3;
const STRING: i32 = 4;
const OPERATOR: i32 = 5;
const IDENTIFIER: i32 = 6;
const STRING_EOL: i32 = 7;
const BLOCK: i32 = 15;
fn alnum(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphanumeric()
}
fn word(ch: i32) -> bool {
    alnum(ch) || matches!(ch, 46 | 95)
}
fn start_word(ch: i32) -> bool {
    alnum(ch) || ch == 95
}
fn comment_style(style: i32) -> bool {
    matches!(style, COMMENT | BANG | BLOCK)
}
unsafe fn notex_vhdl_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
) {
    let mut sc = Context::new(Source(raw), start, length, initial);
    let mut extended = false;
    while sc.more {
        let mut advance = true;
        match sc.state {
            OPERATOR => sc.set_state(DEFAULT),
            NUMBER => {
                if !word(sc.ch) && sc.ch != 35 {
                    sc.set_state(DEFAULT)
                }
            }
            IDENTIFIER => {
                if !extended && (!word(sc.ch) || sc.ch == 46) {
                    let text = sc.current(100, true);
                    for slot in 0..7 {
                        if keyword(words, slot, &text) {
                            sc.change_state(8 + slot as i32);
                            break;
                        }
                    }
                    sc.set_state(DEFAULT)
                } else if extended && (sc.ch == 92 || sc.at_line_end) {
                    extended = false;
                    sc.forward_set_state(DEFAULT);
                    advance = false;
                }
            }
            COMMENT | BANG => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT)
                }
            }
            STRING => {
                if sc.ch == 34 {
                    advance = false;
                    sc.forward(1);
                    if sc.ch == 34 {
                        sc.forward(1)
                    } else {
                        sc.set_state(DEFAULT)
                    }
                } else if sc.at_line_end {
                    advance = false;
                    sc.change_state(STRING_EOL);
                    sc.forward_set_state(DEFAULT)
                }
            }
            BLOCK
                if sc.ch == 42 && sc.ch_next == 47 => {
                    advance = false;
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT)
                }
            _ => {}
        }
        if sc.state == DEFAULT {
            if (48..=57).contains(&sc.ch) || sc.ch == 46 && (48..=57).contains(&sc.ch_next) {
                sc.set_state(NUMBER)
            } else if start_word(sc.ch) {
                sc.set_state(IDENTIFIER)
            } else if sc.matches(b"--") {
                sc.set_state(if sc.matches(b"--!") { BANG } else { COMMENT })
            } else if sc.matches(b"/*") {
                sc.set_state(BLOCK)
            } else if sc.ch == 34 {
                sc.set_state(STRING)
            } else if sc.ch == 39 {
                if sc.relative(2) == 39 && (sc.ch_next != 40 || sc.relative(4) != 39) {
                    sc.set_state(STRING);
                    sc.forward(2);
                    sc.forward_set_state(DEFAULT);
                    advance = false
                }
            } else if sc.ch == 92 {
                extended = true;
                sc.set_state(IDENTIFIER)
            } else if operator(sc.ch as u8 as i8 as i32) {
                sc.set_state(OPERATOR)
            }
        }
        if advance {
            sc.forward(1)
        }
    }
    sc.complete();
}
fn comment_line(source: Source, line: isize) -> bool {
    let start = source.line_start(line);
    let end = source.line_start(line + 1) - 1;
    for pos in start..end {
        let ch = source.byte(pos, b' ');
        if ch == b'-' && source.byte(pos + 1, b' ') == b'-' {
            return true;
        }
        if !matches!(ch, b' ' | b'\t') {
            return false;
        }
    }
    false
}
fn block_edge(source: Source, line: isize, edge: &[u8]) -> bool {
    let start = source.line_start(line);
    let end = source.line_start(line + 1) - 1;
    (start..end).any(|pos| source.style(pos) == BLOCK && source.matches(pos, edge))
}
fn fold_keyword(text: &[u8]) -> bool {
    matches!(
        text,
        b"architecture"
            | b"begin"
            | b"block"
            | b"case"
            | b"component"
            | b"else"
            | b"elsif"
            | b"end"
            | b"entity"
            | b"for"
            | b"generate"
            | b"loop"
            | b"package"
            | b"process"
            | b"record"
            | b"then"
            | b"procedure"
            | b"protected"
            | b"function"
            | b"when"
            | b"units"
    )
}
unsafe fn notex_vhdl_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    _initial: i32,
) {
    let source = Source(raw);
    let end = start + length;
    let comments = source.property("fold.comment", 1) != 0;
    let compact = source.property("fold.compact", 1) != 0;
    let at_else = source.property("fold.at.else", 1) != 0;
    let at_begin = source.property("fold.at.Begin", 1) != 0;
    let parentheses = source.property("fold.at.Parenthese", 1) != 0;
    let mut line = source.line(start as isize);
    let mut current = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next = current;
    let mut min_else = current;
    let mut min_begin = current;
    let mut visible = 0;
    let mut last = 0;
    let mut previous = Vec::new();
    let mut prev_end = 0;
    let mut j = start;
    while j > 0 {
        let pos = j as isize;
        let ch = i32::from(source.byte(pos, b' '));
        let before = i32::from(source.byte(pos - 1, b' '));
        let style = source.style(pos);
        if !comment_style(style) && source.style(pos - 1) != STRING && word(before) && !word(ch) {
            prev_end = j - 1
        }
        if !comment_style(style)
            && style != STRING
            && !word(before)
            && start_word(ch)
            && prev_end != 0
        {
            let text = source.range(j, prev_end + 1, 32, true);
            if fold_keyword(&text) {
                previous = text;
                break;
            }
        }
        j -= 1;
    }
    for pos in j + previous.len()..end {
        if !comment_style(source.style(pos as isize))
            && source.style(pos as isize) != STRING
            && source.byte(pos as isize, b' ') == b';'
            && previous == b"end"
        {
            previous = b";".to_vec()
        }
    }
    for i in start..end {
        let pos = i as isize;
        let ch = source.byte(pos, b' ');
        let following = source.byte(pos + 1, b' ');
        let before = source.byte(pos - 1, b' ');
        let style = source.style(pos);
        let eol = ch == b'\n' || ch == b'\r' && following != b'\n';
        if comments && eol {
            if comment_line(source, line) {
                if !comment_line(source, line - 1) && comment_line(source, line + 1) {
                    next += 1
                } else if comment_line(source, line - 1) && !comment_line(source, line + 1) {
                    next -= 1
                }
            } else {
                let open = block_edge(source, line, b"/*");
                let close = block_edge(source, line, b"*/");
                if open && !close {
                    next += 1
                } else if close && !open {
                    next -= 1
                }
            }
        }
        if style == OPERATOR && parentheses {
            if ch == b'(' {
                next += 1
            } else if ch == b')' {
                next -= 1
            }
        }
        if !comment_style(style) && style != STRING {
            if ch == b';' && previous == b"end" {
                previous = b";".to_vec()
            }
            if !word(i32::from(before)) && start_word(i32::from(ch)) {
                last = i
            }
            if word(i32::from(ch)) && !word(i32::from(following)) {
                let text = source.range(last, i + 1, 32, true);
                if fold_keyword(&text) {
                    let mut increase = false;
                    match text.as_slice() {
                        b"architecture" | b"case" | b"block" | b"loop" | b"package"
                        | b"process" | b"protected" | b"record" | b"then" | b"units" => {
                            increase = previous != b"end"
                        }
                        b"generate" => {
                            increase = !matches!(previous.as_slice(), b"end" | b"else" | b"case")
                        }
                        b"component" | b"entity" | b"configuration" => {
                            if previous != b"end" {
                                let mut cursor = last;
                                let mut ch_at = 0;
                                while cursor > 0 {
                                    cursor -= 1;
                                    ch_at = source.byte(cursor as isize, b' ');
                                    if cursor == 0
                                        || !matches!(ch_at, b' ' | b'\t' | b'\r' | b'\n')
                                            && !comment_style(source.style(cursor as isize))
                                    {
                                        break;
                                    }
                                }
                                increase = ch_at != b':'
                            }
                        }
                        b"procedure" | b"function" => {
                            if previous != b"end" {
                                let mut depth = 0;
                                for cursor in i + 1..source.length() {
                                    let p = cursor as isize;
                                    let c = source.byte(p, b' ');
                                    if c == b'(' {
                                        depth += 1
                                    }
                                    if c == b')' {
                                        depth -= 1
                                    }
                                    if depth == 0
                                        && !comment_style(source.style(p))
                                        && source.style(p) != STRING
                                        && !word(i32::from(source.byte(p - 1, b' ')))
                                        && (c | 32) == b'i'
                                        && (source.byte(p + 1, b' ') | 32) == b's'
                                        && !word(i32::from(source.byte(p + 2, b' ')))
                                    {
                                        increase = true;
                                        break;
                                    }
                                    if depth == 0 && c == b';' {
                                        break;
                                    }
                                }
                            }
                        }
                        b"end" | b"elsif" => next -= 1,
                        b"else" => {
                            if previous != b"when" {
                                min_else = next - 1
                            }
                        }
                        b"begin" => {
                            if matches!(
                                previous.as_slice(),
                                b"architecture" | b"function" | b"procedure" | b"generate"
                            ) {
                                min_begin = next - 1
                            }
                        }
                        _ => {}
                    }
                    if increase {
                        min_else = min_else.min(next);
                        next += 1
                    }
                    previous = text;
                }
            }
        }
        if eol {
            let mut use_level = current;
            if at_else {
                use_level = use_level.min(min_else)
            }
            if at_begin {
                use_level = use_level.min(min_begin)
            }
            let mut level = use_level | (next << 16);
            if visible == 0 && compact {
                level |= 0x1000
            }
            if use_level < next {
                level |= 0x2000
            }
            if level != source.level(line) {
                source.set_level(line, level)
            }
            line += 1;
            current = next;
            min_else = current;
            min_begin = current;
            visible = 0;
        }
        if !(ch == b' ' || (9..=13).contains(&ch)) {
            visible += 1
        }
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_vhdl(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_vhdl_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_vhdl(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_vhdl_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 64, // SCLEX_VHDL
    name: c"vhdl",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_vhdl, folder: Some(lexilla_fold_vhdl), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords", c"Operators", c"Attributes", c"Standard Functions", c"Standard Packages", c"Standard Types", c"User Words"]),
};
