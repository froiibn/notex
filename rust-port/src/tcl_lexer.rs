//! Tcl/Tk styling based on the vendored Lexilla lexer.
//! Copyright 1998–2001 Andre Arpin. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const NUMBER: i32 = 3;
const QUOTE: i32 = 5;
const OPERATOR: i32 = 6;
const IDENTIFIER: i32 = 7;
const SUBSTITUTION: i32 = 8;
const SUB_BRACE: i32 = 9;
const MODIFIER: i32 = 10;
const EXPAND: i32 = 11;
const WORD: i32 = 12;
const WORD5: i32 = 16;
const COMMENT_BOX: i32 = 20;
const BLOCK_COMMENT: i32 = 21;
const LS_COMMENT: i32 = 1;
const LS_QUOTE: i32 = 2;
const LS_BOX: i32 = 3;
const LS_EXPECTED: i32 = 16;
const LS_BRACE: i32 = 32;
const FOLD_BASE: i32 = 0x0400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    position: isize,
    current: i32,
    previous: i32,
    next: i32,
    state: i32,
    line_start: bool,
    line_end: bool,
    more: bool,
}

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext`, `accessor` an `Accessor` and `words` the keyword list array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        position: context.current_pos as isize,
        current: context.ch,
        previous: context.ch_prev,
        next: context.ch_next,
        state: context.state,
        line_start: context.at_line_start,
        line_end: context.at_line_end,
        more: context.more(),
    }
}

#[inline]
unsafe fn styler<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_tcl_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_tcl_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_tcl_token(context: *mut c_void, buffer: *mut u8, length: usize) {
    unsafe { (*context.cast::<StyleContext>()).get_current_into(buffer, length) };
}

unsafe fn notex_tcl_word(words: *const c_void, index: i32, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &**words.cast::<*const WordList>().offset(index as isize) }.in_list_cstr(token)
}

unsafe fn notex_tcl_relative(context: *mut c_void, offset: isize) -> u8 {
    unsafe { &mut *context.cast::<StyleContext>() }.get_relative(offset) as u8
}

unsafe fn notex_tcl_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_tcl_line_state(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.get_line_state(line)
}

unsafe fn notex_tcl_set_line_state(accessor: *mut c_void, line: isize, state: i32) {
    unsafe { styler(accessor) }.set_line_state(line, state);
}

unsafe fn notex_tcl_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_tcl_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

fn lex_tcl(start: usize, length: isize, _: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let mut line = accessor.get_line(start as isize);
    if line > 0 {
        line -= 1;
    }
    let position = accessor.line_start(line);
    let end = start as isize + length;
    if position < 0 || position > end {
        return;
    }
    let styler: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(position as usize, (end - position) as usize, 0, styler) }; // SCE_TCL_DEFAULT
    let mut cursor = snapshot(&context);
    let accessor = unsafe { &*styler };
    let fold_comment = accessor.get_property_int(b"fold.comment", 0) != 0;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    unsafe {
        notex_tcl_lex(
            (&raw mut context).cast(),
            styler.cast(),
            &mut cursor,
            words_pointer(words),
            line,
            fold_comment,
            compact,
        )
    };
    context.complete();
}

pub static MODULE: LexerModule = LexerModule {
    language: 25, // SCLEX_TCL
    name: c"tcl",
    create: Create::Functions { lexer: lex_tcl, folder: None, classes: &[] },
    word_list_descriptions: Some(&[
        c"TCL Keywords",
        c"TK Keywords",
        c"iTCL Keywords",
        c"tkCommands",
        c"expand",
        c"user1",
        c"user2",
        c"user3",
        c"user4",
    ]),
};

fn ascii(value: i32) -> u8 {
    u8::try_from(value).unwrap_or_default()
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

fn operator(byte: u8) -> bool {
    b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&byte)
}

fn word_start(value: i32) -> bool {
    value >= 0x80 || ascii(value).is_ascii_alphabetic() || matches!(ascii(value), b':' | b'_')
}

fn word(value: i32) -> bool {
    word_start(value) || ascii(value).is_ascii_digit() || value == i32::from(b'.')
}

fn number(value: i32) -> bool {
    let byte = ascii(value);
    byte.is_ascii_hexdigit() || matches!(byte, b'.' | b'-' | b'+')
}

fn comment(style: i32) -> bool {
    matches!(style, COMMENT | COMMENT_LINE | COMMENT_BOX | BLOCK_COMMENT)
}

enum Flow {
    Advance,
    Repeat,
    Finish,
}

struct Lexer {
    context: *mut c_void,
    accessor: *mut c_void,
    words: *const c_void,
    fold_comment: bool,
    compact: bool,
    line_state: i32,
    level: i32,
    previous_level: i32,
    comment_level: bool,
    expected: bool,
    sub_brace: bool,
    sub_paren: bool,
    previous_slash: bool,
    visible: bool,
}

impl Lexer {
    fn paint(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_tcl_state(self.context, cursor, style, true) };
    }

    fn change(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_tcl_state(self.context, cursor, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_tcl_advance(self.context, cursor, style) };
    }

    fn restore_line(&mut self, cursor: &mut Cursor, current: u8, next: u8) {
        if self.line_state == 0 {
            return;
        }
        self.paint(cursor, DEFAULT);
        match self.line_state {
            LS_COMMENT => self.paint(cursor, COMMENT_LINE),
            LS_QUOTE => self.paint(cursor, QUOTE),
            LS_BOX if current == b'#' || (current, next) == (b' ', b'#') => {
                self.paint(cursor, COMMENT_BOX);
            }
            _ => {}
        }
        self.line_state = 0;
    }

    fn classify(&mut self, cursor: &mut Cursor) {
        let mut token = [0; 100];
        unsafe { notex_tcl_token(self.context, token.as_mut_ptr(), token.len()) };
        let mut end = token
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(token.len());
        if end > 0 && token[end - 1] == b'\r' {
            end -= 1;
            token[end] = 0;
        }
        let first = token[..end]
            .iter()
            .position(|&byte| byte != b':')
            .unwrap_or(end);
        let keyword = |index| unsafe { notex_tcl_word(self.words, index, token[first..].as_ptr()) };
        if self.comment_level || self.expected {
            if let Some(index) = (0..4).find(|&index| keyword(index)) {
                self.change(cursor, WORD + index);
            } else if ascii(cursor.current) == b'}'
                && unsafe { notex_tcl_relative(self.context, -((end - first) as isize) - 1) }
                    == b'{'
                && keyword(4)
            {
                self.change(cursor, EXPAND);
            }
            if let Some(index) = (5..9).find(|&index| keyword(index)) {
                self.change(cursor, WORD5 + index - 5);
            }
        }
        self.expected = false;
        self.paint(cursor, DEFAULT);
    }

    fn end_line(&mut self, cursor: &mut Cursor) {
        let line = unsafe { notex_tcl_line(self.accessor, cursor.position) };
        if self.fold_comment && cursor.state != COMMENT && comment(cursor.state) {
            if self.level == 0 {
                self.level += 1;
                self.comment_level = true;
            }
        } else if self.visible && self.comment_level {
            self.level -= 1;
            self.previous_level -= 1;
            self.comment_level = false;
        }
        let flags = if self.level > self.previous_level {
            FOLD_HEADER
        } else if !self.visible && self.compact {
            FOLD_WHITE
        } else {
            0
        };
        let level = (flags + self.previous_level + FOLD_BASE)
            .wrapping_add(self.level << 17)
            .wrapping_add(i32::from(self.comment_level) << 16);
        unsafe { notex_tcl_set_level(self.accessor, line, level) };
        self.line_state = if cursor.state == QUOTE {
            LS_QUOTE
        } else if self.previous_slash {
            if comment(cursor.state) { LS_COMMENT } else { 0 }
        } else if cursor.state == COMMENT_BOX {
            LS_BOX
        } else {
            0
        };
        let state = self.line_state
            | if self.sub_brace { LS_BRACE } else { 0 }
            | if self.expected { LS_EXPECTED } else { 0 };
        unsafe { notex_tcl_set_line_state(self.accessor, line, state) };
        self.advance(
            cursor,
            match self.line_state {
                LS_BOX => COMMENT_BOX,
                LS_QUOTE => QUOTE,
                _ => DEFAULT,
            },
        );
        self.previous_slash = false;
        self.previous_level = self.level;
        self.visible = false;
    }

    fn step(&mut self, cursor: &mut Cursor) -> Flow {
        let current = ascii(cursor.current);
        let next = ascii(cursor.next);
        if (current, next) == (b'\r', b'\n') {
            return Flow::Advance;
        }
        let at_end = !cursor.more;
        self.restore_line(cursor, current, next);
        if self.sub_brace {
            if current == b'}' {
                self.sub_brace = false;
                self.paint(cursor, OPERATOR);
                self.advance(cursor, DEFAULT);
                return Flow::Repeat;
            }
            self.paint(cursor, SUB_BRACE);
            if !cursor.line_end {
                return Flow::Advance;
            }
        } else if matches!(cursor.state, DEFAULT | OPERATOR) {
            self.expected &=
                space(cursor.current as u8) || word_start(cursor.current) || current == b'#';
        } else if cursor.state == SUBSTITUTION {
            match current {
                b'(' => {
                    self.sub_paren = true;
                    self.paint(cursor, OPERATOR);
                    self.advance(cursor, SUBSTITUTION);
                    return Flow::Advance;
                }
                b')' => {
                    self.paint(cursor, OPERATOR);
                    self.sub_paren = false;
                    return Flow::Advance;
                }
                b'$' => return Flow::Advance,
                b',' => {
                    self.paint(cursor, OPERATOR);
                    if self.sub_paren {
                        self.advance(cursor, SUBSTITUTION);
                        return Flow::Repeat;
                    }
                    return Flow::Advance;
                }
                _ if !word(cursor.current) => {
                    self.paint(cursor, DEFAULT);
                    self.sub_paren = false;
                }
                _ => {}
            }
        } else if !comment(cursor.state) && !word(cursor.current) {
            if cursor.state == IDENTIFIER && self.expected || cursor.state == MODIFIER {
                self.classify(cursor);
            } else if cursor.state == IDENTIFIER {
                self.paint(cursor, DEFAULT);
            }
        }
        if at_end {
            return Flow::Finish;
        }
        if cursor.line_end {
            self.end_line(cursor);
            return Flow::Repeat;
        }
        if self.previous_slash {
            self.previous_slash = false;
            if current == b'#' && number(cursor.next) {
                self.advance(cursor, NUMBER);
            }
            return Flow::Advance;
        }
        self.previous_slash = current == b'\\';
        if comment(cursor.state) {
            return Flow::Advance;
        }
        if cursor.line_start {
            self.visible = false;
            if cursor.state != QUOTE {
                self.paint(cursor, DEFAULT);
                self.expected = word_start(cursor.current) || space(cursor.current as u8);
            }
        }
        match cursor.state {
            NUMBER if !number(cursor.current) => self.paint(cursor, DEFAULT),
            QUOTE if current == b'"' => {
                self.advance(cursor, DEFAULT);
                self.visible = true;
                return Flow::Repeat;
            }
            QUOTE if matches!(current, b'[' | b']' | b'$') => {
                self.paint(cursor, OPERATOR);
                self.expected = current == b'[';
                self.advance(cursor, QUOTE);
                return Flow::Repeat;
            }
            QUOTE => return Flow::Advance,
            OPERATOR => self.paint(cursor, DEFAULT),
            _ => {}
        }
        if current == b'#' {
            if self.visible {
                if self.expected {
                    self.paint(cursor, COMMENT);
                }
            } else {
                self.paint(cursor, COMMENT_LINE);
                if next == b'~' {
                    self.paint(cursor, BLOCK_COMMENT);
                }
                if cursor.line_start && matches!(next, b'#' | b'-') {
                    self.paint(cursor, COMMENT_BOX);
                }
            }
        }
        self.visible |= !space(cursor.current as u8);
        if current == b'\\' {
            self.previous_slash = true;
            return Flow::Advance;
        }
        if cursor.state == DEFAULT {
            self.enter(cursor, current, next);
        }
        Flow::Advance
    }

    fn enter(&mut self, cursor: &mut Cursor, current: u8, next: u8) {
        if word_start(cursor.current) {
            self.paint(cursor, IDENTIFIER);
        } else if current.is_ascii_digit() && !word(cursor.previous) {
            self.paint(cursor, NUMBER);
        } else {
            match current {
                b'"' => self.paint(cursor, QUOTE),
                b'{' | b'}' => {
                    self.paint(cursor, OPERATOR);
                    self.expected = true;
                    self.level += if current == b'{' { 1 } else { -1 };
                }
                b'[' | b']' | b'(' | b')' => {
                    if current == b'[' {
                        self.expected = true;
                    }
                    self.paint(cursor, OPERATOR);
                }
                b';' => self.expected = true,
                b'$' => {
                    self.sub_paren = false;
                    if next == b'{' {
                        self.paint(cursor, OPERATOR);
                        self.advance(cursor, -1);
                        self.advance(cursor, SUB_BRACE);
                        self.sub_brace = true;
                    } else {
                        self.paint(cursor, SUBSTITUTION);
                    }
                }
                b'#' if (space(cursor.previous as u8) || operator(cursor.previous as u8))
                    && next.is_ascii_hexdigit() =>
                {
                    self.paint(cursor, NUMBER)
                }
                b'-' => self.paint(
                    cursor,
                    if next.is_ascii_digit() {
                        NUMBER
                    } else {
                        MODIFIER
                    },
                ),
                _ if operator(cursor.current as u8) => self.paint(cursor, OPERATOR),
                _ => {}
            }
        }
    }
}

unsafe fn notex_tcl_lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    starting_line: isize,
    fold_comment: bool,
    compact: bool,
) {
    let (state, level) = if starting_line > 0 {
        unsafe {
            (
                notex_tcl_line_state(accessor, starting_line - 1),
                notex_tcl_level(accessor, starting_line - 1),
            )
        }
    } else {
        unsafe { notex_tcl_set_level(accessor, 0, FOLD_BASE | FOLD_HEADER) };
        (0, 0)
    };
    let mut lexer = Lexer {
        context,
        accessor,
        words,
        fold_comment,
        compact,
        line_state: state & 0x0f,
        level: level >> 17,
        previous_level: level >> 17,
        comment_level: level & (1 << 16) != 0,
        expected: state & LS_EXPECTED != 0,
        sub_brace: state & LS_BRACE != 0,
        sub_paren: false,
        previous_slash: false,
        visible: false,
    };
    loop {
        match lexer.step(cursor) {
            Flow::Advance => lexer.advance(cursor, -1),
            Flow::Repeat => {}
            Flow::Finish => break,
        }
    }
}
