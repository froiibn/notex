//! Byte styling and folding for Lexilla's properties lexer.
//! Ported from lexilla/lexers/LexProps.cxx, Copyright 1998-2001 by Neil Hodgson.
//! See lexilla/License.txt for license terms.

use std::{ffi::c_void, ptr::null_mut};

const CHUNK: usize = 4096;

// Scintilla.h and SciLexer.h define the fold flags and byte styles in this ABI.
const FOLD_BASE: i32 = 0x400;
const FOLD_NUMBER_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[derive(Clone, Copy)]
#[repr(u8)]
enum Style {
    Default = 0,
    Comment = 1,
    Section = 2,
    Assignment = 3,
    DefaultValue = 4,
    Key = 5,
}

// An external ILexer caller can supply an IDocument whose C++ methods throw.
// Preserve Lexilla's exception behavior across the synchronous Rust callbacks.
unsafe extern "C-unwind" {
    fn notex_props_read(
        styler: *mut c_void,
        start: usize,
        count: usize,
        text: *mut u8,
        styles: *mut u8,
    );
    fn notex_props_colour_to(styler: *mut c_void, end: usize, style: i32);
    fn notex_props_line(styler: *mut c_void, position: usize) -> isize;
    fn notex_props_level(styler: *mut c_void, line: isize) -> i32;
    fn notex_props_set_level(styler: *mut c_void, line: isize, level: i32);
}

// The C++ callbacks keep this Accessor alive and validate the requested range.
struct Document(*mut c_void);

impl Document {
    fn read(
        &mut self,
        position: usize,
        count: usize,
        text: &mut [u8; CHUNK + 1],
        styles: Option<&mut [u8; CHUNK]>,
    ) {
        let styles = styles.map_or(null_mut(), |styles| styles.as_mut_ptr());
        // The adapter fills count text bytes, one lookahead and count optional styles.
        unsafe { notex_props_read(self.0, position, count, text.as_mut_ptr(), styles) };
    }

    fn colour_to(&mut self, end: usize, style: Style) {
        unsafe { notex_props_colour_to(self.0, end, style as i32) };
    }

    fn line_at(&self, position: usize) -> isize {
        unsafe { notex_props_line(self.0, position) }
    }

    fn level_at(&self, line: isize) -> i32 {
        unsafe { notex_props_level(self.0, line) }
    }

    fn set_level(&mut self, line: isize, level: i32) {
        unsafe { notex_props_set_level(self.0, line, level) };
    }
}

enum Line {
    Start,
    Key,
    Tail(Style),
}

impl Line {
    fn style(&self) -> Style {
        match self {
            Self::Tail(style) => *style,
            Self::Start | Self::Key => Style::Default,
        }
    }

    fn advance(&mut self, document: &mut Document, position: usize, byte: u8, allow_spaces: bool) {
        if let Self::Start = self {
            match byte {
                b'#' | b'!' | b';' => *self = Self::Tail(Style::Comment),
                b'[' => *self = Self::Tail(Style::Section),
                b'@' => {
                    document.colour_to(position + 1, Style::DefaultValue);
                    *self = Self::Tail(Style::Default);
                }
                byte if whitespace(byte) => {
                    if !allow_spaces {
                        *self = Self::Tail(Style::Default);
                    }
                }
                _ => *self = Self::Key,
            }
        }
        if matches!(self, Self::Key) && matches!(byte, b'=' | b':') {
            document.colour_to(position, Style::Key);
            document.colour_to(position + 1, Style::Assignment);
            *self = Self::Tail(Style::Default);
        }
    }
}

const fn whitespace(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

const fn line_end(byte: u8, next: u8) -> bool {
    byte == b'\n' || (byte == b'\r' && next != b'\n')
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_props_lex(
    styler: *mut c_void,
    start: usize,
    end: usize,
    allow_spaces: i32,
) {
    let mut document = Document(styler);
    let mut text = [0; CHUNK + 1];
    let mut line = Line::Start;
    let mut position = start;
    while position < end {
        let count = (end - position).min(CHUNK);
        document.read(position, count, &mut text, None);
        for (index, &byte) in text[..count].iter().enumerate() {
            let position = position + index;
            line.advance(&mut document, position, byte, allow_spaces != 0);
            if line_end(byte, text[index + 1]) {
                document.colour_to(position + 1, line.style());
                line = Line::Start;
            }
        }
        position += count;
    }
    document.colour_to(end, line.style());
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_props_fold(
    styler: *mut c_void,
    start: usize,
    end: usize,
    compact: i32,
) {
    let mut document = Document(styler);
    let mut text = [0; CHUNK + 1];
    let mut styles = [0; CHUNK];
    let mut line = document.line_at(start);
    let mut previous = if line > 0 {
        document.level_at(line - 1)
    } else {
        FOLD_BASE
    };
    let mut header = false;
    let mut visible = false;
    let mut position = start;
    while position < end {
        let count = (end - position).min(CHUNK);
        document.read(position, count, &mut text, Some(&mut styles));
        for (index, &byte) in text[..count].iter().enumerate() {
            header |= styles[index] == Style::Section as u8;
            if line_end(byte, text[index + 1]) {
                let mut level = following_level(previous);
                if header {
                    level = FOLD_BASE | FOLD_HEADER;
                    if previous & FOLD_HEADER != 0 {
                        // Consecutive section headers leave the earlier section empty.
                        document.set_level(line - 1, FOLD_BASE);
                    }
                }
                if !visible && compact != 0 {
                    level |= FOLD_WHITE;
                }
                if level != document.level_at(line) {
                    document.set_level(line, level);
                }
                previous = level;
                line += 1;
                header = false;
                visible = false;
            }
            visible |= !whitespace(byte);
        }
        position += count;
    }
    // Keep existing flags when the range ends before this line's EOL.
    let flags = document.level_at(line) & !FOLD_NUMBER_MASK;
    document.set_level(line, following_level(previous) | flags);
}

const fn following_level(previous: i32) -> i32 {
    (previous & FOLD_NUMBER_MASK) + (previous & FOLD_HEADER != 0) as i32
}
