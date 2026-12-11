//! REBOL styling based on the vendored Lexilla lexer.
//! Copyright 2005 Pascal Hurni. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT_LINE: i32 = 1;
const COMMENT_BLOCK: i32 = 2;
const PREFACE: i32 = 3;
const OPERATOR: i32 = 4;
const CHARACTER: i32 = 5;
const QUOTED: i32 = 6;
const BRACED: i32 = 7;
const NUMBER: i32 = 8;
const PAIR: i32 = 9;
const TUPLE: i32 = 10;
const BINARY: i32 = 11;
const MONEY: i32 = 12;
const ISSUE: i32 = 13;
const TAG: i32 = 14;
const FILE: i32 = 15;
const EMAIL: i32 = 16;
const URL: i32 = 17;
const DATE: i32 = 18;
const TIME: i32 = 19;
const IDENTIFIER: i32 = 20;
const WORD: i32 = 21;
const WORD8: i32 = 28;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_end: bool,
    more: bool,
}

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext`, `accessor` an `Accessor` and `words` the keyword list array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
        next: context.ch_next,
        state: context.state,
        line_end: context.at_line_end,
        more: context.more(),
    }
}

#[inline]
unsafe fn styler<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_rebol_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_rebol_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_rebol_token(context: *mut c_void, buffer: *mut u8, length: usize) {
    unsafe { (*context.cast::<StyleContext>()).get_current_lowered_into(buffer, length) };
}

unsafe fn notex_rebol_word(words: *const c_void, index: i32, token: *const u8) -> bool {
    let token = unsafe { std::ffi::CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &**words.cast::<*const WordList>().offset(index as isize) }.in_list_cstr(token)
}

unsafe fn notex_rebol_relative(context: *mut c_void, offset: isize) -> u8 {
    unsafe { &mut *context.cast::<StyleContext>() }.get_relative(offset) as u8
}

unsafe fn notex_rebol_set_state(context: *mut c_void, accessor: *mut c_void, state: i32) {
    let position = unsafe { &*context.cast::<StyleContext>() }.current_pos;
    let accessor = unsafe { styler(accessor) };
    let line = accessor.get_line(position as isize);
    accessor.set_line_state(line, state);
}

unsafe fn notex_rebol_style(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a char.
    i32::from(unsafe { styler(accessor) }.style_at(position) as i8)
}

unsafe fn notex_rebol_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_rebol_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_rebol_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_rebol_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

fn lex_rebol(start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let nesting = if initial == BRACED || initial == COMMENT_BLOCK {
        let line = accessor.get_line(start as isize);
        accessor.get_line_state(line - 1)
    } else {
        0
    };
    let style = if initial == COMMENT_LINE { DEFAULT } else { initial };
    let styler: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
    let mut cursor = snapshot(&context);
    unsafe {
        notex_rebol_lex(
            (&raw mut context).cast(),
            styler.cast(),
            &mut cursor,
            words_pointer(words),
            initial,
            nesting,
            start == 0,
        )
    };
    context.complete();
}

fn fold_rebol(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_rebol_fold(accessor.cast(), first, first + length) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 71, // SCLEX_REBOL
    name: c"rebol",
    create: Create::Functions { lexer: lex_rebol, folder: Some(fold_rebol), classes: &[] },
    word_list_descriptions: Some(&[c"Keywords"]),
};

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

fn space_or_tab(byte: u8) -> bool {
    matches!(byte, b'\t' | b' ')
}

fn word_start(current: u8, next: u8) -> bool {
    matches!(current, b'+' | b'-' | b'.') && !next.is_ascii_digit()
        || current.is_ascii_alphabetic()
        || b"?!'*&|=_~".contains(&current)
}

fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"?!.'+-*&|=_~".contains(&byte)
}

fn operator(current: u8, next: u8, third: u8) -> bool {
    if space_or_tab(next) {
        return b"+-*/<>=?".contains(&current);
    }
    space_or_tab(third)
        && matches!(
            (current, next),
            (b'*', b'*')
                | (b'/', b'/')
                | (b'<', b'=' | b'>')
                | (b'>', b'=')
                | (b'=', b'=' | b'?')
                | (b'?', b'?')
        )
}

fn binary_start(current: u8, next: u8, third: u8, fourth: u8) -> bool {
    matches!((current, next), (b'#', b'{'))
        || current.is_ascii_digit()
            && (matches!((next, third), (b'#', b'{'))
                || next.is_ascii_digit() && matches!((third, fourth), (b'#', b'{')))
}

struct Lexer {
    context: *mut c_void,
    accessor: *mut c_void,
    words: *const c_void,
    string_level: i32,
    block_comment: bool,
    dot_count: i32,
}

impl Lexer {
    fn paint(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_rebol_state(self.context, cursor, style, true) };
    }

    fn change(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_rebol_state(self.context, cursor, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_rebol_advance(self.context, cursor, style) };
    }

    fn relative(&self, offset: isize) -> u8 {
        unsafe { notex_rebol_relative(self.context, offset) }
    }

    fn keyword(&mut self, cursor: &mut Cursor) {
        let mut token = [0; 100];
        unsafe { notex_rebol_token(self.context, token.as_mut_ptr(), token.len()) };
        self.block_comment = token.starts_with(b"comment\0");
        for index in (0..8).rev() {
            if unsafe { notex_rebol_word(self.words, index, token.as_ptr()) } {
                self.change(cursor, WORD + index);
                break;
            }
        }
    }

    fn preface_end(&self, current: u8, next: u8) -> bool {
        if !current.eq_ignore_ascii_case(&b'r')
            || !next.eq_ignore_ascii_case(&b'e')
            || !(2..5)
                .zip(b"bol")
                .all(|(offset, expected)| self.relative(offset).eq_ignore_ascii_case(expected))
        {
            return false;
        }
        let mut offset = 5;
        while space_or_tab(self.relative(offset)) {
            offset += 1;
        }
        self.relative(offset) == b'['
    }

    fn step(&mut self, cursor: &mut Cursor) {
        if cursor.line_end {
            let inside_braces = matches!(cursor.state, BRACED | COMMENT_BLOCK);
            if !inside_braces && !matches!(cursor.state, BINARY | PREFACE) {
                self.paint(cursor, DEFAULT);
            }
            let state = if inside_braces { self.string_level } else { 0 };
            unsafe { notex_rebol_set_state(self.context, self.accessor, state) };
            return;
        }
        let byte = |value: i32| u8::try_from(value).unwrap_or_default();
        let mut current = byte(cursor.current);
        let mut next = byte(cursor.next);
        if space_or_tab(current)
            && matches!(
                cursor.state,
                OPERATOR
                    | CHARACTER
                    | NUMBER
                    | PAIR
                    | TUPLE
                    | FILE
                    | DATE
                    | TIME
                    | MONEY
                    | ISSUE
                    | URL
                    | EMAIL
            )
        {
            self.paint(cursor, DEFAULT);
        }
        if cursor.state == IDENTIFIER {
            match current {
                b':' if !space(next) => self.change(cursor, URL),
                b'@' => self.change(cursor, EMAIL),
                b'$' => self.change(cursor, MONEY),
                _ => {}
            }
        }
        if cursor.state == IDENTIFIER || (WORD..=WORD8).contains(&cursor.state) {
            if !word_byte(current) {
                self.keyword(cursor);
                if current != b'/' {
                    self.paint(cursor, DEFAULT);
                }
            }
        } else if cursor.state == NUMBER {
            match current {
                b'x' => self.change(cursor, PAIR),
                b':' => self.change(cursor, TIME),
                b'-' | b'/' => self.change(cursor, DATE),
                b'.' => {
                    self.dot_count += 1;
                    if self.dot_count >= 2 {
                        self.change(cursor, TUPLE);
                    }
                }
                _ => {}
            }
        }
        match cursor.state {
            QUOTED | CHARACTER => {
                if current == b'^' && next == b'"' {
                    self.advance(cursor, -1);
                } else if current == b'"' {
                    self.advance(cursor, DEFAULT);
                }
            }
            BRACED | COMMENT_BLOCK => match current {
                b'}' => {
                    self.string_level = self.string_level.saturating_sub(1);
                    if self.string_level == 0 {
                        self.advance(cursor, DEFAULT);
                    }
                }
                b'{' => self.string_level = self.string_level.saturating_add(1),
                _ => {}
            },
            BINARY if current == b'}' => self.advance(cursor, DEFAULT),
            TAG if current == b'>' => self.advance(cursor, DEFAULT),
            PREFACE if self.preface_end(current, next) => self.paint(cursor, DEFAULT),
            _ => {}
        }
        current = byte(cursor.current);
        next = byte(cursor.next);
        if matches!(
            cursor.state,
            NUMBER | PAIR | TUPLE | MONEY | ISSUE | EMAIL | URL | DATE | TIME
        ) && matches!(current, b'(' | b'[' | b')' | b']')
        {
            self.paint(cursor, DEFAULT);
        }
        if cursor.state != DEFAULT {
            return;
        }
        let third = self.relative(2);
        let state = if operator(current, next, third) {
            OPERATOR
        } else if binary_start(current, next, third, self.relative(3)) {
            BINARY
        } else if word_start(current, next) {
            IDENTIFIER
        } else {
            match current {
                b'0'..=b'9' | b'+' | b'-' | b'.' | b',' => {
                    self.dot_count = 0;
                    NUMBER
                }
                b'"' => QUOTED,
                b'{' => {
                    self.string_level = self.string_level.saturating_add(1);
                    if self.block_comment {
                        COMMENT_BLOCK
                    } else {
                        BRACED
                    }
                }
                b';' => COMMENT_LINE,
                b'$' => MONEY,
                b'%' => FILE,
                b'<' => TAG,
                b'#' if next == b'"' => {
                    self.paint(cursor, CHARACTER);
                    self.advance(cursor, -1);
                    return;
                }
                b'#' if next != b'{' => ISSUE,
                _ => return,
            }
        };
        self.paint(cursor, state);
    }
}

unsafe fn notex_rebol_lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    initial: i32,
    string_level: i32,
    at_start: bool,
) {
    let mut lexer = Lexer {
        context,
        accessor,
        words,
        string_level,
        block_comment: initial == COMMENT_BLOCK,
        dot_count: 0,
    };
    if at_start {
        lexer.paint(cursor, PREFACE);
    }
    while cursor.more {
        lexer.step(cursor);
        lexer.advance(cursor, -1);
    }
}

unsafe fn notex_rebol_fold(accessor: *mut c_void, start: isize, end: isize) {
    let byte = |position| unsafe { notex_rebol_byte(accessor, position) };
    let level = |line| unsafe { notex_rebol_level(accessor, line) };
    let mut line = unsafe { notex_rebol_line(accessor, start) };
    let mut previous = level(line) & FOLD_MASK;
    let mut current = previous;
    let mut visible = false;
    for position in start..end {
        let ch = byte(position);
        if unsafe { notex_rebol_style(accessor, position) } == DEFAULT {
            match ch {
                b'[' => current += 1,
                b']' => current -= 1,
                _ => {}
            }
        }
        if ch == b'\n' || ch == b'\r' && byte(position + 1) != b'\n' {
            let mut fold = previous;
            if !visible {
                fold |= FOLD_WHITE;
            }
            if current > previous && visible {
                fold |= FOLD_HEADER;
            }
            if fold != level(line) {
                unsafe { notex_rebol_set_level(accessor, line, fold) };
            }
            line += 1;
            previous = current;
            visible = false;
        }
        visible |= !space(ch);
    }
    unsafe { notex_rebol_set_level(accessor, line, previous | (level(line) & !FOLD_MASK)) };
}
