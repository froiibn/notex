//! Byte styling for Lexilla's Makefile lexer.
//! Ported from lexilla/lexers/LexMake.cxx, Copyright 1998-2001 by Neil Hodgson.
//! See lexilla/License.txt for license terms.

use std::ffi::{c_char, c_void};

const CHUNK: usize = 4096;

// The native style IDs are defined in SciLexer.h.
#[derive(Clone, Copy, PartialEq)]
#[repr(i32)]
enum Style {
    Default = 0,
    Comment = 1,
    Directive = 2,
    Identifier = 3,
    Operator = 4,
    Target = 5,
    UnclosedIdentifier = 9,
}

// The Accessor delegates to the caller's C++ IDocument implementation.
unsafe extern "C-unwind" {
    fn notex_make_read(styler: *mut c_void, start: usize, count: usize, text: *mut u8);
    fn notex_make_colour_to(styler: *mut c_void, end: usize, style: i32);
    fn notex_make_is_directive(
        directives: *const c_void,
        word: *const c_char,
        length: usize,
    ) -> bool;
}

struct Styler {
    accessor: *mut c_void,
    directives: *const c_void,
}

impl Styler {
    fn read(&mut self, start: usize, count: usize, buffer: &mut [u8; CHUNK + 1]) {
        // The live Accessor copies count bytes and one lookahead into the buffer.
        unsafe { notex_make_read(self.accessor, start, count, buffer.as_mut_ptr()) };
    }

    fn colour_to(&self, end: usize, style: Style) {
        unsafe { notex_make_colour_to(self.accessor, end, style as i32) };
    }

    fn is_directive(&self, word: &[u8]) -> bool {
        unsafe { notex_make_is_directive(self.directives, word.as_ptr().cast(), word.len()) }
    }

    fn colour_line(&self, line: &[u8], start: usize) {
        colour_line(
            line,
            |end, style| self.colour_to(start + end, style),
            |word| self.is_directive(word),
        );
    }
}

fn colour_line(
    line: &[u8],
    mut colour_to: impl FnMut(usize, Style),
    is_directive: impl Fn(&[u8]) -> bool,
) {
    let Some(mut index) = line.iter().position(|&byte| !whitespace(byte)) else {
        colour_to(line.len(), Style::Default);
        return;
    };

    match line[index] {
        b'#' => {
            colour_to(line.len(), Style::Comment);
            return;
        }
        b'!' => {
            colour_to(line.len(), Style::Directive);
            return;
        }
        byte if byte.is_ascii_alphabetic()
            && !line.iter().any(|byte| matches!(byte, b':' | b'=')) =>
        {
            let rest = &line[index..];
            let word_length = rest
                .iter()
                .take_while(|byte| byte.is_ascii_alphabetic())
                .count();
            if is_directive(&rest[..word_length]) {
                index += word_length;
                colour_to(index, Style::Directive);
            }
        }
        _ => {}
    }

    let command = line[0] == b'\t';
    let mut last_non_space = None;
    let mut previous = 0;
    let mut state = Style::Default;
    let mut assignment_or_target = false;
    let mut variables = 0;
    while let Some(&byte) = line.get(index) {
        if byte == b'#' && !command && variables == 0 && previous != b'\\' {
            colour_to(index, state);
            colour_to(line.len(), Style::Comment);
            return;
        }
        if byte == b'$' && line.get(index + 1) == Some(&b'(') {
            colour_to(index, state);
            state = Style::Identifier;
            variables += 1;
        } else if state == Style::Identifier && byte == b')' {
            variables -= 1;
            if variables == 0 {
                colour_to(index + 1, state);
                state = Style::Default;
            }
        }

        if !assignment_or_target && !command && matches!(byte, b':' | b'=') {
            let immediate = byte == b':' && line.get(index + 1) == Some(&b'=');
            if let Some(last) = last_non_space {
                let attribute = if byte == b':' && !immediate {
                    Style::Target
                } else {
                    Style::Identifier
                };
                colour_to(last + 1, attribute);
            }
            colour_to(index, Style::Default);
            colour_to(index + 1 + usize::from(immediate), Style::Operator);
            assignment_or_target = true;
            state = Style::Default;
        }
        if !whitespace(byte) {
            last_non_space = Some(index);
        }
        previous = byte;
        index += 1;
    }
    let final_style = if state == Style::Identifier {
        Style::UnclosedIdentifier
    } else {
        Style::Default
    };
    colour_to(line.len(), final_style);
}

const fn whitespace(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

const fn line_end(byte: u8, next: u8) -> bool {
    byte == b'\n' || (byte == b'\r' && next != b'\n')
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_make_lex(
    accessor: *mut c_void,
    directives: *const c_void,
    start: usize,
    end: usize,
) {
    let mut styler = Styler {
        accessor,
        directives,
    };
    let mut buffer = [0; CHUNK + 1];
    // Most lines can be styled directly from a chunk. Buffer only lines crossing
    // a chunk boundary, since the directive check needs the entire line.
    let mut buffered_line = Vec::new();
    let mut line_start = start;
    let mut position = start;
    while position < end {
        let count = (end - position).min(CHUNK);
        styler.read(position, count, &mut buffer);
        let mut chunk_line_start = 0;
        for (index, &byte) in buffer[..count].iter().enumerate() {
            if line_end(byte, buffer[index + 1]) {
                let chunk_end = index + 1;
                let line = &buffer[chunk_line_start..chunk_end];
                if buffered_line.is_empty() {
                    styler.colour_line(line, line_start);
                } else {
                    buffered_line.extend_from_slice(line);
                    styler.colour_line(&buffered_line, line_start);
                    buffered_line.clear();
                }
                line_start = position + chunk_end;
                chunk_line_start = chunk_end;
            }
        }
        buffered_line.extend_from_slice(&buffer[chunk_line_start..count]);
        position += count;
    }
    if !buffered_line.is_empty() {
        styler.colour_line(&buffered_line, line_start);
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::colour_line;

    #[test]
    fn matches_vendored_makefile_styles() {
        let fixtures: [(&str, &[u8], &[u8]); 3] = [
            (
                "x.mak",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/x.mak")),
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/x.mak.styled")),
            ),
            (
                "40Comment.mak",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/40Comment.mak")),
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/40Comment.mak.styled")),
            ),
            (
                "longline.mak",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/longline.mak")),
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/longline.mak.styled")),
            ),
        ];
        for (name, source, golden) in fixtures {
            let mut output = Vec::new();
            let mut previous = None;
            for line in source.split_inclusive(|&byte| byte == b'\n') {
                let mut start = 0;
                colour_line(
                    line,
                    |end, style| {
                        // Scintilla's ColourTo ignores empty or already styled ranges.
                        if end > start {
                            let style = style as u8;
                            if previous != Some(style) {
                                write!(output, "{{{style}}}").unwrap();
                                previous = Some(style);
                            }
                            output.extend_from_slice(&line[start..end]);
                            start = end;
                        }
                    },
                    // The vendored SciTE.properties sets this directive.
                    |word| word == b"ifdef",
                );
                assert_eq!(start, line.len());
            }
            assert_eq!(&output, golden, "style output for {name}");
        }
    }
}
