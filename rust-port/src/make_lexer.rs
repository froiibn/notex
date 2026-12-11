//! Byte styling for Lexilla's Makefile lexer.
//! Ported from lexilla/lexers/LexMake.cxx, Copyright 1998-2001 by Neil Hodgson.
//! See lexilla/License.txt for license terms.

use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass},
    module::{Create, LexerModule},
    word_list::WordList,
};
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

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are an `Accessor` and a `WordList`.
unsafe fn notex_make_read(styler: *mut c_void, start: usize, count: usize, text: *mut u8) {
    let styler = unsafe { &*styler.cast::<Accessor>() };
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

unsafe fn notex_make_colour_to(styler: *mut c_void, end: usize, style: i32) {
    let styler = unsafe { &mut *styler.cast::<Accessor>() };
    if end > styler.get_start_segment() {
        styler.colour_to(end - 1, style);
    }
}

unsafe fn notex_make_is_directive(directives: *const c_void, word: *const c_char, length: usize) -> bool {
    let word = unsafe { std::slice::from_raw_parts(word.cast::<u8>(), length) };
    unsafe { &*directives.cast::<WordList>() }.in_list(word)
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

unsafe fn notex_make_lex(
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

const fn class(value: i32, name: &'static std::ffi::CStr, tags: &'static std::ffi::CStr, description: &'static std::ffi::CStr) -> LexicalClass {
    LexicalClass { value, name, tags, description }
}

static LEXICAL_CLASSES: [LexicalClass; 10] = [
    class(0, c"SCE_MAKE_DEFAULT", c"default", c"White space"),
    class(1, c"SCE_MAKE_COMMENT", c"comment", c"Comment"),
    class(2, c"SCE_MAKE_PREPROCESSOR", c"preprocessor", c"Preprocessor"),
    class(3, c"SCE_MAKE_IDENTIFIER", c"identifier", c"Identifiers"),
    class(4, c"SCE_MAKE_OPERATOR", c"operator", c"Operator"),
    class(5, c"SCE_MAKE_TARGET", c"identifier", c"Identifiers"),
    class(6, c"", c"unused", c""),
    class(7, c"", c"unused", c""),
    class(8, c"", c"unused", c""),
    class(9, c"SCE_MAKE_IDEOL", c"error identifier", c"Incomplete identifier reference"),
];

/// The adapter's `MakeLexer` (a `DefaultLexer`).
#[derive(Default)]
struct MakeLexer {
    directives: WordList,
}

impl Lexer for MakeLexer {
    fn describe_word_list_sets(&mut self) -> *const c_char {
        c"Directives".as_ptr()
    }
    fn word_list_set(&mut self, n: i32, list: &[u8]) -> Position {
        if n == 0 && self.directives.set(list, false) { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let size = styler.length() as usize;
        if start <= size && length >= 0 && length as usize <= size - start {
            styler.start_at(start);
            styler.start_segment(start);
            let directives: *const WordList = &self.directives;
            let accessor: *mut Accessor = &mut styler;
            unsafe { notex_make_lex(accessor.cast(), directives.cast(), start, start + length as usize) };
            styler.flush();
        }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"makefile".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        11 // SCLEX_MAKEFILE
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    crate::lexlib::lexer::into_raw(Box::new(MakeLexer::default()))
}

pub static MODULE: LexerModule = LexerModule {
    language: 11, // SCLEX_MAKEFILE
    name: c"makefile",
    create: Create::Factory(factory),
    word_list_descriptions: Some(&[c"Directives"]),
};
