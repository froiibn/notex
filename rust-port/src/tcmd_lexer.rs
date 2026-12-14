//! Take Command/TCC batch scanning and folding ported from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Source, keyword};
fn space(ch: u8) -> bool {
    matches!(ch, 9..=13 | 32)
}
fn op(ch: u8) -> bool {
    b"=+><|&!?*()".contains(&ch)
}
fn separator(ch: u8) -> bool {
    b"\\.; \t[]\"'/".contains(&ch)
}
fn get(line: &[u8], offset: usize) -> u8 {
    line.get(offset).copied().unwrap_or(0)
}
fn cstring(word: &[u8]) -> &[u8] {
    &word[..word.iter().position(|&ch| ch == 0).unwrap_or(word.len())]
}
fn var_length(w: &[u8]) -> usize {
    let mut n = 0;
    if w[0] == b'%' {
        if w[1] == b'~' {
            n = 2;
        } else if w[1] == b'%' && w[2] == b'~' {
            n += 1;
        } else {
            return 0;
        }
        while w[n] != 0 {
            if !b"ADFNPSTXZ".contains(&w[n].to_ascii_uppercase()) {
                return n;
            }
            n += 1;
        }
    }
    n
}
fn colour(s: Source, start: usize, offset: usize, len: usize, count: usize, style: i32) {
    s.colour_to(
        start as isize + offset as isize - 1 - (len - count) as isize,
        style,
    );
}
fn line(s: Source, words: *const c_void, buffer: &[u8], start: usize, end: usize) {
    let length = buffer.len();
    let mut offset = 0;
    let mut processing = true;
    let mut in_string = false;
    let mut special = Vec::new();
    while offset < length && space(buffer[offset]) {
        offset += 1;
    }
    s.colour_to(start as isize + offset as isize - 1, 0);
    if offset >= length {
        return;
    }
    if buffer[offset] == b':' {
        s.colour_to(
            end as isize,
            if get(buffer, offset + 1) == b':' {
                1
            } else {
                3
            },
        );
        return;
    }
    if get(buffer, offset).eq_ignore_ascii_case(&b'r')
        && get(buffer, offset + 1).eq_ignore_ascii_case(&b'e')
        && get(buffer, offset + 2).eq_ignore_ascii_case(&b'm')
        && (get(buffer, offset + 3) == 0 || space(get(buffer, offset + 3)))
    {
        s.colour_to(end as isize, 1);
        return;
    }
    if buffer[offset].is_ascii_alphabetic()
        && get(buffer, offset + 1) == b':'
        && (space(get(buffer, offset + 2))
            || (get(buffer, offset + 2) == b'\\' && space(get(buffer, offset + 3))))
    {
        s.colour_to(end as isize, 2);
        return;
    }
    if buffer[offset] == b'@' {
        s.colour_to((start + offset) as isize, 4);
        offset += 1;
    }
    while offset < length && space(buffer[offset]) {
        offset += 1;
    }
    while offset < length {
        if offset > start {
            s.colour_to(start as isize + offset as isize - 1, 0);
        }
        let mut word = [0u8; 260];
        let mut len = 0;
        while offset < length && len < 259 && !space(buffer[offset]) {
            word[len] = buffer[offset].to_ascii_lowercase();
            len += 1;
            offset += 1;
        }
        let mut n = 0;
        if separator(word[0]) {
            offset -= len - 1;
            s.colour_to(start as isize + offset as isize - 1, 0);
            if word[0] == b'"' {
                in_string = !in_string;
            }
        } else if word[0] == b':' && word[1] == b':' && processing {
            colour(s, start, offset, len, len, 0);
        } else if word[0] == b':' && offset > len && space(buffer[offset - len - 1]) {
            colour(s, start, offset, len, 0, 0);
            colour(s, start, offset, len, len, 10);
        } else if word[0] == b'!' {
            colour(s, start, offset, len, 0, 0);
            n += 1;
            while n < len && word[n] != b'!' && !op(word[n]) && !separator(word[n]) {
                n += 1;
            }
            if word[n] == b'!' {
                n += 1;
                colour(s, start, offset, len, n, 9);
            } else {
                n = 1;
                colour(s, start, offset, len, 1, 0);
            }
            offset -= len - n;
        } else if keyword(words, 0, cstring(&word)) && !in_string && processing {
            if [b"echo".as_slice(), b"path", b"prompt"].contains(&cstring(&word))
                || [b"echos".as_slice(), b"echoerr", b"echoserr"].contains(&special.as_slice())
            {
                processing = false;
            }
            colour(s, start, offset, len, len, 2);
        } else if word[0] != b'%' && word[0] != b'!' && !op(word[0]) && !in_string && processing {
            // sscanf's scanset leaves the previous special buffer unchanged on failure.
            let value: Vec<_> = cstring(&word)
                .iter()
                .copied()
                .take_while(|ch| !b".<>|&=\\/".contains(ch))
                .collect();
            if !value.is_empty() {
                special = value;
            }
            if [
                b"echo".as_slice(),
                b"echos",
                b"echoerr",
                b"echoserr",
                b"cd",
                b"path",
                b"prompt",
            ]
            .contains(&special.as_slice())
            {
                processing = false;
                n = special.len();
                colour(s, start, offset, len, n, 2);
                offset -= len - n;
            } else {
                while n < len
                    && word[n] != b'%'
                    && word[n] != b'!'
                    && !op(word[n])
                    && !separator(word[n])
                {
                    n += 1;
                }
                colour(s, start, offset, len, n, 0);
                offset -= len - n;
            }
        } else if word[0] == b'%' {
            colour(s, start, offset, len, 0, 0);
            let mut scan = 1;
            let mut count = 1;
            let style;
            if word[1] == b'[' {
                count += 1;
                while count < len && word[count] != b']' {
                    count += 1;
                }
                if word[count] == b']' {
                    count += 1;
                }
                style = 6;
            } else {
                while scan < len && word[scan] != b'%' && !op(word[scan]) && !separator(word[scan])
                {
                    scan += 1;
                }
                if (word[1].is_ascii_digit() || word[1] == b'*') && word[scan] != b'%' {
                    while word[count] != 0 && b"%0123456789*#$".contains(&word[count]) {
                        count += 1;
                    }
                    style = 6;
                } else if var_length(&word) != 0 {
                    count = var_length(&word);
                    style = 6;
                } else if word[1] != 0 && word[1] != b'%' {
                    if word[scan] == b'%' {
                        scan += 1;
                    }
                    count = scan;
                    style = 8;
                } else if len > 2
                    && word[1] == b'%'
                    && word[2] != b'%'
                    && !op(word[2])
                    && !separator(word[2])
                {
                    count = 2;
                    while word[count] != 0 && !op(word[count]) && !separator(word[count]) {
                        count += 1;
                    }
                    style = 6;
                } else if len > 1 && word[1] == b'%' {
                    count = 2;
                    style = 0;
                } else {
                    count = 1;
                    style = 0;
                }
            }
            colour(s, start, offset, len, count, style);
            offset -= len - count;
        } else if op(word[0]) {
            colour(s, start, offset, len, 0, 0);
            if matches!(word[0], b'|' | b'&') {
                colour(s, start, offset, len, 1, 7);
                offset -= len - 1;
                processing = true;
            } else {
                if matches!(word[0], b'>' | b'<') {
                    processing = true;
                }
                if !in_string || !matches!(word[0], b'(' | b')') {
                    colour(s, start, offset, len, 1, 7);
                }
                offset -= len - 1;
            }
        } else {
            while n < len
                && word[n] != b'%'
                && word[n] != b'!'
                && !op(word[n])
                && !separator(word[n])
            {
                n += 1;
            }
            colour(s, start, offset, len, n, 0);
            offset -= len - n;
        }
        while offset < length && space(buffer[offset]) {
            offset += 1;
        }
    }
    s.colour_to(end as isize, 0);
}
unsafe fn notex_tcmd_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
) {
    let s = Source(raw);
    s.start_at(start);
    s.start_segment(start);
    let mut buffer = Vec::new();
    let mut line_start = start;
    for p in start..start + length {
        let ch = s.byte(p as isize, 32);
        buffer.push(ch);
        if ch == 10 || (ch == 13 && s.byte(p as isize + 1, 32) != 10) || buffer.len() >= 16383 {
            line(s, words, &buffer, line_start, p);
            buffer.clear();
            line_start = p + 1;
        }
    }
    if !buffer.is_empty() {
        line(s, words, &buffer, line_start, start + length - 1);
    }
}
fn word(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'_')
}
unsafe fn notex_tcmd_fold(raw: *mut c_void, start: usize, length: usize) {
    let s = Source(raw);
    let mut line = s.line(start as isize);
    let mut level = s.level(line);
    let mut indent = 0;
    let mut token = Vec::new();
    let mut previous = s.byte(start as isize - 1, 32);
    for p in start..start + length {
        let ch = s.byte(p as isize, 10);
        let style = s.style(p as isize);
        let line_start = matches!(previous, 13 | 10) || p == 0;
        if style == 7 {
            if ch == b'(' {
                indent += 1;
            } else if ch == b')' {
                indent -= 1;
            }
        }
        if line_start && style == 2 {
            for j in 0..10 {
                let ch = s.byte((p + j) as isize, 32);
                if !word(ch) {
                    break;
                }
                if token.len() > j {
                    token[j] = ch;
                    token.truncate(j + 1);
                } else {
                    token.push(ch);
                }
            }
            token.make_ascii_uppercase();
            if [b"DO".as_slice(), b"IFF", b"SWITCH", b"TEXT"].contains(&token.as_slice()) {
                indent += 1;
            } else if [b"ENDDO".as_slice(), b"ENDIFF", b"ENDSWITCH", b"ENDTEXT"]
                .contains(&token.as_slice())
            {
                indent -= 1;
            }
        }
        if ch == 10 {
            if indent > 0 {
                level |= 0x2000;
            }
            if level != s.level(line) {
                s.set_level(line, level);
            }
            level += indent;
            if level & 0xfff < 0x400 {
                level = 0x400;
            }
            line += 1;
            indent = 0;
            level &= !0x2000;
            level &= !0x1000;
        }
        previous = ch;
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_tcmd(start: usize, length: isize, _: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_tcmd_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize) }
    }
}

fn lexilla_fold_tcmd(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_tcmd_fold(support::Source::of(styler).0, start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 103, // SCLEX_TCMD
    name: c"tcmd",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_tcmd, folder: Some(lexilla_fold_tcmd), classes: &[] },
    word_list_descriptions: Some(&[c"Internal Commands", c"Aliases"]),
};
