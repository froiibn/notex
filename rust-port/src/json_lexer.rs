//! Styling and folding for Lexilla's JSON and JSON-LD lexer.
//! Ported from lexilla/lexers/LexJSON.cxx by nkmathew.
//! See lexilla/License.txt for license terms.

use crate::lexlib::{
    accessor::Accessor,
    document::IDocument,
    lexer::{Lexer as LexerTrait, into_raw},
    module::{Create, LexerModule, valid_range},
    option_set::OptionSet,
    style_context::StyleContext,
    word_list::WordList,
};
use std::{
    ffi::{CStr, c_char, c_void},
    ptr::null_mut,
};

const DEFAULT: i32 = 0;
const NUMBER: i32 = 1;
const STRING: i32 = 2;
const STRING_EOL: i32 = 3;
const PROPERTY: i32 = 4;
const ESCAPE: i32 = 5;
const LINE_COMMENT: i32 = 6;
const BLOCK_COMMENT: i32 = 7;
const OPERATOR: i32 = 8;
const URI: i32 = 9;
const COMPACT_IRI: i32 = 10;
const KEYWORD: i32 = 11;
const LD_KEYWORD: i32 = 12;
const ERROR: i32 = 13;

const LINE_START: i32 = 1;
const AT_LINE_END: i32 = 2;
const MATCH_LINE_END: i32 = 4;
const MORE: i32 = 8;

const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
const CHUNK: usize = 4096;

#[repr(C)]
struct LexerState {
    escape_digits: i32,
    iri_colons: i32,
    iri_invalid: i32,
}

impl LexerState {
    fn reset_iri(&mut self) {
        self.iri_colons = 0;
        self.iri_invalid = 0;
    }

    fn add_iri_character(&mut self, character: i32) {
        if character == i32::from(b':') {
            self.iri_colons = self.iri_colons.saturating_add(1);
        } else if !one_of(character, b"$_-") && !alphabetic(character) {
            self.iri_invalid = 1;
        }
    }

    fn compact_iri(&self) -> bool {
        self.iri_invalid == 0 && self.iri_colons == 1
    }

    fn start_escape(&mut self, next: i32) -> bool {
        self.escape_digits = if next == i32::from(b'u') { 5 } else { 0 };
        one_of(next, b"\\\"tnbfru/")
    }
}

#[repr(C)]
struct Cursor {
    position: usize,
    state: i32,
    previous: i32,
    current: i32,
    next: i32,
    flags: i32,
}

// The native adapter's callbacks over the Rust lexer runtime; `native` is a
// `StyleContext`, `styler` an `Accessor` used as a `LexAccessor` and `words` a
// `WordList`.
fn cursor_of(context: &StyleContext) -> Cursor {
    Cursor {
        position: context.current_pos,
        state: context.state,
        previous: context.ch_prev,
        current: context.ch,
        next: context.ch_next,
        flags: if context.at_line_start { LINE_START } else { 0 }
            | if context.at_line_end { AT_LINE_END } else { 0 }
            | if context.match_line_end() { MATCH_LINE_END } else { 0 }
            | if context.more() { MORE } else { 0 },
    }
}

#[inline]
unsafe fn accessor<'a>(styler: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *styler.cast::<Accessor>() }
}

unsafe fn notex_json_forward(context: *mut c_void, cursor: *mut Cursor, state: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if state < 0 {
        context.forward();
    } else {
        context.forward_set_state(state);
    }
    unsafe { *cursor = cursor_of(context) };
}

unsafe fn notex_json_state(context: *mut c_void, state: i32, paint: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint != 0 {
        context.set_state(state);
    } else {
        context.change_state(state);
    }
}

unsafe fn notex_json_read(
    styler: *mut c_void,
    start: usize,
    count: usize,
    text: *mut u8,
    style_count: usize,
    styles: *mut u8,
) {
    let styler = unsafe { accessor(styler) };
    let size = styler.length() as usize;
    let available = if start < size { count.min(size - start) } else { 0 };
    if available != 0 {
        unsafe {
            styler
                .multi_byte_access()
                .get_char_range(text, start as isize, available as isize)
        };
    }
    unsafe { std::ptr::write_bytes(text.add(available), 0, count - available) };
    for i in 0..style_count {
        unsafe { *styles.add(i) = styler.style_index_at(start.wrapping_add(i) as isize) as u8 };
    }
}

unsafe fn notex_json_word(words: *const c_void, word: *const c_char) -> i32 {
    let word = unsafe { CStr::from_ptr(word) }.to_bytes();
    i32::from(unsafe { &*words.cast::<WordList>() }.in_list_cstr(word))
}

unsafe fn notex_json_line(styler: *mut c_void, position: usize) -> isize {
    unsafe { accessor(styler) }.get_line(position as isize)
}

unsafe fn notex_json_level(styler: *mut c_void, line: isize) -> i32 {
    unsafe { accessor(styler) }.level_at(line)
}

unsafe fn notex_json_set_level(styler: *mut c_void, line: isize, level: i32) {
    unsafe { accessor(styler) }.set_level(line, level);
}

const WORD_LIST_DESCRIPTIONS: &[&CStr] = &[c"JSON Keywords", c"JSON-LD Keywords"];

#[derive(Default)]
struct Options {
    compact: bool,
    fold: bool,
    allow_comments: bool,
    escape_sequence: bool,
}

/// The native `RustJson`: a `DefaultLexer` with the JSON options and lists.
struct JsonLexer {
    options: Options,
    properties: OptionSet<Options>,
    words: [WordList; 2],
    state: LexerState,
}

impl JsonLexer {
    fn new() -> Self {
        fn escape_sequence(options: &mut Options) -> &mut bool {
            &mut options.escape_sequence
        }
        fn allow_comments(options: &mut Options) -> &mut bool {
            &mut options.allow_comments
        }
        fn compact(options: &mut Options) -> &mut bool {
            &mut options.compact
        }
        fn fold(options: &mut Options) -> &mut bool {
            &mut options.fold
        }
        let mut properties = OptionSet::new();
        properties.define_bool(
            "lexer.json.escape.sequence",
            escape_sequence,
            "Set to 1 to enable highlighting of escape sequences in strings",
        );
        properties.define_bool(
            "lexer.json.allow.comments",
            allow_comments,
            "Set to 1 to enable highlighting of line/block comments in JSON",
        );
        properties.define_bool("fold.compact", compact, "");
        properties.define_bool("fold", fold, "");
        properties.define_word_list_sets(WORD_LIST_DESCRIPTIONS);
        Self {
            options: Options::default(),
            properties,
            words: Default::default(),
            state: LexerState { escape_digits: 0, iri_colons: 0, iri_invalid: 0 },
        }
    }
}

impl LexerTrait for JsonLexer {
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
    fn property_get(&mut self, key: &[u8]) -> *const c_char {
        self.properties.property_get(key)
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        self.properties.describe_word_list_sets()
    }
    fn word_list_set(&mut self, slot: i32, value: &[u8]) -> isize {
        let changed = usize::try_from(slot)
            .ok()
            .and_then(|slot| self.words.get_mut(slot))
            .is_some_and(|words| words.set(value, false));
        if changed { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: isize, init_style: i32, document: *mut IDocument) {
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let size = styler.length() as usize;
        if start <= size && length >= 0 {
            let count = (length as usize).min(size - start);
            let raw: *mut Accessor = &mut styler;
            let mut context = unsafe { StyleContext::new(start, count, init_style, raw) };
            let mut cursor = cursor_of(&context);
            let keywords: *const WordList = &self.words[0];
            let keywords_ld: *const WordList = &self.words[1];
            unsafe {
                notex_json_lex(
                    (&raw mut context).cast(),
                    raw.cast(),
                    &mut cursor,
                    &mut self.state,
                    keywords.cast(),
                    keywords_ld.cast(),
                    i32::from(self.options.escape_sequence),
                    i32::from(self.options.allow_comments),
                )
            };
            context.complete();
        }
    }
    fn fold(&mut self, start: usize, length: isize, _: i32, document: *mut IDocument) {
        if self.options.fold {
            let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
            if valid_range(start, length, styler.length()) {
                let raw: *mut Accessor = &mut styler;
                unsafe { notex_json_fold(raw.cast(), start, start + length as usize, i32::from(self.options.compact)) };
            }
        }
    }
    fn get_name(&mut self) -> *const c_char {
        c"json".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        120 // SCLEX_JSON
    }
}

unsafe extern "C" fn create_json_lexer() -> *mut c_void {
    into_raw(Box::new(JsonLexer::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: 120, // SCLEX_JSON
    name: c"json",
    create: Create::Factory(create_json_lexer),
    word_list_descriptions: Some(WORD_LIST_DESCRIPTIONS),
};

struct Context<'a> {
    native: *mut c_void,
    styler: *mut c_void,
    cursor: &'a mut Cursor,
}

impl Context<'_> {
    fn forward(&mut self) {
        unsafe { notex_json_forward(self.native, self.cursor, -1) };
    }

    fn forward_set(&mut self, state: i32) {
        unsafe { notex_json_forward(self.native, self.cursor, state) };
    }

    fn set(&mut self, state: i32) {
        unsafe { notex_json_state(self.native, state, 1) };
        self.cursor.state = state;
    }

    fn change(&mut self, state: i32) {
        unsafe { notex_json_state(self.native, state, 0) };
        self.cursor.state = state;
    }

    fn flag(&self, flag: i32) -> bool {
        self.cursor.flags & flag != 0
    }

    fn pair(&self, pair: [u8; 2]) -> bool {
        self.cursor.current == i32::from(pair[0]) && self.cursor.next == i32::from(pair[1])
    }

    fn read(&self, start: usize, output: &mut [u8]) {
        unsafe {
            notex_json_read(
                self.styler,
                start,
                output.len(),
                output.as_mut_ptr(),
                0,
                null_mut(),
            )
        };
    }

    fn property_name(&self) -> bool {
        // One hundred bytes to the closing quote, then fifty to the colon.
        let mut bytes = [0; 151];
        self.read(self.cursor.position + 1, &mut bytes);
        let mut escaped = false;
        for (index, &byte) in bytes[..100].iter().enumerate() {
            if escaped {
                escaped = false;
                continue;
            }
            escaped = byte == b'\\';
            if byte == b'"' {
                for pair in bytes[index + 1..].windows(2).take(50) {
                    if pair[0] == b':' {
                        return true;
                    }
                    if !space(i32::from(pair[0])) || line_end(pair[0], pair[1]) {
                        return false;
                    }
                }
                return false;
            }
            if byte == 0 {
                return false;
            }
        }
        false
    }

    fn word(&self, words: *const c_void, allowed: fn(i32) -> bool) -> bool {
        let mut bytes = [0; 51];
        self.read(self.cursor.position, &mut bytes[..50]);
        let end = bytes
            .iter()
            .position(|&byte| !allowed(i32::from(byte)))
            .unwrap_or(50);
        bytes[end] = 0;
        unsafe { notex_json_word(words, bytes.as_ptr().cast()) != 0 }
    }

    fn uri_scheme(&self) -> bool {
        let current = self.cursor.current;
        if !one_of(current, b"hsgfm") {
            return false;
        }
        const SCHEMES: &[&[u8]] = &[
            b"https://",
            b"http://",
            b"ssh://",
            b"git://",
            b"svn://",
            b"ftp://",
            b"mailto:",
        ];
        let mut bytes = [0; 8];
        self.read(self.cursor.position, &mut bytes);
        SCHEMES.iter().any(|scheme| {
            current == i32::from(scheme[0])
                && self.cursor.next == i32::from(scheme[1])
                && bytes.starts_with(scheme)
        })
    }
}

fn one_of(character: i32, bytes: &[u8]) -> bool {
    u8::try_from(character).is_ok_and(|character| bytes.contains(&character))
}

fn alphabetic(character: i32) -> bool {
    u8::try_from(character).is_ok_and(|character| character.is_ascii_alphabetic())
}

fn digit(character: i32) -> bool {
    u8::try_from(character).is_ok_and(|character| character.is_ascii_digit())
}

fn hexadecimal(character: i32) -> bool {
    u8::try_from(character).is_ok_and(|character| character.is_ascii_hexdigit())
}

fn space(character: i32) -> bool {
    matches!(character, 9..=13 | 32)
}

fn operator(character: i32) -> bool {
    one_of(character, b"[{}]:,")
}

fn json_word(character: i32) -> bool {
    alphabetic(character) || one_of(character, b"$_")
}

fn ld_word(character: i32) -> bool {
    alphabetic(character) || one_of(character, b":@")
}

fn uri_character(character: i32) -> bool {
    alphabetic(character) || digit(character) || one_of(character, b"-._~:/?#[]@!$&'()*+,)=")
}

fn line_end(current: u8, next: u8) -> bool {
    current == b'\n' || (current == b'\r' && next != b'\n')
}

fn number_part(context: &Context<'_>) -> bool {
    let Cursor {
        previous,
        current,
        next,
        ..
    } = *context.cursor;
    let exponent = |value| one_of(value, b"eE");
    let sign = |value| one_of(value, b"+-");
    let separator = |value| space(value) || operator(value);
    let number_start =
        digit(current) && (sign(previous) || context.flag(LINE_START) || separator(previous));
    let exponent_part = exponent(current) && digit(previous) && (digit(next) || sign(next));
    let sign_part = sign(current) && (exponent(previous) || separator(previous)) && digit(next);
    let adjacent_digit = digit(current) && digit(previous);
    let after_exponent = digit(current) && exponent(previous);
    let dot_part = current == i32::from(b'.') && digit(previous) && digit(next);
    let after_dot = digit(current) && previous == i32::from(b'.');
    number_start
        || exponent_part
        || sign_part
        || adjacent_digit
        || after_exponent
        || dot_part
        || after_dot
}

fn begin_escape(context: &mut Context<'_>, state: &mut LexerState, highlight: bool) {
    if highlight {
        context.set(ESCAPE);
        if !state.start_escape(context.cursor.next) {
            context.set(ERROR);
        }
    }
    context.forward();
}

#[expect(clippy::too_many_arguments, reason = "The JSON lexer keeps the native adapter's explicit call arguments")]
unsafe fn notex_json_lex(
    native: *mut c_void,
    styler: *mut c_void,
    cursor: &mut Cursor,
    state: &mut LexerState,
    keywords: *const c_void,
    keywords_ld: *const c_void,
    escape_sequences: i32,
    allow_comments: i32,
) {
    let mut context = Context {
        native,
        styler,
        cursor,
    };
    let mut string_style_before = STRING;
    while context.flag(MORE) {
        let current = context.cursor.current;
        match context.cursor.state {
            BLOCK_COMMENT => {
                if context.pair(*b"*/") {
                    context.forward();
                    context.forward_set(DEFAULT);
                }
            }
            LINE_COMMENT | ERROR => {
                if context.flag(MATCH_LINE_END) {
                    context.set(DEFAULT);
                }
            }
            STRING_EOL => {
                if context.flag(LINE_START) {
                    context.set(DEFAULT);
                }
            }
            ESCAPE => {
                state.escape_digits = state.escape_digits.saturating_sub(1);
                if state.escape_digits > 0 {
                    if !hexadecimal(current) {
                        context.set(ERROR);
                    }
                } else if current == i32::from(b'"') {
                    context.set(string_style_before);
                    context.forward_set(DEFAULT);
                } else if current == i32::from(b'\\') {
                    if !state.start_escape(context.cursor.next) {
                        context.set(ERROR);
                    }
                    context.forward();
                } else {
                    context.set(string_style_before);
                    if context.flag(AT_LINE_END) {
                        context.change(STRING_EOL);
                    }
                }
            }
            PROPERTY | STRING => {
                if current == i32::from(b'"') {
                    if state.compact_iri() {
                        context.change(COMPACT_IRI);
                        context.forward_set(DEFAULT);
                        state.reset_iri();
                    } else {
                        context.forward_set(DEFAULT);
                    }
                } else if context.flag(AT_LINE_END) {
                    context.change(STRING_EOL);
                } else if current == i32::from(b'\\') {
                    string_style_before = context.cursor.state;
                    begin_escape(&mut context, state, escape_sequences != 0);
                } else if context.uri_scheme() {
                    string_style_before = context.cursor.state;
                    context.set(URI);
                } else if current == i32::from(b'@') {
                    if context.word(keywords_ld, ld_word) {
                        string_style_before = context.cursor.state;
                        context.set(LD_KEYWORD);
                    }
                } else {
                    state.add_iri_character(current);
                }
            }
            LD_KEYWORD | URI => {
                if (context.cursor.state == LD_KEYWORD && !ld_word(current))
                    || !uri_character(current)
                {
                    context.set(string_style_before);
                }
                if current == i32::from(b'"') {
                    context.forward_set(DEFAULT);
                } else if current == i32::from(b'\\') {
                    begin_escape(&mut context, state, escape_sequences != 0);
                } else if context.flag(AT_LINE_END) {
                    context.change(STRING_EOL);
                }
            }
            OPERATOR | NUMBER => context.set(DEFAULT),
            KEYWORD if !json_word(current) => context.set(DEFAULT),
            _ => {}
        }

        if context.cursor.state == DEFAULT {
            let current = context.cursor.current;
            if current == i32::from(b'"') {
                state.reset_iri();
                context.set(STRING);
                if context.property_name() {
                    context.set(PROPERTY);
                }
            } else if operator(current) {
                context.set(OPERATOR);
            } else if allow_comments != 0 && context.pair(*b"/*") {
                context.set(BLOCK_COMMENT);
                context.forward();
            } else if allow_comments != 0 && context.pair(*b"//") {
                context.set(LINE_COMMENT);
            } else if json_word(current) && context.word(keywords, json_word) {
                context.set(KEYWORD);
            }

            if number_part(&context) {
                context.set(NUMBER);
            } else if context.cursor.state == DEFAULT && !space(context.cursor.current) {
                context.set(ERROR);
            }
        }
        context.forward();
    }
}

unsafe fn notex_json_fold(
    styler: *mut c_void,
    start: usize,
    end: usize,
    compact: i32,
) {
    let mut line = unsafe { notex_json_line(styler, start) };
    let mut current_level = if line > 0 {
        (unsafe { notex_json_level(styler, line - 1) }) >> 16
    } else {
        FOLD_BASE
    };
    let mut next_level = current_level;
    let mut visible = false;
    let mut position = start;
    let mut text = [0; CHUNK + 1];
    let mut styles = [0; CHUNK];
    while position < end {
        let count = (end - position).min(CHUNK);
        unsafe {
            notex_json_read(
                styler,
                position,
                count + 1,
                text.as_mut_ptr(),
                count,
                styles.as_mut_ptr(),
            );
        }
        for (index, &byte) in text[..count].iter().enumerate() {
            if i32::from(styles[index]) == OPERATOR {
                match byte {
                    b'{' | b'[' => next_level = next_level.wrapping_add(1),
                    b'}' | b']' => next_level = next_level.wrapping_sub(1),
                    _ => {}
                }
            }
            if line_end(byte, text[index + 1]) || position + index == end - 1 {
                let mut level = current_level | next_level.wrapping_shl(16);
                if !visible && compact != 0 {
                    level |= FOLD_WHITE;
                } else if next_level > current_level {
                    level |= FOLD_HEADER;
                }
                if level != unsafe { notex_json_level(styler, line) } {
                    unsafe { notex_json_set_level(styler, line, level) };
                }
                line += 1;
                current_level = next_level;
                visible = false;
            }
            visible |= !space(i32::from(byte));
        }
        position += count;
    }
}
