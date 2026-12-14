//! Styling and folding for Lexilla's Windows registry-file lexer.
//! Based on lexilla/lexers/LexRegistry.cxx by nkmathew.
//! See lexilla/License.txt for license terms.

use crate::lexlib::{
    accessor::Accessor,
    document::IDocument,
    lexer::{Lexer as LexerTrait, into_raw},
    module::{Create, LexerModule, valid_range},
    option_set::OptionSet,
    style_context::StyleContext,
};
use std::{
    ffi::{c_char, c_void},
    ptr::null_mut,
};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const VALUE_NAME: i32 = 2;
const STRING: i32 = 3;
const HEX_DIGIT: i32 = 4;
const VALUE_TYPE: i32 = 5;
const ADDED_KEY: i32 = 6;
const DELETED_KEY: i32 = 7;
const ESCAPED: i32 = 8;
const KEY_GUID: i32 = 9;
const STRING_GUID: i32 = 10;
const PARAMETER: i32 = 11;
const OPERATOR: i32 = 12;

const LINE_START: i32 = 1;
const LINE_END: i32 = 2;
const MORE: i32 = 4;
const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
const CHUNK: usize = 4096;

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
// `StyleContext` and `styler` an `Accessor` used as a `LexAccessor`.
fn cursor_of(context: &StyleContext) -> Cursor {
    Cursor {
        position: context.current_pos,
        state: context.state,
        previous: context.ch_prev,
        current: context.ch,
        next: context.ch_next,
        flags: if context.at_line_start { LINE_START } else { 0 }
            | if context.at_line_end { LINE_END } else { 0 }
            | if context.more() { MORE } else { 0 },
    }
}

#[inline]
unsafe fn accessor<'a>(styler: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *styler.cast::<Accessor>() }
}

unsafe fn notex_registry_forward(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = cursor_of(context) };
}

unsafe fn notex_registry_state(context: *mut c_void, style: i32) {
    unsafe { &mut *context.cast::<StyleContext>() }.set_state(style);
}

unsafe fn notex_registry_read(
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

unsafe fn notex_registry_line(styler: *mut c_void, position: usize) -> isize {
    unsafe { accessor(styler) }.get_line(position as isize)
}

unsafe fn notex_registry_level(styler: *mut c_void, line: isize) -> i32 {
    unsafe { accessor(styler) }.level_at(line)
}

unsafe fn notex_registry_set_level(styler: *mut c_void, line: isize, level: i32) {
    unsafe { accessor(styler) }.set_level(line, level);
}

#[derive(Default)]
struct Options {
    compact: bool,
    fold: bool,
}

/// The native `RustRegistry`: a `DefaultLexer` with the registry options.
struct RegistryLexer {
    options: Options,
    properties: OptionSet<Options>,
}

impl RegistryLexer {
    fn new() -> Self {
        let mut properties = OptionSet::new();
        fn compact(options: &mut Options) -> &mut bool {
            &mut options.compact
        }
        fn fold(options: &mut Options) -> &mut bool {
            &mut options.fold
        }
        properties.define_bool("fold.compact", compact, "");
        properties.define_bool("fold", fold, "");
        properties.define_word_list_sets(&[]);
        Self { options: Options::default(), properties }
    }
}

impl LexerTrait for RegistryLexer {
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
    fn lex(&mut self, start: usize, length: isize, init_style: i32, document: *mut IDocument) {
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let size = styler.length() as usize;
        if start <= size && length >= 0 {
            let count = (length as usize).min(size - start);
            let raw: *mut Accessor = &mut styler;
            let mut context = unsafe { StyleContext::new(start, count, init_style, raw) };
            let mut cursor = cursor_of(&context);
            unsafe { notex_registry_lex((&raw mut context).cast(), raw.cast(), &mut cursor) };
            context.complete();
        }
    }
    fn fold(&mut self, start: usize, length: isize, _: i32, document: *mut IDocument) {
        if self.options.fold {
            let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
            if valid_range(start, length, styler.length()) {
                let raw: *mut Accessor = &mut styler;
                unsafe { notex_registry_fold(raw.cast(), start, start + length as usize, i32::from(self.options.compact)) };
            }
        }
    }
    fn get_name(&mut self) -> *const c_char {
        c"registry".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        115 // SCLEX_REGISTRY
    }
}

unsafe extern "C" fn create_registry_lexer() -> *mut c_void {
    into_raw(Box::new(RegistryLexer::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: 115, // SCLEX_REGISTRY
    name: c"registry",
    create: Create::Factory(create_registry_lexer),
    word_list_descriptions: Some(&[]),
};

unsafe extern "C" {
    fn isalpha(character: i32) -> i32;
}

struct Context<'a> {
    native: *mut c_void,
    styler: *mut c_void,
    cursor: &'a mut Cursor,
}

impl Context<'_> {
    fn forward(&mut self) {
        unsafe { notex_registry_forward(self.native, self.cursor, -1) };
    }

    fn forward_set(&mut self, style: i32) {
        unsafe { notex_registry_forward(self.native, self.cursor, style) };
    }

    fn set(&mut self, style: i32) {
        unsafe { notex_registry_state(self.native, style) };
        self.cursor.state = style;
    }

    fn flag(&self, flag: i32) -> bool {
        self.cursor.flags & flag != 0
    }

    fn read(&self, position: usize, bytes: &mut [u8]) {
        unsafe {
            notex_registry_read(
                self.styler,
                position,
                bytes.len(),
                bytes.as_mut_ptr(),
                0,
                null_mut(),
            )
        };
    }

    fn continued_line(&self) -> bool {
        let Some(position) = self.cursor.position.checked_sub(3) else {
            return false;
        };
        let mut byte = [0];
        self.read(position, &mut byte);
        byte[0] == b'\\'
    }

    fn at_value_type(&self) -> bool {
        let mut bytes = [0; 10];
        self.read(self.cursor.position + 1, &mut bytes);
        bytes
            .iter()
            .take_while(|&&byte| byte != 0)
            .any(|&byte| byte == b':')
    }

    fn next_nonwhite_is(&self, position: usize, wanted: u8) -> bool {
        let mut bytes = [0; 101];
        self.read(position + 1, &mut bytes);
        for pair in bytes.windows(2) {
            if pair[0] == wanted {
                return true;
            }
            if !space(pair[0]) || line_end(pair[0], pair[1]) {
                return false;
            }
        }
        false
    }

    fn scan_line(
        &self,
        mut position: usize,
        mut visit: impl FnMut(usize, u8) -> Option<bool>,
    ) -> Option<bool> {
        const SCAN: usize = 256;
        let mut bytes = [0; SCAN + 1];
        loop {
            self.read(position, &mut bytes);
            for (index, pair) in bytes.windows(2).enumerate() {
                if let Some(result) = visit(position + index, pair[0]) {
                    return Some(result);
                }
                if line_end(pair[0], pair[1]) {
                    return None;
                }
            }
            position += SCAN;
        }
    }

    fn at_value_name(&self) -> bool {
        let mut escaped = false;
        self.scan_line(self.cursor.position + 1, |position, byte| {
            if escaped {
                escaped = false;
                return None;
            }
            escaped = byte == b'\\';
            match byte {
                b'"' => Some(self.next_nonwhite_is(position, b'=')),
                0 => Some(false),
                _ => None,
            }
        })
        .unwrap_or(false)
    }

    fn at_key_path_end(&self) -> bool {
        self.scan_line(self.cursor.position + 1, |_, byte| {
            matches!(byte, b']' | 0).then_some(false)
        })
        .unwrap_or(true)
    }

    fn at_guid(&self) -> bool {
        let mut bytes = [0; 37];
        self.read(self.cursor.position + 1, &mut bytes);
        bytes[36] == b'}'
            && bytes[..36]
                .iter()
                .all(|&byte| byte == b'-' || byte.is_ascii_hexdigit())
    }
}

fn alpha(character: i32) -> bool {
    match u8::try_from(character) {
        Ok(byte) if byte.is_ascii() => byte.is_ascii_alphabetic(),
        // Preserve the C runtime's active locale for its single-byte input.
        Ok(_) => unsafe { isalpha(character) != 0 },
        Err(_) => false,
    }
}

fn hex_digit(character: i32) -> bool {
    u8::try_from(character).is_ok_and(|byte| byte.is_ascii_hexdigit())
}

fn is_operator(character: i32) -> bool {
    u8::try_from(character).is_ok_and(|byte| b"-,.=:\\@()".contains(&byte))
}

fn string_state(state: i32) -> bool {
    matches!(state, VALUE_NAME | STRING)
}

fn key_path_state(state: i32) -> bool {
    matches!(state, ADDED_KEY | DELETED_KEY)
}

fn space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}

fn line_end(current: u8, next: u8) -> bool {
    current == b'\n' || (current == b'\r' && next != b'\n')
}

struct Lexer<'a> {
    context: Context<'a>,
    before_guid: i32,
    before_escape: i32,
    highlight: bool,
    after_equal_sign: bool,
}

impl Lexer<'_> {
    fn escape(&mut self) {
        self.before_escape = self.context.cursor.state;
        self.context.set(ESCAPED);
        self.context.forward();
    }

    fn continue_token(&mut self) {
        let context = &mut self.context;
        let Cursor { state, current, .. } = *context.cursor;
        match state {
            COMMENT if context.flag(LINE_END) => context.set(DEFAULT),
            VALUE_NAME | STRING => {
                if current == i32::from(b'"') {
                    context.forward_set(DEFAULT);
                } else if current == i32::from(b'\\') {
                    self.before_escape = state;
                    context.set(ESCAPED);
                    context.forward();
                } else if current == i32::from(b'{') && context.at_guid() {
                    self.before_guid = state;
                    context.set(STRING_GUID);
                }
                if context.cursor.state == STRING
                    && context.cursor.current == i32::from(b'%')
                    && (matches!(context.cursor.next, 48..=57)
                        || context.cursor.next == i32::from(b'*'))
                {
                    context.set(PARAMETER);
                }
            }
            PARAMETER => {
                context.forward_set(STRING);
                if context.cursor.current == i32::from(b'"') {
                    context.forward_set(DEFAULT);
                }
            }
            VALUE_TYPE if current == i32::from(b':') => {
                context.set(DEFAULT);
                self.after_equal_sign = false;
            }
            HEX_DIGIT | OPERATOR => context.set(DEFAULT),
            ADDED_KEY | DELETED_KEY => {
                if current == i32::from(b']') && context.at_key_path_end() {
                    context.forward_set(DEFAULT);
                } else if current == i32::from(b'{') && context.at_guid() {
                    self.before_guid = state;
                    context.set(KEY_GUID);
                }
            }
            ESCAPED => match u8::try_from(current) {
                Ok(b'"') => {
                    context.set(self.before_escape);
                    context.forward_set(DEFAULT);
                }
                Ok(b'\\') => context.forward(),
                _ => {
                    context.set(self.before_escape);
                    self.before_escape = DEFAULT;
                }
            },
            STRING_GUID | KEY_GUID => {
                if current == i32::from(b'}') {
                    context.forward_set(self.before_guid);
                    self.before_guid = DEFAULT;
                }
                let Cursor { state, current, .. } = *context.cursor;
                if (current == i32::from(b'"') && string_state(state))
                    || (current == i32::from(b']')
                        && context.at_key_path_end()
                        && key_path_state(state))
                {
                    context.forward_set(DEFAULT);
                } else if current == i32::from(b'\\') && string_state(state) {
                    self.escape();
                }
            }
            _ => {}
        }
    }

    fn start_token(&mut self) {
        let context = &mut self.context;
        let Cursor {
            position,
            previous,
            current,
            ..
        } = *context.cursor;
        match u8::try_from(current) {
            Ok(b';') => context.set(COMMENT),
            Ok(b'"') => {
                context.set(if context.at_value_name() {
                    VALUE_NAME
                } else {
                    STRING
                });
            }
            Ok(b'[') => {
                context.set(if context.next_nonwhite_is(position, b'-') {
                    DELETED_KEY
                } else {
                    ADDED_KEY
                });
            }
            Ok(b'=') => {
                self.after_equal_sign = true;
                self.highlight = true;
            }
            _ if self.after_equal_sign => {
                if alpha(current) && !alpha(previous) && context.at_value_type() {
                    context.set(VALUE_TYPE);
                }
            }
            _ if hex_digit(current) && self.highlight => context.set(HEX_DIGIT),
            _ => {}
        }
        self.highlight |= current == i32::from(b'@');
        if self.highlight && is_operator(current) {
            context.set(OPERATOR);
        }
    }
}

unsafe fn notex_registry_lex(
    native: *mut c_void,
    styler: *mut c_void,
    cursor: &mut Cursor,
) {
    let mut lexer = Lexer {
        context: Context {
            native,
            styler,
            cursor,
        },
        before_guid: DEFAULT,
        before_escape: DEFAULT,
        highlight: true,
        after_equal_sign: false,
    };
    while lexer.context.flag(MORE) {
        if lexer.context.flag(LINE_START) {
            lexer.highlight = lexer.context.continued_line();
        }
        lexer.continue_token();
        if lexer.context.cursor.state == DEFAULT {
            lexer.start_token();
        }
        lexer.context.forward();
    }
}

fn inherited_level(styler: *mut c_void, line: isize) -> i32 {
    if line <= 0 {
        FOLD_BASE
    } else {
        let previous = unsafe { notex_registry_level(styler, line - 1) };
        if previous & FOLD_HEADER != 0 {
            FOLD_BASE + 1
        } else {
            previous
        }
    }
}

unsafe fn notex_registry_fold(
    styler: *mut c_void,
    start: usize,
    end: usize,
    compact: i32,
) {
    let mut line = unsafe { notex_registry_line(styler, start) };
    let mut visible = false;
    let mut at_key_path = false;
    let mut position = start;
    let mut text = [0; CHUNK + 1];
    let mut styles = [0; CHUNK];
    while position < end {
        let count = (end - position).min(CHUNK);
        unsafe {
            notex_registry_read(
                styler,
                position,
                count + 1,
                text.as_mut_ptr(),
                count,
                styles.as_mut_ptr(),
            );
        }
        for (index, &byte) in text[..count].iter().enumerate() {
            at_key_path |= key_path_state(i32::from(styles[index]));
            if line_end(byte, text[index + 1]) || position + index == end - 1 {
                let mut level = inherited_level(styler, line);
                if !visible && compact != 0 {
                    level |= FOLD_WHITE;
                } else if at_key_path {
                    level = FOLD_BASE | FOLD_HEADER;
                }
                if level != unsafe { notex_registry_level(styler, line) } {
                    unsafe { notex_registry_set_level(styler, line, level) };
                }
                line += 1;
                visible = false;
                at_key_path = false;
            }
            visible |= !space(byte);
        }
        position += count;
    }
    unsafe { notex_registry_set_level(styler, line, inherited_level(styler, line)) };
}
