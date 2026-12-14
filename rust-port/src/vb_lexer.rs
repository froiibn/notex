//! Visual Basic and VBScript styling based on the vendored Lexilla lexers.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    document::{Document, IDocument, Position},
    lexer::{Lexer as LexerInterface, LexicalClass},
    module::{Create, LexerModule, valid_range},
    option_set::OptionSet,
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_char, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const KEYWORD: i32 = 3;
const STRING: i32 = 4;
const PREPROCESSOR: i32 = 5;
const OPERATOR: i32 = 6;
const IDENTIFIER: i32 = 7;
const DATE: i32 = 8;
const STRING_EOL: i32 = 9;
const KEYWORD2: i32 = 10;
const FILE_NUMBER: i32 = 100;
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

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a `StyleContext`, an `Accessor` and the lexer's array of four
// `WordList` objects.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
        next: context.ch_next,
        state: context.state,
        line_end: context.at_line_end,
        more: context.more(),
    }
}

unsafe fn accessor_of<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_vb_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_vb_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_vb_token(context: *mut c_void, buffer: *mut u8, length: usize) {
    unsafe { (*context.cast::<StyleContext>()).get_current_lowered_into(buffer, length) };
}

unsafe fn notex_vb_word(words: *const c_void, index: i32, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &*words.cast::<WordList>().offset(index as isize) }.in_list_cstr(token)
}

unsafe fn notex_vb_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_vb_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_vb_line_start(accessor: *mut c_void, line: isize) -> isize {
    unsafe { accessor_of(accessor) }.line_start(line)
}

unsafe fn notex_vb_indent(accessor: *mut c_void, line: isize) -> i32 {
    let mut flags = 0;
    let mut comment = |styler: &mut Accessor, position: isize, length: isize| length > 0 && styler.at(position) == b'\'';
    unsafe { accessor_of(accessor) }.indent_amount(line, Some(&mut flags), Some(&mut comment))
}

unsafe fn notex_vb_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

fn ascii(value: i32) -> u8 {
    u8::try_from(value).unwrap_or_default()
}

fn word(value: i32, digits: bool) -> bool {
    !(0..128).contains(&value)
        || ascii(value).is_ascii_alphabetic()
        || value == i32::from(b'_')
        || digits && (ascii(value).is_ascii_digit() || value == i32::from(b'.'))
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

struct Lexer {
    context: *mut c_void,
    words: *const c_void,
    script: bool,
    multiline: bool,
    visible: bool,
    file_digits: u8,
}

impl Lexer {
    fn paint(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_vb_state(self.context, cursor, style, true) };
    }

    fn change(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_vb_state(self.context, cursor, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_vb_advance(self.context, cursor, style) };
    }

    fn check_identifier(&self, cursor: &mut Cursor) {
        let trim_type = !self.script && b"%&@!#$".contains(&ascii(cursor.current));
        if trim_type {
            self.advance(cursor, -1);
        }
        if ascii(cursor.current) == b']' {
            self.advance(cursor, -1);
        }
        let mut token = [0; 100];
        unsafe { notex_vb_token(self.context, token.as_mut_ptr(), token.len()) };
        if trim_type
            && let Some(end) = token.iter().position(|&byte| byte == 0)
            && end > 0
        {
            token[end - 1] = 0;
        }
        if token.starts_with(b"rem\0") {
            self.change(cursor, COMMENT);
            return;
        }
        for index in 0..4 {
            if unsafe { notex_vb_word(self.words, index, token.as_ptr()) } {
                self.change(
                    cursor,
                    if index == 0 {
                        KEYWORD
                    } else {
                        KEYWORD2 + index - 1
                    },
                );
                break;
            }
        }
        self.paint(cursor, DEFAULT);
    }

    fn step(&mut self, cursor: &mut Cursor) {
        let current = ascii(cursor.current);
        let next = ascii(cursor.next);
        match cursor.state {
            OPERATOR => self.paint(cursor, DEFAULT),
            IDENTIFIER if !word(cursor.current, true) => self.check_identifier(cursor),
            NUMBER if !(current.is_ascii_hexdigit() || b".-+_".contains(&current)) => {
                self.paint(cursor, DEFAULT);
            }
            STRING if current == b'"' => {
                if next == b'"' {
                    self.advance(cursor, -1);
                } else {
                    if next.eq_ignore_ascii_case(&b'c') {
                        self.advance(cursor, -1);
                    }
                    self.advance(cursor, DEFAULT);
                }
            }
            STRING if cursor.line_end && !self.multiline => {
                self.visible = false;
                self.change(cursor, STRING_EOL);
                self.advance(cursor, DEFAULT);
            }
            COMMENT | PREPROCESSOR if cursor.line_end => {
                self.visible = false;
                self.advance(cursor, DEFAULT);
            }
            FILE_NUMBER => {
                match current {
                    b'0'..=b'9' => {
                        self.file_digits += 1;
                        if self.file_digits > 3 {
                            self.change(cursor, DATE);
                        }
                    }
                    b'\r' | b'\n' | b',' => {
                        self.change(cursor, NUMBER);
                        self.paint(cursor, DEFAULT);
                    }
                    b'#' => {
                        self.change(cursor, DATE);
                        self.advance(cursor, DEFAULT);
                    }
                    _ => self.change(cursor, DATE),
                }
                if cursor.state != FILE_NUMBER {
                    self.file_digits = 0;
                }
            }
            DATE if cursor.line_end => {
                self.visible = false;
                self.change(cursor, STRING_EOL);
                self.advance(cursor, DEFAULT);
            }
            DATE if current == b'#' => self.advance(cursor, DEFAULT),
            _ => {}
        }

        if cursor.state == DEFAULT {
            let current = ascii(cursor.current);
            let next = ascii(cursor.next);
            let style = match current {
                b'\'' => Some(COMMENT),
                b'"' => Some(STRING),
                b'#' if !self.visible => Some(PREPROCESSOR),
                b'#' => Some(FILE_NUMBER),
                b'&' if matches!(next.to_ascii_lowercase(), b'h' | b'o' | b'b') => {
                    self.paint(cursor, NUMBER);
                    self.advance(cursor, -1);
                    None
                }
                b'0'..=b'9' => Some(NUMBER),
                b'.' if next.is_ascii_digit() => Some(NUMBER),
                byte if byte == b'[' || word(cursor.current, false) => Some(IDENTIFIER),
                byte if b"%^&*()-+=|{}[]:;<>,/?!.~\\".contains(&byte) => Some(OPERATOR),
                _ => None,
            };
            if let Some(style) = style {
                self.paint(cursor, style);
            }
        }
        if cursor.line_end {
            self.visible = false;
        }
        self.visible |= !space(ascii(cursor.current));
    }
}

unsafe fn notex_vb_lex(
    context: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    script: bool,
    multiline: bool,
) {
    let mut lexer = Lexer {
        context,
        words,
        script,
        multiline,
        visible: false,
        file_digits: 0,
    };
    while cursor.more {
        lexer.step(cursor);
        lexer.advance(cursor, -1);
    }
    if cursor.state == IDENTIFIER && !word(cursor.current, true) {
        lexer.check_identifier(cursor);
    }
}

unsafe fn notex_vb_fold(accessor: *mut c_void, mut start: isize, end: isize) {
    let mut line = unsafe { notex_vb_line(accessor, start) };
    if start > 0 && line > 0 {
        line -= 1;
        start = unsafe { notex_vb_line_start(accessor, line) };
    }
    let indent = |line| unsafe { notex_vb_indent(accessor, line) };
    let byte = |position| unsafe { notex_vb_byte(accessor, position) };
    let mut current = indent(line);
    for position in start..end {
        let byte_at_position = byte(position);
        if byte_at_position != b'\n' && !(byte_at_position == b'\r' && byte(position + 1) != b'\n')
        {
            continue;
        }
        let mut fold = current;
        let next = indent(line + 1);
        if current & FOLD_WHITE == 0 {
            let level = current & FOLD_MASK;
            if level < next & FOLD_MASK
                || next & FOLD_WHITE != 0 && level < indent(line + 2) & FOLD_MASK
            {
                fold |= FOLD_HEADER;
            }
        }
        unsafe { notex_vb_set_level(accessor, line, fold) };
        line += 1;
        current = next;
    }
}

/// The adapter's `OptionsVB`.
#[derive(Default)]
struct OptionsVB {
    fold: bool,
    allow_multiline_str: bool,
}

const WORD_LIST_DESCRIPTIONS: &[&CStr] = &[c"Keywords", c"user1", c"user2", c"user3"];

fn option_set() -> OptionSet<OptionsVB> {
    let mut properties = OptionSet::new();
    properties.define_bool("fold", |options: &mut OptionsVB| &mut options.fold, "");
    properties.define_bool(
        "lexer.vb.strings.multiline",
        |options: &mut OptionsVB| &mut options.allow_multiline_str,
        "Set to 1 to allow strings to continue over line ends.",
    );
    properties.define_word_list_sets(WORD_LIST_DESCRIPTIONS);
    properties
}

const fn class(value: i32, name: &'static CStr, tags: &'static CStr, description: &'static CStr) -> LexicalClass {
    LexicalClass { value, name, tags, description }
}

static LEXICAL_CLASSES: [LexicalClass; 13] = [
    class(0, c"SCE_B_DEFAULT", c"default", c"White space"),
    class(1, c"SCE_B_COMMENT", c"comment", c"Comment: '"),
    class(2, c"SCE_B_NUMBER", c"literal numeric", c"Number"),
    class(3, c"SCE_B_KEYWORD", c"keyword", c"Keyword"),
    class(4, c"SCE_B_STRING", c"literal string", c"Double quoted string"),
    class(5, c"SCE_B_PREPROCESSOR", c"preprocessor", c"Preprocessor"),
    class(6, c"SCE_B_OPERATOR", c"operator", c"Operators"),
    class(7, c"SCE_B_IDENTIFIER", c"identifier", c"Identifiers"),
    class(8, c"SCE_B_DATE", c"literal date", c"Date"),
    class(9, c"SCE_B_STRINGEOL", c"error literal string", c"End of line where string is not closed"),
    class(10, c"SCE_B_KEYWORD2", c"identifier", c"Keywords2"),
    class(11, c"SCE_B_KEYWORD3", c"identifier", c"Keywords3"),
    class(12, c"SCE_B_KEYWORD4", c"identifier", c"Keywords4"),
];

/// The adapter's `LexerVB` (a `DefaultLexer` with an option set).
struct LexerVB {
    name: &'static CStr,
    identifier: i32,
    script: bool,
    words: [WordList; 4],
    options: OptionsVB,
    properties: OptionSet<OptionsVB>,
}

impl LexerVB {
    fn new(name: &'static CStr, identifier: i32, script: bool) -> Self {
        Self {
            name,
            identifier,
            script,
            words: Default::default(),
            options: OptionsVB::default(),
            properties: option_set(),
        }
    }
}

impl LexerInterface for LexerVB {
    fn property_names(&mut self) -> *const c_char {
        self.properties.property_names()
    }
    fn property_type(&mut self, name: &[u8]) -> i32 {
        self.properties.property_type(name)
    }
    fn describe_property(&mut self, name: &[u8]) -> *const c_char {
        self.properties.describe_property(name)
    }
    fn property_set(&mut self, key: &[u8], value: &[u8]) -> Position {
        if self.properties.property_set(&mut self.options, key, value) { 0 } else { -1 }
    }
    fn property_get(&mut self, key: &[u8]) -> *const c_char {
        self.properties.property_get(key)
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        self.properties.describe_word_list_sets()
    }
    fn word_list_set(&mut self, n: i32, list: &[u8]) -> Position {
        let changed = usize::try_from(n)
            .ok()
            .and_then(|n| self.words.get_mut(n))
            .is_some_and(|words| words.set(list, true));
        if changed { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, mut initial: i32, document: *mut IDocument) {
        if !valid_range(start, length, Document(document).length()) {
            return;
        }
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        accessor.start_at(start);
        if initial == STRING_EOL || initial == COMMENT || initial == PREPROCESSOR {
            initial = DEFAULT;
        }
        let mut context = unsafe { StyleContext::new(start, length as usize, initial, &mut accessor) };
        let mut cursor = snapshot(&context);
        let words: *const WordList = self.words.as_ptr();
        unsafe {
            notex_vb_lex(
                (&raw mut context).cast(),
                &mut cursor,
                words.cast(),
                self.script,
                self.options.allow_multiline_str,
            )
        };
        context.complete();
    }
    fn fold(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        if !self.options.fold || !valid_range(start, length, Document(document).length()) {
            return;
        }
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        let first = start as isize;
        let accessor: *mut Accessor = &mut accessor;
        unsafe { notex_vb_fold(accessor.cast(), first, first + length) };
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        self.name.as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        self.identifier
    }
}

unsafe extern "C" fn factory_vb() -> *mut c_void {
    crate::lexlib::lexer::into_raw(Box::new(LexerVB::new(c"vb", 8, false))) // SCLEX_VB
}

unsafe extern "C" fn factory_vbscript() -> *mut c_void {
    crate::lexlib::lexer::into_raw(Box::new(LexerVB::new(c"vbscript", 28, true))) // SCLEX_VBSCRIPT
}

pub static MODULE_VB: LexerModule = LexerModule {
    language: 8, // SCLEX_VB
    name: c"vb",
    create: Create::Factory(factory_vb),
    word_list_descriptions: Some(WORD_LIST_DESCRIPTIONS),
};

pub static MODULE_VBSCRIPT: LexerModule = LexerModule {
    language: 28, // SCLEX_VBSCRIPT
    name: c"vbscript",
    create: Create::Factory(factory_vbscript),
    word_list_descriptions: Some(WORD_LIST_DESCRIPTIONS),
};
