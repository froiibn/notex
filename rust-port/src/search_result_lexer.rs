//! Finder result lexer based on the vendored Lexilla adaptation.
//! Copyright 1998–2001 Neil Hodgson and 2003 Don HO.
//! See the repository GPL license and lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor as Styler,
    module::{Create, Keywords, LexerModule, valid_range},
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const SEARCH_HEADER: i32 = 1;
const FILE_HEADER: i32 = 2;
const LINE_NUMBER: i32 = 3;
const MATCH: i32 = 4;
const FOLD_BASE: i32 = 0x0400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

/// `SC_SEARCHRESULT_LINEBUFFERMAXLENGTH` in Scintilla.h.
const LINE_BUFFER_MAX_LENGTH: isize = 2048;

/// `SearchResultMarkings` in Scintilla.h, which the host passes by address in
/// the `@MarkingsStruct` property.
#[repr(C)]
struct Markings {
    length: isize,
    markings: *const MarkingLine,
}

/// `SearchResultMarkingLine`: one `std::vector<std::pair<intptr_t, intptr_t>>`.
/// The release layouts of the MSVC and GNU standard libraries both start
/// with the pointers to the first and past the last element.
#[repr(C)]
struct MarkingLine {
    first: *const (isize, isize),
    last: *const (isize, isize),
    capacity: *const (isize, isize),
}

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a lexer runtime `Accessor` and the host's `SearchResultMarkings`.
unsafe fn styler<'a>(accessor: *mut c_void) -> &'a mut Styler {
    unsafe { &mut *accessor.cast::<Styler>() }
}

unsafe fn notex_search_result_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_search_result_paint(accessor: *mut c_void, position: isize, style: i32) {
    unsafe { styler(accessor) }.colour_to(position as usize, style);
}

unsafe fn notex_search_result_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_search_result_style(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { styler(accessor) }.style_at(position) as i8)
}

unsafe fn notex_search_result_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_search_result_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

unsafe fn notex_search_result_mark_count(markings: *const c_void, line: isize) -> isize {
    let markings = unsafe { &*markings.cast::<Markings>() };
    if line < 0 || line >= markings.length {
        return -1;
    }
    let line = unsafe { &*markings.markings.offset(line) };
    let count = (line.last as usize).wrapping_sub(line.first as usize) / size_of::<(isize, isize)>();
    count.min((LINE_BUFFER_MAX_LENGTH - 1) as usize) as isize
}

unsafe fn notex_search_result_mark(
    markings: *const c_void,
    line: isize,
    index: isize,
    first: *mut isize,
    last: *mut isize,
) {
    let markings = unsafe { &*markings.cast::<Markings>() };
    let mark = unsafe { *(*markings.markings.offset(line)).first.offset(index) };
    unsafe {
        *first = mark.0;
        *last = mark.1;
    }
}

/// `std::sscanf(text, "%p", &address) == 1`: optional white space and sign, an
/// optional `0x` prefix and hexadecimal digits.
fn scan_pointer(text: &[u8]) -> Option<usize> {
    let blank = text.iter().take_while(|byte| matches!(byte, b' ' | 9..=13)).count();
    let mut rest = &text[blank..];
    let negative = rest.first() == Some(&b'-');
    if matches!(rest.first(), Some(b'+' | b'-')) {
        rest = &rest[1..];
    }
    if rest.len() > 2 && rest[0] == b'0' && matches!(rest[1], b'x' | b'X') && rest[2].is_ascii_hexdigit() {
        rest = &rest[2..];
    }
    let digits = rest.iter().take_while(|byte| byte.is_ascii_hexdigit()).count();
    if digits == 0 {
        return None;
    }
    let value = rest[..digits].iter().fold(0usize, |value, &byte| {
        value.wrapping_mul(16).wrapping_add((byte as char).to_digit(16).unwrap() as usize)
    });
    Some(if negative { value.wrapping_neg() } else { value })
}

struct Accessor(*mut c_void);

impl Accessor {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_search_result_byte(self.0, position) }
    }

    fn line_end(&self, position: isize) -> bool {
        let byte = self.byte(position);
        byte == b'\n' || byte == b'\r' && self.byte(position + 1) != b'\n'
    }

    fn paint(&self, position: isize, style: i32) {
        unsafe { notex_search_result_paint(self.0, position, style) };
    }

    fn result_line(&self, markings: *const c_void, start: isize, end: isize, limit: isize) {
        match self.byte(start) {
            b' ' => self.paint(end, FILE_HEADER),
            b'\t' => {
                let number =
                    (start + 1..=end).find(|&position| self.byte(position).is_ascii_digit());
                let colon = number.and_then(|number| {
                    (number + 1..=end).find(|&position| self.byte(position) == b':')
                });
                let (Some(number), Some(colon)) = (number, colon) else {
                    self.paint(end, DEFAULT);
                    return;
                };
                self.paint(number - 1, DEFAULT);
                self.paint(colon - 1, LINE_NUMBER);

                let line = unsafe { notex_search_result_line(self.0, start) };
                let count = unsafe { notex_search_result_mark_count(markings, line) };
                if count < 0 {
                    return;
                }
                let mut painted = colon - 1;
                let mut final_style = DEFAULT;
                for index in 0..count.min(limit) {
                    let mut first = 0;
                    let mut last = 0;
                    unsafe {
                        notex_search_result_mark(
                            markings,
                            line,
                            index,
                            &raw mut first,
                            &raw mut last,
                        )
                    };
                    if first < 1 || last < first {
                        continue;
                    }
                    let (Some(first), Some(last)) =
                        (start.checked_add(first - 1), start.checked_add(last - 1))
                    else {
                        continue;
                    };
                    if first < painted || first > end {
                        continue;
                    }
                    self.paint(first, DEFAULT);
                    if last > end {
                        final_style = MATCH;
                        break;
                    }
                    self.paint(last, MATCH);
                    painted = last;
                }
                self.paint(end, final_style);
            }
            _ => self.paint(end, SEARCH_HEADER),
        }
    }
}

unsafe fn notex_search_result_lex(
    accessor: *mut c_void,
    markings: *const c_void,
    start: isize,
    end: isize,
    limit: isize,
) {
    let accessor = Accessor(accessor);
    let mut line_start = start;
    let mut position = start;
    while position < end {
        let line_end = accessor.line_end(position);
        let limit_reached = position - line_start + 1 >= limit;
        if line_end || limit_reached {
            accessor.result_line(markings, line_start, position, limit);
            if limit_reached && !line_end {
                let styled_end = position;
                while position + 1 < end && !accessor.line_end(position) {
                    position += 1;
                }
                if position > styled_end {
                    accessor.paint(position, DEFAULT);
                }
            }
            line_start = position + 1;
        }
        position += 1;
    }
    if line_start < end {
        accessor.result_line(markings, line_start, end - 1, limit);
    }
}

unsafe fn notex_search_result_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    compact: bool,
) {
    let accessor = Accessor(accessor);
    let mut line = unsafe { notex_search_result_line(accessor.0, start) };
    let mut header = None;
    let mut visible = false;
    for position in start..end {
        match unsafe { notex_search_result_style(accessor.0, position) } {
            SEARCH_HEADER => header = Some(FOLD_BASE),
            FILE_HEADER => header = Some(FOLD_BASE + 1),
            _ => {}
        }
        if accessor.line_end(position) {
            let mut level = header.map_or(FOLD_BASE + 2, |header| FOLD_HEADER | header);
            if compact && !visible {
                level |= FOLD_WHITE;
            }
            if level != unsafe { notex_search_result_level(accessor.0, line) } {
                unsafe { notex_search_result_set_level(accessor.0, line, level) };
            }
            line += 1;
            visible = false;
            header = None;
        }
        visible |= !matches!(accessor.byte(position), b'\t'..=b'\r' | b' ');
    }
    unsafe { notex_search_result_set_level(accessor.0, line, FOLD_BASE) };
}

fn lex_search_result(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    accessor.start_at(start);
    accessor.start_segment(start);
    let property = accessor.props().map_or(&[][..], |props| props.get(b"@MarkingsStruct"));
    if property.is_empty() {
        return;
    }
    let Some(address) = scan_pointer(property) else {
        return;
    };
    let markings = address as *const Markings;
    if markings.is_null() || unsafe { (*markings).markings }.is_null() {
        return;
    }
    let first = start as isize;
    let accessor: *mut Styler = accessor;
    unsafe {
        notex_search_result_lex(
            accessor.cast(),
            markings.cast(),
            first,
            first + length,
            LINE_BUFFER_MAX_LENGTH - 1,
        )
    };
}

fn fold_search_result(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Styler = accessor;
    unsafe { notex_search_result_fold(accessor.cast(), first, first + length, compact) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 150, // SCLEX_SEARCHRESULT
    name: c"searchResult",
    create: Create::Functions {
        lexer: lex_search_result,
        folder: Some(fold_search_result),
        classes: &[],
    },
    word_list_descriptions: Some(&[]),
};
