//! Common Intermediate Language styling based on the vendored Lexilla lexer.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    document::{Document, IDocument},
    lexer::{Lexer as LexerTrait, LexicalClass, into_raw},
    module::{Create, LexerModule},
    option_set::OptionSet,
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_char, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const WORD: i32 = 3;
const STRING: i32 = 6;
const LABEL: i32 = 7;
const OPERATOR: i32 = 8;
const IDENTIFIER: i32 = 9;
const STRING_EOL: i32 = 10;
const FOLD_BASE: i32 = 0x0400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_start: bool,
    line_end: bool,
    more: bool,
}

// The native adapter's callbacks over the Rust lexer runtime; `context` is a
// `StyleContext`, `accessor` an `Accessor` used as a `LexAccessor` and `words`
// the lexer's three word lists.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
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

unsafe fn notex_cil_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_cil_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_cil_token(context: *mut c_void, buffer: *mut u8, length: usize) {
    unsafe { (*context.cast::<StyleContext>()).get_current_into(buffer, length) };
}

unsafe fn notex_cil_word(words: *const c_void, index: i32, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &*words.cast::<WordList>().offset(index as isize) }.in_list_cstr(token)
}

unsafe fn notex_cil_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { styler(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_cil_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { styler(accessor) }.get_line(position)
}

unsafe fn notex_cil_style(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a char.
    i32::from(unsafe { styler(accessor) }.style_at(position) as i8)
}

unsafe fn notex_cil_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { styler(accessor) }.level_at(line)
}

unsafe fn notex_cil_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { styler(accessor) }.set_level(line, level);
}

struct OptionsCil {
    fold: bool,
    fold_comment: bool,
    fold_comment_multiline: bool,
    fold_compact: bool,
}

impl Default for OptionsCil {
    fn default() -> Self {
        Self {
            fold: true,
            fold_comment: false,
            fold_comment_multiline: true,
            fold_compact: true,
        }
    }
}

const WORD_LIST_DESCRIPTIONS: &[&CStr] = &[c"Primary CIL keywords", c"Metadata", c"Opcode instructions"];

const LEXICAL_CLASSES: &[LexicalClass] = &[
    LexicalClass { value: 0, name: c"SCE_CIL_DEFAULT", tags: c"default", description: c"White space" },
    LexicalClass { value: 1, name: c"SCE_CIL_COMMENT", tags: c"comment", description: c"Multi-line comment" },
    LexicalClass { value: 2, name: c"SCE_CIL_COMMENTLINE", tags: c"comment line", description: c"Line comment" },
    LexicalClass { value: 3, name: c"SCE_CIL_WORD", tags: c"keyword", description: c"Keyword 1" },
    LexicalClass { value: 4, name: c"SCE_CIL_WORD2", tags: c"keyword", description: c"Keyword 2" },
    LexicalClass { value: 5, name: c"SCE_CIL_WORD3", tags: c"keyword", description: c"Keyword 3" },
    LexicalClass { value: 6, name: c"SCE_CIL_STRING", tags: c"literal string", description: c"Double quoted string" },
    LexicalClass { value: 7, name: c"SCE_CIL_LABEL", tags: c"label", description: c"Code label" },
    LexicalClass { value: 8, name: c"SCE_CIL_OPERATOR", tags: c"operator", description: c"Operators" },
    LexicalClass { value: 9, name: c"SCE_CIL_IDENTIFIER", tags: c"identifier", description: c"Identifiers" },
    LexicalClass {
        value: 10,
        name: c"SCE_CIL_STRINGEOL",
        tags: c"error literal string",
        description: c"String is not closed",
    },
];

fn valid(start: usize, length: isize, document: *mut IDocument) -> bool {
    let size = Document(document).length() as usize;
    start <= size && length >= 0 && length as usize <= size - start
}

/// The native `LexerCIL`: a `DefaultLexer` with an option set.
struct LexerCil {
    words: [WordList; 3],
    options: OptionsCil,
    properties: OptionSet<OptionsCil>,
}

impl LexerCil {
    fn new() -> Self {
        fn fold(options: &mut OptionsCil) -> &mut bool {
            &mut options.fold
        }
        fn fold_comment(options: &mut OptionsCil) -> &mut bool {
            &mut options.fold_comment
        }
        fn fold_comment_multiline(options: &mut OptionsCil) -> &mut bool {
            &mut options.fold_comment_multiline
        }
        fn fold_compact(options: &mut OptionsCil) -> &mut bool {
            &mut options.fold_compact
        }
        let mut properties = OptionSet::new();
        properties.define_bool("fold", fold, "");
        properties.define_bool("fold.comment", fold_comment, "");
        properties.define_bool(
            "fold.cil.comment.multiline",
            fold_comment_multiline,
            "Set this property to 0 to disable folding multi-line comments when fold.comment=1.",
        );
        properties.define_bool("fold.compact", fold_compact, "");
        properties.define_word_list_sets(WORD_LIST_DESCRIPTIONS);
        Self { words: Default::default(), options: OptionsCil::default(), properties }
    }
}

impl LexerTrait for LexerCil {
    fn property_names(&mut self) -> *const c_char {
        self.properties.property_names()
    }
    fn property_type(&mut self, name: &[u8]) -> i32 {
        self.properties.property_type(name)
    }
    fn describe_property(&mut self, name: &[u8]) -> *const c_char {
        self.properties.describe_property(name)
    }
    fn property_set(&mut self, key: &[u8], value: &[u8]) -> isize {
        if self.properties.property_set(&mut self.options, key, value) { 0 } else { -1 }
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        self.properties.describe_word_list_sets()
    }
    fn word_list_set(&mut self, slot: i32, word_list: &[u8]) -> isize {
        let Some(words) = usize::try_from(slot).ok().and_then(|slot| self.words.get_mut(slot)) else {
            return -1;
        };
        let mut updated = WordList::default();
        updated.set(word_list, false);
        if *words == updated {
            return -1;
        }
        words.set(word_list, false);
        0
    }
    fn lex(&mut self, start: usize, length: isize, initial: i32, document: *mut IDocument) {
        if !valid(start, length, document) {
            return;
        }
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        let initial = if initial == STRING_EOL { DEFAULT } else { initial };
        let raw: *mut Accessor = &mut accessor;
        let mut context = unsafe { StyleContext::new(start, length as usize, initial, raw) };
        let mut cursor = snapshot(&context);
        let words: *const WordList = self.words.as_ptr();
        unsafe { notex_cil_lex((&raw mut context).cast(), &mut cursor, words.cast()) };
        context.complete();
    }
    fn fold(&mut self, start: usize, length: isize, initial: i32, document: *mut IDocument) {
        if !self.options.fold || !valid(start, length, document) {
            return;
        }
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        let first = start as isize;
        let document_length = accessor.length();
        let comments = self.options.fold_comment && self.options.fold_comment_multiline;
        let raw: *mut Accessor = &mut accessor;
        unsafe {
            notex_cil_fold(raw.cast(), first, first + length, document_length, initial, comments, self.options.fold_compact)
        };
    }
    fn line_end_types_supported(&mut self) -> i32 {
        1 // SC_LINE_END_TYPE_UNICODE
    }
    fn primary_style_from_style(&mut self, style: i32) -> i32 {
        style
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"cil".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        127 // SCLEX_CIL
    }
    fn property_get(&mut self, key: &[u8]) -> *const c_char {
        self.properties.property_get(key)
    }
}

unsafe extern "C" fn create_cil_lexer() -> *mut c_void {
    into_raw(Box::new(LexerCil::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: 127, // SCLEX_CIL
    name: c"cil",
    create: Create::Factory(create_cil_lexer),
    word_list_descriptions: Some(WORD_LIST_DESCRIPTIONS),
};

fn ascii(value: i32) -> u8 {
    u8::try_from(value).unwrap_or_default()
}

fn word(value: i32) -> bool {
    (0..128).contains(&value)
        && (ascii(value).is_ascii_alphanumeric() || matches!(ascii(value), b'_' | b'.'))
}

fn operator(value: i32) -> bool {
    // The original strchr classification includes its terminating zero.
    let byte = value as u8;
    byte == 0 || b"!%&*+-/<=>@^|~()[]{}".contains(&byte)
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

struct Lexer {
    context: *mut c_void,
    words: *const c_void,
    at_start: bool,
    labels: bool,
}

impl Lexer {
    fn paint(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_cil_state(self.context, cursor, style, true) };
    }

    fn change(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_cil_state(self.context, cursor, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_cil_advance(self.context, cursor, style) };
    }

    fn classify(&self, cursor: &mut Cursor) {
        let mut token = [0; 100];
        unsafe { notex_cil_token(self.context, token.as_mut_ptr(), token.len()) };
        let style = (0..3)
            .find(|&index| unsafe { notex_cil_word(self.words, index, token.as_ptr()) })
            .map_or(IDENTIFIER, |index| WORD + index);
        self.change(cursor, style);
        self.paint(cursor, DEFAULT);
    }

    fn step(&mut self, cursor: &mut Cursor) {
        if cursor.line_start {
            if cursor.state == STRING {
                self.paint(cursor, STRING);
            }
            self.at_start = true;
        }
        let current = ascii(cursor.current);
        let next = ascii(cursor.next);
        if cursor.state == STRING && current == b'\\' && matches!(next, b'\n' | b'\r') {
            self.advance(cursor, -1);
            if ascii(cursor.current) == b'\r' && ascii(cursor.next) == b'\n' {
                self.advance(cursor, -1);
            }
            return;
        }
        match cursor.state {
            OPERATOR => self.paint(cursor, DEFAULT),
            IDENTIFIER if !word(cursor.current) => {
                if self.labels && current == b':' && next != b':' {
                    self.change(cursor, LABEL);
                    self.advance(cursor, DEFAULT);
                } else {
                    self.classify(cursor);
                }
            }
            COMMENT if (current, next) == (b'*', b'/') => {
                self.advance(cursor, -1);
                self.advance(cursor, DEFAULT);
            }
            COMMENT_LINE if cursor.line_start => self.paint(cursor, DEFAULT),
            STRING if current == b'\\' => {
                if matches!(next, b'"' | b'\\') {
                    self.advance(cursor, -1);
                }
            }
            STRING if current == b'"' => self.advance(cursor, DEFAULT),
            STRING if cursor.line_end => {
                self.change(cursor, STRING_EOL);
                self.advance(cursor, DEFAULT);
            }
            _ => {}
        }
        if cursor.state == DEFAULT {
            let current = ascii(cursor.current);
            let next = ascii(cursor.next);
            if current == b'"' {
                self.paint(cursor, STRING);
            } else if word(cursor.current) {
                self.labels = self.at_start && current != b'.' && !current.is_ascii_digit();
                self.paint(cursor, IDENTIFIER);
            } else if (current, next) == (b'/', b'*') {
                self.paint(cursor, COMMENT);
                self.advance(cursor, -1);
            } else if (current, next) == (b'/', b'/') {
                self.paint(cursor, COMMENT_LINE);
            } else if operator(cursor.current) {
                self.paint(cursor, OPERATOR);
            }
        }
        if !space(ascii(cursor.current)) {
            self.at_start = false;
        }
    }
}

unsafe fn notex_cil_lex(
    context: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
) {
    let mut lexer = Lexer {
        context,
        words,
        at_start: false,
        labels: false,
    };
    while cursor.more {
        lexer.step(cursor);
        lexer.advance(cursor, -1);
    }
}

unsafe fn notex_cil_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    length: isize,
    mut previous_style: i32,
    comments: bool,
    compact: bool,
) {
    let byte = |position| unsafe { notex_cil_byte(accessor, position) };
    let style = |position| unsafe { notex_cil_style(accessor, position) };
    let level = |line| unsafe { notex_cil_level(accessor, line) };
    let mut line = unsafe { notex_cil_line(accessor, start) };
    let mut current = if line > 0 {
        level(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut next = current;
    let mut visible = false;
    for position in start..end {
        let ch = byte(position);
        let current_style = style(position);
        let at_end = ch == b'\n' || ch == b'\r' && byte(position + 1) != b'\n';
        if comments && current_style == COMMENT {
            if previous_style != COMMENT {
                next += 1;
            } else if !at_end && style(position + 1) != COMMENT {
                next -= 1;
            }
        }
        if current_style == OPERATOR {
            next += match ch {
                b'{' => 1,
                b'}' => -1,
                _ => 0,
            };
        }
        visible |= !space(ch);
        if at_end || position == end - 1 {
            let mut fold = current | (next << 16);
            if !visible && compact {
                fold |= FOLD_WHITE;
            }
            if current < next {
                fold |= FOLD_HEADER;
            }
            if fold != level(line) {
                unsafe { notex_cil_set_level(accessor, line, fold) };
            }
            line += 1;
            current = next;
            if compact && position == length - 1 {
                unsafe { notex_cil_set_level(accessor, line, fold | FOLD_WHITE) };
            }
            visible = false;
        }
        previous_style = current_style;
    }
}
