//! EDIFACT styling based on the vendored Lexilla lexer by Iain Clarke,
//! IMCSoft and Inobiz AB. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor as Styler,
    document::{Document, IDocument, Position},
    lexer::Lexer,
    module::{Create, LexerModule, valid_range},
};
use std::ffi::{CString, c_char, c_void};

const DEFAULT: i32 = 0;
const SEGMENT_START: i32 = 1;
const SEGMENT_END: i32 = 2;
const ELEMENT: i32 = 3;
const COMPOSITE: i32 = 4;
const UNA: i32 = 6;
const UNH: i32 = 7;
const BAD_SEGMENT: i32 = 8;
const FOLD_BASE: i32 = 0x0400;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Separators {
    component: u8,
    element: u8,
    release: u8,
    segment: u8,
}

impl Default for Separators {
    fn default() -> Self {
        Self {
            component: b':',
            element: b'+',
            release: b'?',
            segment: b'\'',
        }
    }
}

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointer is a lexer runtime `Accessor` (Lexilla's `LexAccessor`).
unsafe fn styler<'a>(accessor: *mut c_void) -> &'a mut Styler {
    unsafe { &mut *accessor.cast::<Styler>() }
}

unsafe fn notex_edifact_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_edifact_start(accessor: *mut c_void, position: isize) {
    let accessor = unsafe { styler(accessor) };
    accessor.flush();
    accessor.start_at(position as usize);
    accessor.start_segment(position as usize);
}

unsafe fn notex_edifact_paint(accessor: *mut c_void, position: isize, style: i32) {
    unsafe { styler(accessor) }.colour_to(position as usize, style);
}

unsafe fn notex_edifact_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_edifact_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_edifact_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\r' | b'\n' | b' ')
}

struct Accessor {
    handle: *mut c_void,
    length: isize,
}

impl Accessor {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_edifact_byte(self.handle, position) }
    }

    fn line(&self, position: isize) -> isize {
        unsafe { notex_edifact_line(self.handle, position) }
    }

    fn paint(&self, position: isize, style: i32) {
        unsafe { notex_edifact_paint(self.handle, position, style) };
    }

    fn header(&self, position: isize) -> Option<[u8; 3]> {
        (self.length - position >= 3).then(|| {
            [
                self.byte(position),
                self.byte(position + 1),
                self.byte(position + 2),
            ]
        })
    }

    fn previous_end(&self, position: isize, segment: u8) -> isize {
        (1..=position.min(self.length - 1))
            .rev()
            .find(|&position| self.byte(position) == segment)
            .unwrap_or(0)
    }

    fn skip_space(&self, start: isize, end: isize) -> isize {
        (start..end)
            .find(|&position| !space(self.byte(position)))
            .unwrap_or(end)
    }

    fn separators(&self, finish: isize) -> Separators {
        let limit = if finish < 9 { self.length } else { finish - 9 };
        let start = self.skip_space(0, limit);
        if start < limit && self.length - start >= 9 && self.header(start) == Some(*b"UNA") {
            Separators {
                component: self.byte(start + 3),
                element: self.byte(start + 4),
                release: self.byte(start + 6),
                segment: self.byte(start + 8),
            }
        } else {
            Separators::default()
        }
    }
}

unsafe fn notex_edifact_lex(
    handle: *mut c_void,
    separators: &mut Separators,
    start: isize,
    finish: isize,
    length: isize,
    highlight_all_un: bool,
) {
    let accessor = Accessor { handle, length };
    *separators = accessor.separators(finish);
    let previous = accessor.previous_end(start, separators.segment);
    let mut position = if previous == 0 { 0 } else { previous + 1 };
    unsafe { notex_edifact_start(handle, position) };

    while position < finish {
        position = accessor.skip_space(position, finish);
        if position > 0 {
            accessor.paint(position - 1, DEFAULT);
        }
        if position >= finish {
            break;
        }
        let Some(header) = accessor.header(position) else {
            accessor.paint(finish - 1, BAD_SEGMENT);
            break;
        };
        if !header.iter().all(u8::is_ascii_uppercase) {
            break;
        }
        if &header == b"UNA" {
            if length - position < 9 {
                accessor.paint(finish - 1, BAD_SEGMENT);
                break;
            }
            position += 9;
            accessor.paint(position - 1, UNA);
            continue;
        }
        let segment_start = position;
        position += 3;
        let highlighted =
            matches!(&header, b"UNH" | b"UNG") || highlight_all_un && header.starts_with(b"UN");
        accessor.paint(position - 1, if highlighted { UNH } else { SEGMENT_START });

        let mut terminated = false;
        while position < finish {
            let byte = accessor.byte(position);
            if byte == separators.release {
                position = position.saturating_add(2);
                continue;
            }
            if byte == separators.segment {
                let style = if accessor.line(segment_start) == accessor.line(position) {
                    SEGMENT_END
                } else {
                    BAD_SEGMENT
                };
                accessor.paint(position, style);
                position += 1;
                terminated = true;
                break;
            }
            let style = if byte == separators.component {
                COMPOSITE
            } else if byte == separators.element {
                ELEMENT
            } else {
                DEFAULT
            };
            accessor.paint(position, style);
            position += 1;
        }
        if !terminated {
            unsafe { notex_edifact_start(handle, segment_start) };
            accessor.paint(finish - 1, BAD_SEGMENT);
            break;
        }
    }
}

unsafe fn notex_edifact_fold(
    handle: *mut c_void,
    separators: &Separators,
    start: isize,
    finish: isize,
    length: isize,
) {
    let accessor = Accessor { handle, length };
    let mut position = accessor.previous_end(start, separators.segment);
    let line = accessor.line(position);
    let mut level = if line > 0 {
        unsafe { notex_edifact_level(handle, line - 1) }
    } else {
        FOLD_BASE
    };
    let mut indent = level & FOLD_MASK;
    let mut next_indent = indent;
    let mut awaiting_segment = true;

    while position < finish {
        let byte = accessor.byte(position);
        match byte {
            b'\t' | b'\r' | b' ' => {}
            b'\n' => {
                unsafe { notex_edifact_set_level(handle, accessor.line(position), level | indent) };
                level = FOLD_BASE;
                indent = next_indent;
            }
            byte if byte == separators.release => {
                position = position.saturating_add(2);
                continue;
            }
            byte if byte == separators.segment => awaiting_segment = true,
            _ if awaiting_segment => {
                if let Some([b'U', b'N', kind]) = accessor.header(position) {
                    awaiting_segment = false;
                    match kind {
                        b'H' | b'G' => {
                            next_indent += 1;
                            level = FOLD_BASE | FOLD_HEADER;
                        }
                        b'T' | b'E' if next_indent > 0 => next_indent -= 1,
                        _ => {}
                    }
                    position += 3;
                    continue;
                }
            }
            _ => {}
        }
        position += 1;
    }
}

const HIGHLIGHT: &[u8] = b"lexer.edifact.highlight.un.all";

/// The adapter's `LexerEdifact` (a `DefaultLexer`).
#[derive(Default)]
struct LexerEdifact {
    separators: Separators,
    fold: bool,
    highlight_all_un: bool,
    property_value: CString,
}

impl Lexer for LexerEdifact {
    fn property_names(&mut self) -> *const c_char {
        c"fold\nlexer.edifact.highlight.un.all".as_ptr()
    }
    fn property_type(&mut self, _: &[u8]) -> i32 {
        crate::lexlib::option_set::SC_TYPE_BOOLEAN
    }
    fn describe_property(&mut self, name: &[u8]) -> *const c_char {
        if name == b"fold" {
            return c"Whether to apply folding to document or not".as_ptr();
        }
        if name == HIGHLIGHT {
            return c"Whether to apply UN* highlighting to all UN segments, or just to UNH".as_ptr();
        }
        std::ptr::null()
    }
    fn property_set(&mut self, key: &[u8], value: &[u8]) -> Position {
        let enabled = value != b"0";
        if key == b"fold" {
            self.fold = enabled;
        } else if key == HIGHLIGHT {
            self.highlight_all_un = enabled;
        } else {
            return -1;
        }
        0
    }
    fn property_get(&mut self, key: &[u8]) -> *const c_char {
        let value = if key == b"fold" {
            Some(self.fold)
        } else if key == HIGHLIGHT {
            Some(self.highlight_all_un)
        } else {
            None
        };
        self.property_value = match value {
            Some(true) => c"1".to_owned(),
            Some(false) => c"0".to_owned(),
            None => CString::default(),
        };
        self.property_value.as_ptr()
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        std::ptr::null()
    }
    fn lex(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        if !valid_range(start, length, Document(document).length()) {
            return;
        }
        let mut accessor = unsafe { Styler::new(document, std::ptr::null()) };
        let first = start as isize;
        let size = Document(document).length();
        let pointer: *mut Styler = &mut accessor;
        unsafe {
            notex_edifact_lex(pointer.cast(), &mut self.separators, first, first + length, size, self.highlight_all_un)
        };
        accessor.flush();
    }
    fn fold(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        if !self.fold || !valid_range(start, length, Document(document).length()) {
            return;
        }
        let mut accessor = unsafe { Styler::new(document, std::ptr::null()) };
        let first = start as isize;
        let size = Document(document).length();
        let pointer: *mut Styler = &mut accessor;
        unsafe { notex_edifact_fold(pointer.cast(), &self.separators, first, first + length, size) };
    }
    fn get_name(&mut self) -> *const c_char {
        c"edifact".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        121 // SCLEX_EDIFACT
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    crate::lexlib::lexer::into_raw(Box::new(LexerEdifact::default()))
}

pub static MODULE: LexerModule = LexerModule {
    language: 121, // SCLEX_EDIFACT
    name: c"edifact",
    create: Create::Factory(factory),
    word_list_descriptions: None,
};
