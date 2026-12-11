//! Byte styling and folding for Lexilla's diff lexer.
//! Ported from lexilla/lexers/LexDiff.cxx, Copyright 1998-2001 by Neil Hodgson.
//! See lexilla/License.txt for license terms.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range},
};
use std::ffi::{c_char, c_void};

const CHUNK: usize = 4096;
const FOLD_BASE: i32 = 0x400;
const FOLD_NUMBER_MASK: i32 = 0x0fff;
const FOLD_HEADER: i32 = 0x2000;

// Scintilla's numeric style ABI is defined in SciLexer.h.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
enum Style {
    Default = 0,
    Comment = 1,
    Command = 2,
    Header = 3,
    Position = 4,
    Deleted = 5,
    Added = 6,
    Changed = 7,
    PatchAdd = 8,
    PatchDelete = 9,
    RemovedPatchAdd = 10,
    RemovedPatchDelete = 11,
}

// The native adapter's callbacks over the Rust lexer runtime; `styler` is an
// `Accessor`. An IDocument can still unwind a native exception through them.
#[inline]
unsafe fn accessor<'a>(styler: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *styler.cast::<Accessor>() }
}

unsafe fn notex_diff_read(styler: *mut c_void, start: usize, count: usize, text: *mut u8) {
    let styler = unsafe { accessor(styler) };
    let has_next = start.wrapping_add(count) < styler.length() as usize;
    unsafe {
        styler.multi_byte_access().get_char_range(
            text,
            start as isize,
            count.wrapping_add(usize::from(has_next)) as isize,
        )
    };
    if !has_next {
        unsafe { *text.add(count) = 0 };
    }
}

unsafe fn notex_diff_colour_to(styler: *mut c_void, end: usize, style: i32) {
    unsafe { accessor(styler) }.colour_to(end.wrapping_sub(1), style);
}

unsafe fn notex_diff_line(styler: *mut c_void, position: usize) -> isize {
    unsafe { accessor(styler) }.get_line(position as isize)
}

unsafe fn notex_diff_line_start(styler: *mut c_void, line: isize) -> isize {
    unsafe { accessor(styler) }.line_start(line)
}

unsafe fn notex_diff_style(styler: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a char.
    i32::from(unsafe { accessor(styler) }.style_at(position) as i8)
}

unsafe fn notex_diff_byte(styler: *mut c_void, position: isize) -> u8 {
    unsafe { accessor(styler) }.at(position)
}

unsafe fn notex_diff_level(styler: *mut c_void, line: isize) -> i32 {
    unsafe { accessor(styler) }.level_at(line)
}

unsafe fn notex_diff_set_level(styler: *mut c_void, line: isize, level: i32) {
    unsafe { accessor(styler) }.set_level(line, level);
}

fn lex_diff(start: usize, length: isize, _: i32, _: Keywords, styler: &mut Accessor) {
    if valid_range(start, length, styler.length()) {
        styler.start_at(start);
        styler.start_segment(start);
        let styler: *mut Accessor = styler;
        unsafe { notex_diff_lex(styler.cast(), start, start + length as usize) };
    }
}

fn fold_diff(start: usize, length: isize, _: i32, _: Keywords, styler: &mut Accessor) {
    if valid_range(start, length, styler.length()) {
        let styler: *mut Accessor = styler;
        unsafe { notex_diff_fold(styler.cast(), start as isize, start as isize + length) };
    }
}

pub static MODULE: LexerModule = LexerModule {
    language: 16, // SCLEX_DIFF
    name: c"diff",
    create: Create::Functions { lexer: lex_diff, folder: Some(fold_diff), classes: &[] },
    word_list_descriptions: Some(&[]),
};

unsafe extern "C" {
    fn atoi(text: *const c_char) -> i32;
}

// The caller appends a NUL, so the native numeric conversion has the same
// bounded input and CRT overflow semantics as the original lexer.
fn classify(line: &[u8]) -> Style {
    let fourth = line.get(3).copied().unwrap_or_default();
    let numbered_position = || {
        let suffix = line[4..].as_ptr().cast();
        (unsafe { atoi(suffix) != 0 })
            && !line
                .iter()
                .take_while(|&&byte| byte != 0)
                .any(|&byte| byte == b'/')
    };

    if line.starts_with(b"diff ") || line.starts_with(b"Index: ") {
        Style::Command
    } else if line.starts_with(b"---") && fourth != b'-' {
        match fourth {
            b' ' if numbered_position() => Style::Position,
            b'\r' | b'\n' => Style::Position,
            b' ' => Style::Header,
            _ => Style::Deleted,
        }
    } else if line.starts_with(b"+++ ") {
        if numbered_position() {
            Style::Position
        } else {
            Style::Header
        }
    } else if line.starts_with(b"====") || line.starts_with(b"? ") {
        Style::Header
    } else if line.starts_with(b"***") {
        if fourth == b'*' || (fourth == b' ' && numbered_position()) {
            Style::Position
        } else {
            Style::Header
        }
    } else {
        match line {
            [b'@' | b'0'..=b'9', ..] => Style::Position,
            [b'+', b'+', ..] => Style::PatchAdd,
            [b'+', b'-', ..] => Style::PatchDelete,
            [b'-', b'+', ..] => Style::RemovedPatchAdd,
            [b'-', b'-', ..] => Style::RemovedPatchDelete,
            [b'-' | b'<', ..] => Style::Deleted,
            [b'+' | b'>', ..] => Style::Added,
            [b'!', ..] => Style::Changed,
            [b' ', ..] => Style::Default,
            _ => Style::Comment,
        }
    }
}

fn finish_line(line: &mut Vec<u8>) -> Style {
    line.push(0);
    let style = classify(line);
    line.clear();
    style
}

fn style_chunk(
    line: &mut Vec<u8>,
    start: usize,
    bytes_with_lookahead: &[u8],
    mut colour: impl FnMut(usize, Style),
) {
    for (index, pair) in bytes_with_lookahead.windows(2).enumerate() {
        let byte = pair[0];
        if byte == b'\n' || (byte == b'\r' && pair[1] != b'\n') {
            colour(start + index + 1, finish_line(line));
        } else {
            line.push(byte);
        }
    }
}

unsafe fn notex_diff_lex(styler: *mut c_void, start: usize, end: usize) {
    let mut text = [0; CHUNK + 1];
    let mut line = Vec::new();
    let mut position = start;
    while position < end {
        let count = (end - position).min(CHUNK);
        unsafe { notex_diff_read(styler, position, count, text.as_mut_ptr()) };
        style_chunk(&mut line, position, &text[..=count], |end, style| unsafe {
            notex_diff_colour_to(styler, end, style as i32)
        });
        position += count;
    }
    if !line.is_empty() {
        let style = finish_line(&mut line);
        unsafe { notex_diff_colour_to(styler, end, style as i32) };
    }
}

fn fold_level(style: i32, starts_with_minus: bool, previous: i32) -> i32 {
    if style == Style::Command as i32 {
        FOLD_BASE | FOLD_HEADER
    } else if style == Style::Header as i32 {
        (FOLD_BASE + 1) | FOLD_HEADER
    } else if style == Style::Position as i32 && !starts_with_minus {
        (FOLD_BASE + 2) | FOLD_HEADER
    } else if previous & FOLD_HEADER != 0 {
        (previous & FOLD_NUMBER_MASK) + 1
    } else {
        previous
    }
}

unsafe fn notex_diff_fold(styler: *mut c_void, start: isize, end: isize) {
    let mut line = unsafe { notex_diff_line(styler, start as usize) };
    let mut line_start = unsafe { notex_diff_line_start(styler, line) };
    let mut previous = if line > 0 {
        unsafe { notex_diff_level(styler, line - 1) }
    } else {
        FOLD_BASE
    };
    loop {
        let style = unsafe { notex_diff_style(styler, line_start) };
        let starts_with_minus = style == Style::Position as i32
            && unsafe { notex_diff_byte(styler, line_start) } == b'-';
        let level = fold_level(style, starts_with_minus, previous);
        if level == previous && level & FOLD_HEADER != 0 {
            // Adjacent equal headers leave the preceding one with no children.
            unsafe { notex_diff_set_level(styler, line - 1, previous & !FOLD_HEADER) };
        }
        unsafe { notex_diff_set_level(styler, line, level) };
        previous = level;
        line += 1;
        line_start = unsafe { notex_diff_line_start(styler, line) };
        if line_start >= end {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_diff_lines_across_mixed_endings_and_read_boundaries() {
        let lines: &[(&[u8], Style)] = &[
            (b"Only in folder\n", Style::Comment),
            (b"diff test\r\n", Style::Command),
            (b"Index: a\r", Style::Command),
            (b"--- /file\n", Style::Header),
            (b"+++ 5,8\n", Style::Position),
            (b"---\r\n", Style::Position),
            (b"---\n", Style::Deleted),
            (b"==== depot\n", Style::Header),
            (b"*** 1,2 ****\n", Style::Position),
            (b"*** 1/2 ****\n", Style::Header),
            (b"*** -000\n", Style::Header),
            (b"? inline\n", Style::Header),
            (b"@@ hunk\n", Style::Position),
            (b"24,28c32\n", Style::Position),
            (b"++ appended patch\n", Style::PatchAdd),
            (b"+- deleted patch\n", Style::PatchDelete),
            (b"-+ removed added patch\n", Style::RemovedPatchAdd),
            (b"---- removed deleted patch\n", Style::RemovedPatchDelete),
            (b"< deleted\n", Style::Deleted),
            (b"> added\n", Style::Added),
            (b"! changed\n", Style::Changed),
            (b"\n", Style::Comment),
            (b"--- 3\0/path\n", Style::Position),
            (b" unchanged", Style::Default),
        ];
        let mut input = Vec::new();
        let mut expected = Vec::new();
        for &(text, style) in lines {
            input.extend_from_slice(text);
            expected.push((input.len(), style));
        }
        let end = input.len();
        input.push(0);
        for chunk_size in [1, 5, CHUNK] {
            let mut actual = Vec::new();
            let mut line = Vec::new();
            let mut start = 0;
            while start < end {
                let next = (start + chunk_size).min(end);
                style_chunk(&mut line, start, &input[start..=next], |position, style| {
                    actual.push((position, style));
                });
                start = next;
            }
            actual.push((end, finish_line(&mut line)));
            assert_eq!(actual, expected, "chunk size {chunk_size}");
        }
    }

    #[test]
    fn styles_only_the_requested_partial_range() {
        let mut line = Vec::new();
        let input = b"--- old\r\n+++ new\0";
        // Lexing begins mid-line. The LF outside the requested range still
        // tells us that the final requested CR is part of a CRLF.
        style_chunk(&mut line, 4, &input[4..9], |_, _| panic!("unexpected EOL"));
        assert_eq!(line, b"old\r");
        assert_eq!(finish_line(&mut line), Style::Comment);
    }

    #[test]
    fn fold_levels_use_header_type_and_previous_level() {
        let command = FOLD_BASE | FOLD_HEADER;
        let header = (FOLD_BASE + 1) | FOLD_HEADER;
        let hunk = (FOLD_BASE + 2) | FOLD_HEADER;
        assert_eq!(fold_level(Style::Command as i32, false, hunk), command);
        assert_eq!(fold_level(Style::Header as i32, true, command), header);
        assert_eq!(fold_level(Style::Position as i32, false, header), hunk);
        assert_eq!(
            fold_level(Style::Position as i32, true, hunk),
            FOLD_BASE + 3,
        );
        assert_eq!(
            fold_level(Style::Added as i32, false, FOLD_BASE + 3),
            FOLD_BASE + 3
        );
    }
}
