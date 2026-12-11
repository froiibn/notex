//! Standard ML and OCaml styling based on the vendored Lexilla lexers.
//! Copyright 2009 James Moffatt and Yuzhou Xin, 2005 Robert Roessler.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const IDENTIFIER: i32 = 1;
const TAGNAME: i32 = 2;
const KEYWORD: i32 = 3;
const LINENUM: i32 = 6;
const OPERATOR: i32 = 7;
const NUMBER: i32 = 8;
const CHARACTER: i32 = 9;
const WHITE: i32 = 10;
const STRING: i32 = 11;
const COMMENT: i32 = 12;

#[repr(C)]
struct Cursor {
    position: isize,
    current: i32,
    previous: i32,
    next: i32,
    state: i32,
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
        line_end: context.at_line_end,
        more: context.more(),
    }
}

unsafe fn notex_sml_advance(context: *mut c_void, cursor: *mut Cursor, current: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    context.ch = current;
    context.forward();
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_sml_style(context: *mut c_void, state: i32) {
    unsafe { &mut *context.cast::<StyleContext>() }.change_state(state);
}

unsafe fn notex_sml_paint(context: *mut c_void, accessor: *mut c_void, end: isize, next: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    let accessor = unsafe { &mut *accessor.cast::<Accessor>() };
    let end = if end >= accessor.length() { accessor.length() - 1 } else { end };
    accessor.colour_to(end as usize, context.state);
    context.change_state(next);
}

unsafe fn notex_sml_relative(context: *mut c_void, offset: isize) -> u8 {
    unsafe { &mut *context.cast::<StyleContext>() }.get_relative(offset) as u8
}

unsafe fn notex_sml_word(words: *const c_void, token: *const u8) -> i32 {
    let word = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    let words = words.cast::<*const WordList>();
    for index in 0..3 {
        if unsafe { &**words.add(index) }.in_list_cstr(word) {
            return KEYWORD + index as i32;
        }
    }
    IDENTIFIER
}

unsafe fn notex_caml_white_end(accessor: *mut c_void, end: isize) -> i32 {
    let accessor = unsafe { &mut *accessor.cast::<Accessor>() };
    let paint_end = if end < accessor.length() { end } else { accessor.length() - 1 };
    accessor.colour_to(paint_end as usize, WHITE);
    accessor.flush();
    let mut position = paint_end - 2;
    while position >= 0 {
        // `StyleAt` returns a char.
        let style = i32::from(accessor.style_at(position) as i8);
        if style != WHITE {
            return style;
        }
        position -= 1;
    }
    STRING
}

fn lex_sml(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let styler: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
    let mut cursor = snapshot(&context);
    let magic = unsafe { &*styler }.get_property_int(b"lexer.caml.magic", 0) != 0;
    unsafe { notex_sml_lex((&raw mut context).cast(), styler.cast(), &mut cursor, words_pointer(words), magic) };
    context.complete();
}

fn lex_caml(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let styler: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
    let mut cursor = snapshot(&context);
    let magic = unsafe { &*styler }.get_property_int(b"lexer.caml.magic", 0) != 0;
    let sml = words[0].in_list_cstr(b"andalso");
    unsafe {
        notex_caml_lex((&raw mut context).cast(), styler.cast(), &mut cursor, words_pointer(words), magic, sml)
    };
    context.complete();
}

fn fold(_: usize, _: isize, _: i32, _: Keywords, _: &mut Accessor) {}

const DESCRIPTIONS: &[&CStr] = &[c"Keywords", c"Keywords2", c"Keywords3"];

pub static SML_MODULE: LexerModule = LexerModule {
    language: 97, // SCLEX_SML
    name: c"SML",
    create: Create::Functions { lexer: lex_sml, folder: Some(fold), classes: &[] },
    word_list_descriptions: Some(DESCRIPTIONS),
};

pub static CAML_MODULE: LexerModule = LexerModule {
    language: 65, // SCLEX_CAML
    name: c"caml",
    create: Create::Functions { lexer: lex_caml, folder: Some(fold), classes: &[] },
    word_list_descriptions: Some(DESCRIPTIONS),
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialect {
    Sml,
    Caml,
    CamlSml,
}

fn digit(ch: i32) -> bool {
    (i32::from(b'0')..=i32::from(b'9')).contains(&ch)
}

fn alpha(ch: i32) -> bool {
    ch == i32::from(b'_') || u8::try_from(ch).is_ok_and(|byte| byte.is_ascii_alphabetic())
}

fn word(ch: i32) -> bool {
    alpha(ch) || digit(ch)
}

fn base_digit(ch: i32, base: u32) -> bool {
    base >= 2 && char::from_u32(ch as u32).is_some_and(|character| character.is_digit(base))
}

fn whitespace(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}

fn number_continues(dialect: Dialect, base: u32, current: i32, previous: i32) -> bool {
    let sml = dialect == Dialect::Sml;
    let caml_sml = dialect == Dialect::CamlSml;
    if (!caml_sml && is(current, b'_')) || (sml && digit(current)) || base_digit(current, base) {
        return true;
    }
    let previous_digit =
        base_digit(previous, base) || !caml_sml && is(previous, b'_') || sml && digit(previous);
    if !caml_sml && matches!(current, 76 | 108 | 110) && previous_digit {
        return true;
    }
    if base != 10 {
        return false;
    }
    let exponent = is(current, b'e') || is(current, b'E');
    let signed_exponent = if caml_sml {
        is(current, b'~')
    } else {
        is(current, b'+') || is(current, b'-')
    };
    (is(current, b'.') && previous_digit)
        || (exponent && (previous_digit || !caml_sml && is(previous, b'.')))
        || (signed_exponent && (is(previous, b'e') || is(previous, b'E')))
}

// strchr also matches the terminating zero, including the lexer sentinel.
fn in_chars(ch: i32, chars: &[u8]) -> bool {
    let ch = ch as u8;
    ch == 0 || chars.contains(&ch)
}

fn is(ch: i32, byte: u8) -> bool {
    ch == i32::from(byte)
}

fn advance_comment(context: *mut c_void, cursor: &mut Cursor, sml: bool) {
    let space = i32::from(b' ');
    let current = if sml { space } else { cursor.current };
    unsafe { notex_sml_advance(context, cursor, current) };
    if !sml {
        cursor.current = space;
    }
}

unsafe fn notex_sml_lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    magic: bool,
) {
    unsafe { lex(context, accessor, cursor, words, magic, Dialect::Sml) };
}

unsafe fn notex_caml_lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    magic: bool,
    sml: bool,
) {
    let dialect = if sml { Dialect::CamlSml } else { Dialect::Caml };
    unsafe { lex(context, accessor, cursor, words, magic, dialect) };
}

unsafe fn lex(
    context: *mut c_void,
    accessor: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    magic: bool,
    dialect: Dialect,
) {
    let sml = dialect == Dialect::Sml;
    let caml_sml = dialect == Dialect::CamlSml;
    let initial = cursor.state & 0x0f;
    let comment_state = if sml { cursor.state } else { initial };
    let mut nesting = if comment_state >= COMMENT {
        initial - COMMENT
    } else {
        0
    };
    let reset = if sml {
        cursor.state < STRING
    } else {
        initial <= CHARACTER || caml_sml && initial == STRING
    };
    if reset {
        cursor.state = DEFAULT;
        unsafe { notex_sml_style(context, DEFAULT) };
    }
    let mut token = 0;
    let mut base = 0;
    let mut escaped_character = false;

    while cursor.more {
        let current = cursor.current;
        let previous = cursor.previous;
        let next = cursor.next;
        let mut transition = None;
        let mut color_end = cursor.position - 1;
        let mut advance = true;
        match cursor.state & 0x0f {
            DEFAULT => {
                token = cursor.position;
                let starts_operator = if sml {
                    in_chars(current, b"!~=<>@^+-*/()[];,:.#")
                } else {
                    in_chars(current, b"!?~=<>@^|&+-*/$%()[]{};,:.#")
                        || caml_sml && (is(current, b'\\') || is(current, b'`'))
                };
                transition = if alpha(current) {
                    Some(IDENTIFIER)
                } else if !caml_sml && is(current, b'`') && alpha(next) {
                    Some(TAGNAME)
                } else if !caml_sml && is(current, b'#') && digit(next) {
                    Some(LINENUM)
                } else if digit(current) {
                    base = 10;
                    if is(current, b'0') {
                        if caml_sml && is(next, b'w') {
                            unsafe { notex_sml_advance(context, cursor, current) };
                        }
                        // The Standard ML lexer uses strchr and tests the low byte.
                        let prefix = if sml {
                            i32::from(cursor.next as u8)
                        } else {
                            cursor.next
                        };
                        let prefixed_base = match (dialect, prefix) {
                            (Dialect::Sml, 0 | 88 | 120)
                            | (Dialect::Caml, 88 | 120)
                            | (Dialect::CamlSml, 120) => Some(16),
                            (Dialect::Caml, 66 | 98) => Some(2),
                            (Dialect::Caml, 79 | 111) => Some(8),
                            _ => None,
                        };
                        if let Some(radix) = prefixed_base {
                            base = radix;
                            unsafe { notex_sml_advance(context, cursor, cursor.current) };
                        }
                    }
                    Some(NUMBER)
                } else if dialect == Dialect::Caml && is(current, b'\'') {
                    escaped_character = false;
                    Some(CHARACTER)
                } else if (sml || caml_sml) && is(current, b'#') && is(next, b'"') {
                    escaped_character = false;
                    unsafe { notex_sml_advance(context, cursor, current) };
                    Some(CHARACTER)
                } else if is(current, b'"') && (!sml || !is(previous, b'#')) {
                    Some(STRING)
                } else if is(current, b'(') && is(next, b'*') {
                    advance_comment(context, cursor, sml);
                    Some(COMMENT)
                } else if starts_operator {
                    Some(OPERATOR)
                } else {
                    None
                };
            }
            IDENTIFIER => {
                if !word(current) && !is(current, b'\'') {
                    let length = cursor.position - token;
                    if length < 24 {
                        let mut bytes = [0; 24];
                        for (index, byte) in bytes[..length as usize].iter_mut().enumerate() {
                            *byte = unsafe { notex_sml_relative(context, index as isize - length) };
                        }
                        let style = if length == 1 && is(previous, b'_') {
                            KEYWORD
                        } else {
                            unsafe { notex_sml_word(words, bytes.as_ptr()) }
                        };
                        unsafe { notex_sml_style(context, style) };
                    }
                    transition = Some(DEFAULT);
                    advance = false;
                }
            }
            TAGNAME if !word(current) && !is(current, b'\'') => {
                transition = Some(DEFAULT);
                advance = false;
            }
            LINENUM if !digit(current) => {
                transition = Some(DEFAULT);
                advance = false;
            }
            OPERATOR => {
                let word_or_space = word(current) || whitespace(current);
                let separators: &[u8] = if sml { b")]};,'\"`#" } else { b")]};,'\"#" };
                let separator = !word_or_space && in_chars(current, separators);
                let continues = in_chars(current, b"!$%&*+-./:<=>?@^|~")
                    || caml_sml && (is(current, b'\\') || is(current, b'`'));
                if word_or_space || separator || !continues {
                    if separator && in_chars(current, b")]};,") {
                        if (is(current, b')') && is(previous, b'('))
                            || (is(current, b']') && is(previous, b'['))
                        {
                            unsafe { notex_sml_style(context, KEYWORD) };
                        }
                        color_end += 1;
                    } else {
                        advance = false;
                    }
                    transition = Some(DEFAULT);
                }
            }
            NUMBER => {
                if !number_continues(dialect, base, current, previous) {
                    transition = Some(DEFAULT);
                    advance = false;
                }
            }
            CHARACTER if !caml_sml => {
                let quote = if sml { b'"' } else { b'\'' };
                let minimum = if sml { 3 } else { 2 };
                if is(current, b'\\') {
                    escaped_character = true;
                    if is(previous, b'\\') {
                        cursor.current = i32::from(b' ');
                    }
                } else if (is(current, quote) && !is(previous, b'\\')) || cursor.line_end {
                    transition = Some(DEFAULT);
                    escaped_character = true;
                    if is(current, quote) {
                        color_end += 1;
                    } else {
                        unsafe { notex_sml_style(context, IDENTIFIER) };
                    }
                } else if !escaped_character && cursor.position - token >= minimum {
                    cursor.state = IDENTIFIER;
                    unsafe { notex_sml_style(context, IDENTIFIER) };
                    advance = false;
                }
            }
            CHARACTER | STRING => {
                if caml_sml && is(current, b'\\') && !is(previous, b'\\') && whitespace(next) {
                    transition = Some(WHITE);
                } else if is(current, b'\\') && is(previous, b'\\') {
                    cursor.current = i32::from(b' ');
                } else if (is(current, b'"') && !is(previous, b'\\')) || caml_sml && cursor.line_end
                {
                    transition = Some(DEFAULT);
                    if is(current, b'"') {
                        color_end += 1;
                    }
                }
            }
            WHITE if !sml && is(current, b'\\') => {
                cursor.current = i32::from(b' ');
                let state = unsafe { notex_caml_white_end(accessor, cursor.position) };
                cursor.state = state;
                unsafe { notex_sml_style(context, state) };
            }
            COMMENT..=15 => {
                if is(current, b'(') && is(next, b'*') {
                    transition = Some(cursor.state + 1);
                    token = cursor.position;
                    advance_comment(context, cursor, sml);
                    nesting += 1;
                } else if is(current, b')') && is(previous, b'*') {
                    transition = if nesting == 0 {
                        Some(DEFAULT)
                    } else {
                        token = 0;
                        nesting -= 1;
                        Some((cursor.state & 0x0f) - 1)
                    };
                    color_end += 1;
                } else if magic
                    && cursor.position - token == 4
                    && is(current, b'c')
                    && is(previous, b'r')
                    && unsafe { notex_sml_relative(context, -2) } == b'@'
                {
                    cursor.state |= 0x10;
                    unsafe { notex_sml_style(context, cursor.state) };
                }
            }
            _ => {}
        }
        if let Some(state) = transition {
            cursor.state = state;
            unsafe { notex_sml_paint(context, accessor, color_end, state) };
        }
        if advance {
            unsafe { notex_sml_advance(context, cursor, cursor.current) };
        }
    }
}
