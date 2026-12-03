//! Gettext PO styling and folding from the vendored Lexilla implementation.
//! Original lexer Copyright 2012 by Colomban Wendling. See lexilla/License.txt.

use std::ffi::{c_char, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const MSG_ID: i32 = 2;
const ID_TEXT: i32 = 3;
const MSG_STRING: i32 = 4;
const STRING_TEXT: i32 = 5;
const MSG_CONTEXT: i32 = 6;
const CONTEXT_TEXT: i32 = 7;
const FUZZY: i32 = 8;
const PROGRAMMER_COMMENT: i32 = 9;
const REFERENCE: i32 = 10;
const FLAGS: i32 = 11;
const ID_TEXT_EOL: i32 = 12;
const STRING_TEXT_EOL: i32 = 13;
const CONTEXT_TEXT_EOL: i32 = 14;
const ERROR: i32 = 15;

const FOLD_BASE: i32 = 0x400;
const FOLD_NUMBER_MASK: i32 = 0x0fff;
const FOLD_HEADER: i32 = 0x2000;
const FOLD_WHITE: i32 = 0x1000;

#[repr(C)]
struct Cursor {
    position: usize,
    state: i32,
    current: i32,
    next: i32,
    at_line_start: bool,
    at_line_end: bool,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_po_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_po_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_po_match(context: *mut c_void, text: *const c_char) -> bool;
    fn notex_po_char_at(styler: *mut c_void, position: usize) -> i32;
    fn notex_po_line_at(styler: *mut c_void, position: usize) -> isize;
    fn notex_po_line_state(styler: *mut c_void, line: isize) -> i32;
    fn notex_po_update_line_state(styler: *mut c_void, position: usize, state: i32);
    fn notex_po_level(styler: *mut c_void, line: isize) -> i32;
    fn notex_po_set_level(styler: *mut c_void, line: isize, level: i32);
}

fn space(character: i32) -> bool {
    matches!(character, 9..=13 | 32)
}

struct Styling<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    line_state: i32,
    escaped: bool,
}

impl Styling<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_po_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_po_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_po_advance(self.context, self.cursor, style) };
    }

    fn matches(&self, text: &std::ffi::CStr) -> bool {
        unsafe { notex_po_match(self.context, text.as_ptr()) }
    }

    fn finish_current(&mut self) {
        match self.cursor.state {
            COMMENT | PROGRAMMER_COMMENT | REFERENCE | FLAGS | FUZZY | ERROR
                if self.cursor.at_line_end =>
            {
                self.set(DEFAULT);
            }
            FLAGS if self.matches(c"fuzzy") => self.change(FUZZY),
            MSG_CONTEXT | MSG_ID | MSG_STRING if space(self.cursor.current) => self.set(DEFAULT),
            CONTEXT_TEXT | ID_TEXT | STRING_TEXT => {
                if self.cursor.at_line_end {
                    self.change(match self.cursor.state {
                        CONTEXT_TEXT => CONTEXT_TEXT_EOL,
                        ID_TEXT => ID_TEXT_EOL,
                        _ => STRING_TEXT_EOL,
                    });
                    self.set(DEFAULT);
                    self.escaped = false;
                } else if self.escaped {
                    self.escaped = false;
                } else {
                    match u8::try_from(self.cursor.current).ok() {
                        Some(b'\\') => self.escaped = true,
                        Some(b'"') => self.advance(DEFAULT),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn begin_new(&mut self) {
        let at_line_start = self.cursor.at_line_start;
        if at_line_start {
            if self.line_state == COMMENT {
                self.line_state = DEFAULT;
            }
            while self.cursor.more && !self.cursor.at_line_end && space(self.cursor.current) {
                self.advance(-1);
            }
        }
        let style = if at_line_start && self.cursor.current == i32::from(b'#') {
            match u8::try_from(self.cursor.next).ok() {
                Some(b'.') => PROGRAMMER_COMMENT,
                Some(b':') => REFERENCE,
                Some(b',') => FLAGS,
                _ => COMMENT,
            }
        } else if at_line_start && self.matches(c"msgid") {
            MSG_ID
        } else if at_line_start && self.matches(c"msgstr") {
            MSG_STRING
        } else if at_line_start && self.matches(c"msgctxt") {
            MSG_CONTEXT
        } else if self.cursor.current == i32::from(b'"') {
            match self.line_state {
                MSG_CONTEXT | CONTEXT_TEXT => CONTEXT_TEXT,
                MSG_ID | ID_TEXT => ID_TEXT,
                MSG_STRING | STRING_TEXT => STRING_TEXT,
                _ => ERROR,
            }
        } else if !space(self.cursor.current) {
            ERROR
        } else {
            return;
        };
        self.set(style);
        self.line_state = style;
    }
}

/// # Safety
/// The cursor and native objects remain live throughout the styling pass.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_po_lex(
    context: *mut c_void,
    styler: *mut c_void,
    cursor: *mut Cursor,
    initial_line_state: i32,
) {
    let mut styling = Styling {
        context,
        cursor: unsafe { &mut *cursor },
        line_state: initial_line_state,
        escaped: false,
    };
    while styling.cursor.more {
        styling.finish_current();
        if styling.cursor.state == DEFAULT {
            styling.begin_new();
        }
        if styling.cursor.at_line_end {
            unsafe {
                notex_po_update_line_state(styler, styling.cursor.position, styling.line_state);
            }
        }
        styling.advance(-1);
    }
}

/// # Safety
/// The accessor is live, and the requested range is within its document.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_po_fold(
    styler: *mut c_void,
    start: usize,
    length: usize,
    document_length: usize,
    fold_compact: bool,
    fold_comments: bool,
) {
    let byte_at = |position| unsafe { notex_po_char_at(styler, position) };
    let line_at = |position| unsafe { notex_po_line_at(styler, position) };
    let state_at = |line| unsafe { notex_po_line_state(styler, line) };
    let end = start + length;
    let mut line = line_at(start);
    let mut state = state_at(line);
    let mut level = unsafe { notex_po_level(styler, line) } & FOLD_NUMBER_MASK;
    let mut visible = false;
    let mut next = byte_at(start);
    for position in start..end {
        let current = next;
        next = byte_at(position + 1);
        if !space(current) {
            visible = true;
        } else if (current == i32::from(b'\r') && next != i32::from(b'\n'))
            || current == i32::from(b'\n')
            || position + 1 == end
        {
            let next_state = state_at(line + 1);
            let nested = (state != COMMENT || fold_comments)
                && next_state == state
                && (position..document_length)
                    .find(|&candidate| !space(byte_at(candidate)))
                    .map_or(DEFAULT, |candidate| state_at(line_at(candidate)))
                    == state;
            let next_level = FOLD_BASE + i32::from(nested);
            let mut flags = 0;
            if next_level > level {
                flags |= FOLD_HEADER;
            }
            if !visible && fold_compact {
                flags |= FOLD_WHITE;
            }
            unsafe { notex_po_set_level(styler, line, level | flags) };
            line += 1;
            state = next_state;
            level = next_level;
            visible = false;
        }
    }
}
