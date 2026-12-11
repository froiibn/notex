//! X12 styling based on Iain Clarke's vendored Lexilla lexer.
//! See lexilla/License.txt.

use crate::lexlib::{
    document::{Document as NativeDocument, IDocument, Position},
    lexer::Lexer,
    module::{Create, LexerModule, valid_range},
};
use std::ffi::{c_char, c_void};

const DEFAULT: i32 = 0;
const BAD: i32 = 1;
const ENVELOPE: i32 = 2;
const GROUP: i32 = 3;
const TRANSACTION: i32 = 4;
const HEADER: i32 = 5;
const SEGMENT_END: i32 = 6;
const ELEMENT: i32 = 7;
const SUBELEMENT: i32 = 8;
const FOLD_BASE: i32 = 0x0400;
const FOLD_HEADER: i32 = 0x2000;
const ELEMENT_MARKERS: [isize; 16] = [
    3, 6, 17, 20, 31, 34, 50, 53, 69, 76, 81, 83, 89, 99, 101, 103,
];

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointer is the editor's `IDocument`.
fn document(document: *mut c_void) -> NativeDocument {
    NativeDocument(document.cast())
}

unsafe fn notex_x12_byte(document: *mut c_void, position: isize) -> u8 {
    let mut byte = 0u8;
    unsafe { self::document(document).get_char_range(&mut byte, position, 1) };
    byte
}

unsafe fn notex_x12_start(document: *mut c_void, position: isize) {
    self::document(document).start_styling(position);
}

unsafe fn notex_x12_style(document: *mut c_void, length: isize, style: i32) {
    self::document(document).set_style_for(length, style as u8);
}

unsafe fn notex_x12_line(document: *mut c_void, position: isize) -> isize {
    self::document(document).line_from_position(position)
}

unsafe fn notex_x12_line_start(document: *mut c_void, line: isize) -> isize {
    self::document(document).line_start(line)
}

unsafe fn notex_x12_level(document: *mut c_void, line: isize) -> i32 {
    self::document(document).get_level(line)
}

unsafe fn notex_x12_set_level(document: *mut c_void, line: isize, level: i32) {
    self::document(document).set_level(line, level);
}

#[derive(Default)]
struct State {
    separators: Option<Separators>,
}

struct Separators {
    element: u8,
    subelement: u8,
    terminator: Vec<u8>,
    line_end: Vec<u8>,
}

struct SegmentHeader {
    separator: isize,
    style: i32,
    fold_change: i32,
}

struct Delimiter {
    start: isize,
    length: isize,
    style: i32,
}

struct Document {
    handle: *mut c_void,
    length: isize,
}

impl Document {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_x12_byte(self.handle, position) }
    }

    fn matches(&self, position: isize, expected: &[u8]) -> bool {
        position <= self.length
            && expected.len() <= (self.length - position) as usize
            && expected
                .iter()
                .enumerate()
                .all(|(offset, &byte)| self.byte(position + offset as isize) == byte)
    }

    fn style(&self, length: isize, style: i32) {
        if length > 0 {
            unsafe { notex_x12_style(self.handle, length, style) };
        }
    }

    fn line(&self, position: isize) -> isize {
        unsafe { notex_x12_line(self.handle, position) }
    }

    fn separators(&self) -> Result<Separators, isize> {
        if self.length <= 108 {
            return Err(0);
        }
        let element = self.byte(3);
        let subelement = self.byte(104);
        let next = (105..self.length - 3)
            .find(|&position| self.matches(position, b"GS") || self.matches(position, b"IEA"))
            .ok_or(105isize)?;
        if next == 105 {
            return Err(105);
        }
        let mut terminator: Vec<_> = (105..next).map(|position| self.byte(position)).collect();
        let line_end_start = terminator
            .iter()
            .rposition(|&byte| !matches!(byte, b'\r' | b'\n'))
            .map_or(0, |position| position + 1);
        let line_end = terminator.split_off(line_end_start);
        if matches!(element, 0 | b'\n' | b'\r') {
            return Err(3);
        }
        if matches!(subelement, 0 | b'\n' | b'\r') {
            return Err(103);
        }
        if element == subelement {
            return Err(104);
        }
        if terminator.contains(&element) || terminator.contains(&subelement) {
            return Err(105);
        }
        for marker in ELEMENT_MARKERS {
            if self.byte(marker) != element {
                return Err(marker);
            }
        }
        for position in 0..105 {
            if !ELEMENT_MARKERS.contains(&position) && self.byte(position) == element {
                return Err(position);
            }
        }
        Ok(Separators {
            element,
            subelement,
            terminator,
            line_end,
        })
    }
}

impl Separators {
    fn segment_start(&self, doc: &Document, position: isize) -> isize {
        let segment = self.terminator.len() as isize;
        let length = segment + self.line_end.len() as isize;
        (1..=position)
            .rev()
            .find(|&position| {
                length <= doc.length - position
                    && doc.matches(position, &self.terminator)
                    && doc.matches(position + segment, &self.line_end)
            })
            .map_or(0, |position| position + length)
    }

    fn header(&self, doc: &Document, position: isize) -> Option<SegmentHeader> {
        let mut header = [0; 4];
        for (offset, byte) in header.iter_mut().enumerate() {
            let current = position + offset as isize;
            if current >= doc.length {
                break;
            }
            *byte = doc.byte(current);
            if *byte == self.element {
                *byte = 0;
                let (style, fold_change) = match &header {
                    [b'I', b'S', b'A', _] => (ENVELOPE, 1),
                    [b'I', b'E', b'A', _] => (ENVELOPE, -1),
                    [b'G', b'S', ..] => (GROUP, 1),
                    [b'G', b'E', ..] => (GROUP, -1),
                    [b'S', b'T', ..] => (TRANSACTION, 1),
                    [b'S', b'E', ..] => (TRANSACTION, -1),
                    _ => (HEADER, 0),
                };
                return Some(SegmentHeader {
                    separator: current,
                    style,
                    fold_change,
                });
            }
        }
        None
    }

    fn delimiter(&self, doc: &Document, start: isize, segment_only: bool) -> Option<Delimiter> {
        for position in start..doc.length {
            let byte = doc.byte(position);
            if !segment_only && (byte == self.element || byte == self.subelement) {
                let style = if byte == self.element {
                    ELEMENT
                } else {
                    SUBELEMENT
                };
                return Some(Delimiter {
                    start: position,
                    length: 1,
                    style,
                });
            }
            if self.terminator.is_empty() {
                if doc.matches(position, &self.line_end) {
                    return Some(Delimiter {
                        start: position,
                        length: self.line_end.len() as isize,
                        style: SEGMENT_END,
                    });
                }
            } else if doc.matches(position, &self.terminator) {
                let after = position + self.terminator.len() as isize;
                let length = if after == doc.length {
                    self.terminator.len()
                } else if doc.matches(after, &self.line_end) {
                    self.terminator.len() + self.line_end.len()
                } else {
                    return None;
                };
                return Some(Delimiter {
                    start: position,
                    length: length as isize,
                    style: SEGMENT_END,
                });
            }
        }
        None
    }
}

unsafe fn notex_x12_lex(
    state: &mut State,
    handle: *mut c_void,
    start: isize,
    end: isize,
    length: isize,
) {
    let doc = Document { handle, length };
    let separators = match doc.separators() {
        Ok(separators) => state.separators.insert(separators),
        Err(position) => {
            state.separators = None;
            let position = position.clamp(start, end);
            unsafe { notex_x12_start(handle, start) };
            doc.style(position - start, ENVELOPE);
            doc.style(end - position, BAD);
            return;
        }
    };
    let mut position = separators.segment_start(&doc, start);
    if position >= end {
        return;
    }
    unsafe { notex_x12_start(handle, position) };
    'segments: while position < end {
        let Some(header) = separators.header(&doc, position) else {
            break;
        };
        doc.style(header.separator - position, header.style);
        doc.style(1, ELEMENT);
        position = header.separator + 1;
        loop {
            let Some(delimiter) = separators.delimiter(&doc, position, false) else {
                break 'segments;
            };
            doc.style(delimiter.start - position, DEFAULT);
            doc.style(delimiter.length, delimiter.style);
            position = delimiter.start + delimiter.length;
            if delimiter.style == SEGMENT_END {
                break;
            }
        }
    }
    doc.style(end - position, BAD);
}

unsafe fn notex_x12_fold(
    state: &State,
    handle: *mut c_void,
    start: isize,
    end: isize,
    length: isize,
) {
    let Some(separators) = state
        .separators
        .as_ref()
        .filter(|state| !state.line_end.is_empty())
    else {
        return;
    };
    let doc = Document { handle, length };
    let mut position = separators.segment_start(&doc, start);
    let line = doc.line(position);
    let mut indent = if line > 0 {
        let previous = unsafe { notex_x12_level(handle, line - 1) } & (FOLD_BASE - 1);
        let previous_start = unsafe { notex_x12_line_start(handle, line - 1) };
        previous
            + separators
                .header(&doc, previous_start)
                .map_or(0, |header| header.fold_change)
    } else {
        0
    };
    while position < end {
        let change = separators
            .header(&doc, position)
            .map_or(0, |header| header.fold_change);
        let style = FOLD_BASE | if change > 0 { FOLD_HEADER } else { 0 };
        unsafe { notex_x12_set_level(handle, doc.line(position), style | indent) };
        let Some(delimiter) = separators.delimiter(&doc, position, true) else {
            break;
        };
        position = delimiter.start + delimiter.length;
        indent = (indent + change).max(0);
    }
}

/// The adapter's `LexerX12` (a `DefaultLexer`).
#[derive(Default)]
struct LexerX12 {
    state: State,
    fold: bool,
}

impl Lexer for LexerX12 {
    fn property_names(&mut self) -> *const c_char {
        c"fold".as_ptr()
    }
    fn property_type(&mut self, _: &[u8]) -> i32 {
        crate::lexlib::option_set::SC_TYPE_BOOLEAN
    }
    fn describe_property(&mut self, name: &[u8]) -> *const c_char {
        if name == b"fold" { c"Whether to apply folding to document or not".as_ptr() } else { c"".as_ptr() }
    }
    fn property_set(&mut self, key: &[u8], value: &[u8]) -> Position {
        if key != b"fold" {
            return -1;
        }
        self.fold = value != b"0";
        0
    }
    fn property_get(&mut self, _: &[u8]) -> *const c_char {
        c"".as_ptr()
    }
    fn lex(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        let size = NativeDocument(document).length();
        if !valid_range(start, length, size) {
            return;
        }
        let first = start as isize;
        let size = NativeDocument(document).length();
        unsafe { notex_x12_lex(&mut self.state, document.cast(), first, first + length, size) };
    }
    fn fold(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        if !self.fold || !valid_range(start, length, NativeDocument(document).length()) {
            return;
        }
        let first = start as isize;
        let size = NativeDocument(document).length();
        unsafe { notex_x12_fold(&self.state, document.cast(), first, first + length, size) };
    }
    fn get_name(&mut self) -> *const c_char {
        c"x12".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        128 // SCLEX_X12
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    crate::lexlib::lexer::into_raw(Box::new(LexerX12::default()))
}

pub static MODULE: LexerModule = LexerModule {
    language: 128, // SCLEX_X12
    name: c"x12",
    create: Create::Factory(factory),
    word_list_descriptions: None,
};
