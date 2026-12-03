//! Diagnostic and ANSI sequence recognition ported from Lexilla's LexErrorList.
use std::ffi::c_void;
use crate::lexer_support as support;
use support::Source;

fn find(text: &[u8], token: &[u8]) -> Option<usize> {
    text.windows(token.len()).position(|part| part == token)
}
fn contains(text: &[u8], token: &[u8]) -> bool {
    find(text, token).is_some()
}
fn ordered(text: &[u8], a: &[u8], b: &[u8]) -> bool {
    find(text, a).is_some_and(|i| contains(&text[i + a.len()..], b))
}
fn gcc_excerpt(mut text: &[u8]) -> bool {
    while !text.is_empty() {
        if text.len() >= 3 && text[0] == b' ' && text[1] == b'|' && matches!(text[2], b' ' | b'+') {
            return true;
        }
        if !matches!(text[0], b' ' | b'+') && !text[0].is_ascii_digit() {
            return false;
        }
        text = &text[1..];
    }
    true
}
fn bash(text: &[u8]) -> bool {
    let Some(i) = find(text, b": line ") else {
        return false;
    };
    let rest = &text[i + 7..];
    let count = rest.iter().take_while(|ch| ch.is_ascii_digit()).count();
    count > 0 && rest.get(count) == Some(&b':')
}
fn recognise(text: &[u8], value: &mut isize) -> i32 {
    if text.is_empty() {
        return 0;
    }
    match text[0] {
        b'>' => return 4,
        b'<' => return 12,
        b'!' => return 10,
        b'+' => return if text.starts_with(b"+++ ") { 13 } else { 11 },
        b'-' => return if text.starts_with(b"--- ") { 13 } else { 12 },
        _ => {}
    }
    if text.starts_with(b"cf90-") {
        return 18;
    }
    if text.starts_with(b"fortcom:") {
        return 17;
    }
    if contains(text, b"File \"") && contains(text, b", line ") {
        return 1;
    }
    if contains(text, b" in ") && contains(text, b" on line ") {
        return 14;
    }
    if (text.starts_with(b"Error ") || text.starts_with(b"Warning "))
        && ordered(text, b" at (", b") : ")
    {
        return 16;
    }
    if text.starts_with(b"Error ") || text.starts_with(b"Warning ") {
        return 5;
    }
    if contains(text, b"at line ") && contains(text, b"file ") {
        return 8;
    }
    if ordered(text, b" at ", b" line ") {
        return 6;
    }
    if text.starts_with(b"   at ") && contains(text, b":line ") {
        return 7;
    }
    if text.starts_with(b"Line ") && contains(text, b", file ") {
        return 15;
    }
    if text.starts_with(b"line ") && contains(text, b" column ") {
        return 19;
    }
    if text.starts_with(b"\tat ") && contains(text, b"(") && contains(text, b".java:") {
        return 20;
    }
    if text.starts_with(b"In file included from ") || text.starts_with(b"                 from ") {
        return 22;
    }
    if text.starts_with(b"NMAKE : fatal error")
        || contains(text, b"warning LNK")
        || contains(text, b"error LNK")
    {
        return 3;
    }
    if bash(text) {
        return 26;
    }
    if gcc_excerpt(text) {
        return 25;
    }
    let initial_tab = text[0] == b'\t';
    let mut colon_part = false;
    let mut ctags = !initial_tab;
    // States follow the original recognizer, including its delayed acceptance.
    let mut state = 0;
    for (i, &ch) in text.iter().enumerate() {
        let next = text.get(i + 1).copied().unwrap_or(b' ');
        match state {
            0 => {
                if ch == b':' {
                    if !matches!(next, b'\\' | b'/' | b' ') {
                        state = 1;
                    } else if next == b' ' {
                        colon_part = true;
                    }
                } else if ch == b'(' && (b'1'..=b'9').contains(&next) && !initial_tab {
                    state = 5;
                } else if ch == b'\t' && ctags {
                    state = 11;
                } else if ch == b' ' {
                    ctags = false;
                }
            }
            1 => {
                state = if ch == b'-' || ch.is_ascii_digit() {
                    2
                } else {
                    16
                }
            }
            2 => {
                if ch == b':' {
                    state = 3;
                    *value = (i + 1) as isize;
                } else if !ch.is_ascii_digit() {
                    state = 16;
                }
            }
            3 => {
                if !ch.is_ascii_digit() {
                    state = 4;
                    if ch == b':' {
                        *value = (i + 1) as isize;
                    }
                    break;
                }
            }
            5 => state = if ch.is_ascii_digit() { 6 } else { 16 },
            6 => {
                if ch == b',' {
                    state = 9;
                } else if ch == b')' {
                    state = 7;
                } else if ch != b' ' && !ch.is_ascii_digit() {
                    state = 16;
                }
            }
            7 => {
                if ch == b' ' && next == b':' {
                    state = 8;
                } else if (ch == b':' && next == b' ') || ch == b' ' {
                    let rest = &text[(i + if ch == b' ' { 1 } else { 2 }).min(text.len())..];
                    let end = rest
                        .iter()
                        .take_while(|ch| ch.is_ascii_alphabetic())
                        .count();
                    state = if [
                        b"error".as_slice(),
                        b"warning",
                        b"fatal",
                        b"catastrophic",
                        b"note",
                        b"remark",
                    ]
                    .iter()
                    .any(|word| rest[..end].eq_ignore_ascii_case(word))
                    {
                        8
                    } else {
                        16
                    };
                } else {
                    state = 16;
                }
            }
            9 => {
                if ch == b')' {
                    state = 10;
                    break;
                } else if ch != b' ' && !ch.is_ascii_digit() {
                    state = 16;
                }
            }
            11 => {
                if ch == b'\t' {
                    state = 12;
                }
            }
            12 => {
                if text[i - 1] == b'\t' && ((ch == b'/' && next == b'^') || ch.is_ascii_digit()) {
                    state = 15;
                    break;
                } else if ch == b'/' && next == b'^' {
                    state = 13;
                }
            }
            13
                if ch == b'$' && next == b'/' => {
                    state = 14;
                    break;
                }
            _ => {}
        }
    }
    match state {
        4 => {
            if colon_part {
                8
            } else {
                2
            }
        }
        8 | 10 => 3,
        14 | 15 => 9,
        _ => {
            if colon_part && contains(text, b": warning C") {
                3
            } else {
                0
            }
        }
    }
}
fn sequence_end(ch: u8) -> bool {
    ch == 0 || (b'@'..=b'~').contains(&ch)
}
fn sequence_style(text: &[u8]) -> i32 {
    let (mut bold, mut style, mut i) = (false, 0, 0);
    while i < text.len() && !sequence_end(text[i]) {
        if text[i].is_ascii_digit() {
            let mut base = (text[i] - b'0') as i32;
            if text.get(i + 1).is_some_and(u8::is_ascii_digit) {
                i += 1;
                base = base * 10 + (text[i] - b'0') as i32;
            }
            match base {
                0 => {
                    style = 0;
                    bold = false;
                }
                1 => {
                    bold = true;
                    if style == 0 {
                        style = 40;
                    }
                }
                30..=37 => style = base + 10,
                90..=97 => style = base - 42,
                _ => {}
            }
        }
        i += 1;
    }
    if bold && (40..=47).contains(&style) {
        style += 8;
    }
    style
}
fn colour(source: Source, text: &[u8], end: usize, separate: bool, escapes: bool) {
    let mut value = -1;
    let style = recognise(text, &mut value);
    if escapes && contains(text, b"\x1b[") {
        let start = end as isize - text.len() as isize;
        let mut portion = 0;
        let mut portion_style = style;
        while let Some(offset) = find(
            &text[portion
                ..text
                    .iter()
                    .position(|&ch| ch == 0)
                    .unwrap_or(text.len())
                    .max(portion)],
            b"\x1b[",
        ) {
            let seq = portion + offset;
            if seq > portion {
                source.colour_to(start + seq as isize, portion_style);
            }
            let mut finish = seq + 2;
            while finish < text.len() && !sequence_end(text[finish]) {
                finish += 1;
            }
            let ch = text.get(finish).copied().unwrap_or(0);
            let end_sequence = start + finish as isize + 1;
            match ch {
                0 => {
                    source.colour_to(end as isize, 24);
                    return;
                }
                b'm' => {
                    source.colour_to(end_sequence, 23);
                    portion_style = sequence_style(&text[seq + 2..]);
                }
                b'K' => source.colour_to(end_sequence, 23),
                _ => {
                    source.colour_to(end_sequence, 24);
                    portion_style = style;
                }
            }
            portion = finish + 1;
        }
        source.colour_to(end as isize, portion_style);
    } else if separate && value >= 0 {
        source.colour_to(end as isize - text.len() as isize + value, style);
        source.colour_to(end as isize, 21);
    } else {
        source.colour_to(end as isize, style);
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_errorlist_lex(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    separate: bool,
    escapes: bool,
) {
    let source = Source(accessor);
    source.start_at(start);
    source.start_segment(start);
    let mut buffer = Vec::new();
    for i in start..start + length {
        let ch = source.byte(i as isize, b'\0');
        buffer.push(ch);
        if ch == b'\n' || (ch == b'\r' && source.byte(i as isize + 1, b'\0') != b'\n') {
            colour(source, &buffer, i, separate, escapes);
            buffer.clear();
        }
    }
    if !buffer.is_empty() {
        colour(source, &buffer, start + length - 1, separate, escapes);
    }
    source.flush();
}
