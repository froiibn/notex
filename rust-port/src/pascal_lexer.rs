//! Pascal/Delphi lexical and folding logic from LexPascal.cxx.
//! Copyright Laurent le Tynevez, Simon Steele, Mathias Rauen and Marko Njezic. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexer_support as support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const ID: i32 = 1;
const COMMENT: i32 = 2;
const COMMENT2: i32 = 3;
const LINE: i32 = 4;
const PREPROC: i32 = 5;
const PREPROC2: i32 = 6;
const NUMBER: i32 = 7;
const HEX: i32 = 8;
const WORD: i32 = 9;
const STRING: i32 = 10;
const STRING_EOL: i32 = 11;
const CHARACTER: i32 = 12;
const OPERATOR: i32 = 13;
const ASM: i32 = 14;
const MULTILINE: i32 = 15;
const IN_ASM: i32 = 0x1000;
const PROPERTY: i32 = 0x2000;
const EXPORT: i32 = 0x4000;
const IN_PREPROC: i32 = 0x100;
const RECORD: i32 = 0x200;
fn alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn word(ch: i32) -> bool {
    alpha(ch) || digit(ch) || ch == 95 || ch >= 128
}
fn word_start(ch: i32) -> bool {
    alpha(ch) || ch == 95 || ch >= 128
}
fn hex(ch: i32) -> bool {
    digit(ch) || (65..=70).contains(&ch) || (97..=102).contains(&ch)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn stream(style: i32) -> bool {
    matches!(style, COMMENT | COMMENT2)
}
fn classify(sc: &mut Context, words: *const c_void, state: &mut i32, smart: bool) {
    let text = sc.current(100, true);
    if keyword(words, 0, &text) {
        if *state & IN_ASM != 0 {
            if text == b"end" && sc.relative(-4) != 64 {
                *state &= !IN_ASM;
                sc.change_state(WORD)
            } else {
                sc.change_state(ASM)
            }
        } else {
            let mut ignore = false;
            if text == b"asm" {
                *state |= IN_ASM
            } else if smart {
                match text.as_slice() {
                    b"property" => *state |= PROPERTY,
                    b"exports" => *state |= EXPORT,
                    b"index" if *state & (PROPERTY | EXPORT) == 0 => ignore = true,
                    b"name" if *state & EXPORT == 0 => ignore = true,
                    b"read" | b"write" | b"default" | b"nodefault" | b"stored" | b"implements"
                    | b"readonly" | b"writeonly" | b"add" | b"remove"
                        if *state & PROPERTY == 0 =>
                    {
                        ignore = true
                    }
                    _ => {}
                }
            }
            if !ignore {
                sc.change_state(WORD)
            }
        }
    } else if *state & IN_ASM != 0 {
        sc.change_state(ASM)
    }
    sc.set_state(DEFAULT)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_pascal_lex(
    raw: *mut c_void,
    words: *const c_void,
    mut start: usize,
    length: usize,
    mut initial: i32,
    smart: bool,
) {
    let source = Source(raw);
    let end = start + length;
    if initial == MULTILINE && start > 0 {
        let mut line = (source.line(start as isize) - 1).max(0);
        while line > 0 && source.style(source.line_start(line)) == MULTILINE {
            line -= 1
        }
        start = source.line_start(line) as usize;
        initial = if start == 0 {
            0
        } else {
            source.style(start as isize - 1)
        }
    }
    let mut state = 0;
    let mut quote_count = 0;
    let mut indent = true;
    let mut sc = Context::new(source, start, end - start, initial);
    if sc.current_line > 0 {
        state = source.line_state(sc.current_line - 1)
    }
    while sc.more {
        if sc.at_line_start {
            indent = true
        }
        match sc.state {
            NUMBER => {
                if !(digit(sc.ch) || matches!(sc.ch, 46 | 45 | 43 | 101 | 69))
                    || sc.ch == 46 && sc.ch_next == 46
                    || matches!(sc.ch, 43 | 45) && !matches!(sc.ch_prev, 69 | 101)
                {
                    sc.set_state(DEFAULT)
                }
            }
            ID => {
                if !word(sc.ch) {
                    classify(&mut sc, words, &mut state, smart)
                }
            }
            HEX => {
                if !hex(sc.ch) {
                    sc.set_state(DEFAULT)
                }
            }
            COMMENT | PREPROC => {
                if sc.ch == 125 {
                    sc.forward_set_state(DEFAULT)
                }
            }
            COMMENT2 | PREPROC2 => {
                if sc.matches(b"*)") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT)
                }
            }
            LINE => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT)
                }
            }
            STRING => {
                if sc.at_line_end {
                    sc.change_state(STRING_EOL)
                } else if sc.ch == 39 && sc.ch_next == 39 {
                    sc.forward(1)
                } else if sc.ch == 39 {
                    sc.forward_set_state(DEFAULT)
                }
            }
            STRING_EOL => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT)
                }
            }
            MULTILINE => {
                if indent {
                    indent = matches!(sc.ch, 32 | 9);
                    if sc.matches(b"'''") {
                        let mut count = 3;
                        while sc.relative_character(count) == 39 {
                            count += 1
                        }
                        if count >= quote_count {
                            sc.forward(quote_count);
                            sc.set_state(DEFAULT)
                        }
                    }
                }
            }
            CHARACTER => {
                if !hex(sc.ch) && sc.ch != 36 {
                    sc.set_state(DEFAULT)
                }
            }
            OPERATOR => {
                if smart && sc.ch_prev == 59 {
                    state &= !(PROPERTY | EXPORT)
                }
                sc.set_state(DEFAULT)
            }
            ASM => sc.set_state(DEFAULT),
            _ => {}
        }
        if sc.state == DEFAULT {
            if digit(sc.ch) && state & IN_ASM == 0 {
                sc.set_state(NUMBER)
            } else if word_start(sc.ch) {
                sc.set_state(ID)
            } else if sc.ch == 36 && state & IN_ASM == 0 {
                sc.set_state(HEX)
            } else if sc.matches(b"{$") {
                sc.set_state(PREPROC)
            } else if sc.ch == 123 {
                sc.set_state(COMMENT)
            } else if sc.matches(b"(*$") {
                sc.set_state(PREPROC2)
            } else if sc.matches(b"(*") {
                sc.set_state(COMMENT2);
                sc.forward(1)
            } else if sc.matches(b"//") {
                sc.set_state(LINE)
            } else if sc.ch == 39 {
                if sc.matches(b"'''") {
                    quote_count = 3;
                    while sc.relative_character(quote_count) == 39 {
                        quote_count += 1
                    }
                    if quote_count % 2 == 1 && matches!(sc.relative_character(quote_count), 10 | 13)
                    {
                        sc.set_state(MULTILINE);
                        sc.forward(quote_count)
                    } else {
                        sc.set_state(STRING)
                    }
                } else {
                    sc.set_state(STRING)
                }
            } else if sc.ch == 35 {
                sc.set_state(CHARACTER)
            } else if (0..128).contains(&sc.ch)
                && b"#$&'()*+,-./:;<=>@[]^{}".contains(&(sc.ch as u8))
                && state & IN_ASM == 0
            {
                sc.set_state(OPERATOR)
            } else if state & IN_ASM != 0 {
                sc.set_state(ASM)
            }
        }
        if sc.at_line_end {
            source.set_line_state(sc.current_line, state)
        }
        sc.forward(1)
    }
    if sc.state == ID && word(sc.ch_prev) {
        classify(&mut sc, words, &mut state, smart)
    }
    sc.complete();
}
fn comment_line(source: Source, line: isize) -> bool {
    for pos in source.line_start(line)..source.line_start(line + 1) - 1 {
        let ch = source.byte(pos, b' ');
        if ch == b'/' && source.byte(pos + 1, b' ') == b'/' && source.style(pos) == LINE {
            return true;
        } else if !matches!(ch, b' ' | b'\t') {
            return false;
        }
    }
    false
}
fn forward_word(source: Source, pos: isize, max: usize, letters_only: bool) -> Vec<u8> {
    let mut text = Vec::new();
    for offset in 0..max - 1 {
        let ch = source.byte(pos + offset as isize, b' ');
        if !alpha(i32::from(ch)) && (letters_only || !digit(i32::from(ch)) && ch != b'_') {
            break;
        }
        text.push(ch.to_ascii_lowercase())
    }
    text
}
fn preprocessor(source: Source, pos: isize, level: &mut i32, state: &mut i32) {
    let text = forward_word(source, pos, 11, true);
    let mut nested = (*state & 0xff) as u32;
    if matches!(
        text.as_slice(),
        b"if" | b"ifdef" | b"ifndef" | b"ifopt" | b"region"
    ) {
        nested += 1;
        *state = (*state & !0xff) | (nested as i32 & 0xff) | IN_PREPROC;
        *level += 1
    } else if matches!(text.as_slice(), b"endif" | b"ifend" | b"endregion") {
        nested = nested.wrapping_sub(1);
        *state = (*state & !0xff) | (nested as i32 & 0xff);
        if nested == 0 {
            *state &= !IN_PREPROC
        }
        *level = (*level - 1).max(0x400)
    }
}
fn skip(source: Source, pos: isize, end: isize, chars: bool) -> isize {
    let mut current = pos + 1;
    while current < end {
        let ch = source.byte(current, b' ');
        if !matches!(ch, b' ' | b'\t' | b'\r' | b'\n')
            && !stream(source.style(current))
            && !(chars && (alpha(i32::from(ch)) || digit(i32::from(ch)) || ch == b'_'))
        {
            break;
        }
        current += 1
    }
    current
}
fn fold_word(
    source: Source,
    start: isize,
    end: isize,
    last: isize,
    pos: isize,
    level: &mut i32,
    state: &mut i32,
) {
    let text = source.range(last as usize, pos as usize + 1, 100, true);
    match text.as_slice() {
        b"record" => {
            *state |= RECORD;
            *level += 1
        }
        b"begin" | b"asm" | b"try" => *level += 1,
        b"case" if *state & RECORD == 0 => *level += 1,
        b"class" | b"object" => {
            let mut ignore = false;
            let mut next = skip(source, pos, end, false);
            if next < end {
                if source.byte(next, b' ') == b';' {
                    ignore = true
                } else if text == b"class" {
                    if source.byte(next, b' ') == b'(' {
                        next = skip(source, next, end, true);
                        if next < end && source.byte(next, b' ') == b')' {
                            next = skip(source, next, end, false);
                            if next < end && source.byte(next, b' ') == b';' {
                                ignore = true
                            }
                        }
                    } else {
                        let ch = i32::from(source.byte(next, b' '));
                        if alpha(ch) || ch == 95 {
                            let after = forward_word(source, next, 11, false);
                            if matches!(
                                after.as_slice(),
                                b"procedure"
                                    | b"function"
                                    | b"of"
                                    | b"var"
                                    | b"property"
                                    | b"operator"
                            ) {
                                ignore = true
                            }
                        }
                    }
                }
            }
            if !ignore {
                *level += 1
            }
        }
        b"interface" => {
            let mut ignore = true;
            let mut back = last - 1;
            while back >= start {
                let ch = source.byte(back, b' ');
                if !matches!(ch, b' ' | b'\t' | b'\r' | b'\n') && !stream(source.style(back)) {
                    break;
                }
                back -= 1
            }
            if back >= start && source.byte(back, b' ') == b'=' {
                ignore = false
            }
            if !ignore {
                let next = skip(source, pos, end, false);
                if next < end && source.byte(next, b' ') == b';' {
                    ignore = true
                }
            }
            if !ignore {
                *level += 1
            }
        }
        b"dispinterface" => {
            let next = skip(source, pos, end, false);
            if !(next < end && source.byte(next, b' ') == b';') {
                *level += 1
            }
        }
        b"end" => {
            *state &= !RECORD;
            *level = (*level - 1).max(0x400)
        }
        _ => {}
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_pascal_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    mut initial: i32,
    flags: u32,
) {
    let source = Source(raw);
    let mut start = start as isize;
    let end = start + length as isize;
    let mut line = source.line(start);
    if line > 0 {
        line -= 1;
        start = source.line_start(line);
        initial = if start > 0 {
            source.style(start - 1)
        } else {
            0
        }
    }
    let mut previous = source.level(line) & 0xfff;
    let mut current = previous;
    let mut state = if line > 0 {
        source.line_state(line - 1) & 0xfff
    } else {
        0
    };
    let mut visible = 0;
    let mut last = 0;
    let mut style = initial;
    for pos in start..end {
        let ch = source.byte(pos, b' ');
        let following = source.byte(pos + 1, b' ');
        let old = style;
        style = source.style(pos);
        let next_style = source.style(pos + 1);
        let eol = ch == b'\n' || ch == b'\r' && following != b'\n';
        if flags & 1 != 0 && stream(style) {
            if !stream(old) {
                current += 1
            } else if !stream(next_style) && !eol {
                current -= 1
            }
        }
        if flags & 1 != 0 && eol && comment_line(source, line) {
            if !comment_line(source, line - 1) && comment_line(source, line + 1) {
                current += 1
            } else if comment_line(source, line - 1) && !comment_line(source, line + 1) {
                current -= 1
            }
        }
        if flags & 2 != 0 {
            if style == PREPROC && ch == b'{' && following == b'$' {
                preprocessor(source, pos + 2, &mut current, &mut state)
            } else if style == PREPROC2
                && ch == b'('
                && following == b'*'
                && source.byte(pos + 2, b' ') == b'$'
            {
                preprocessor(source, pos + 3, &mut current, &mut state)
            }
        }
        if old != WORD && style == WORD {
            last = pos
        }
        if old == WORD
            && state & IN_PREPROC == 0
            && word(i32::from(ch))
            && !word(i32::from(following))
        {
            fold_word(source, start, end, last, pos, &mut current, &mut state)
        }
        if !space(i32::from(ch)) {
            visible += 1
        }
        if eol {
            let level = previous
                | if visible == 0 && flags & 4 != 0 {
                    0x1000
                } else {
                    0
                }
                | if current > previous && visible > 0 {
                    0x2000
                } else {
                    0
                };
            if level != source.level(line) {
                source.set_level(line, level)
            }
            source.set_line_state(line, (source.line_state(line) & !0xfff) | state);
            line += 1;
            previous = current;
            visible = 0
        }
    }
    source.set_level(
        line,
        previous
            | if visible == 0 && flags & 4 != 0 {
                0x1000
            } else {
                0
            },
    );
}
