//! Styling and folding for Lexilla's TOML lexer.
//! Based on lexilla/lexers/LexTOML.cxx by Zufu Liu and Jiri Techet.
//! See lexilla/License.txt for license terms.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const IDENTIFIER: i32 = 2;
const KEYWORD: i32 = 3;
const NUMBER: i32 = 4;
const TABLE: i32 = 5;
const KEY: i32 = 6;
const ERROR: i32 = 7;
const OPERATOR: i32 = 8;
const STRING_SQ: i32 = 9;
const STRING_DQ: i32 = 10;
const TRIPLE_SQ: i32 = 11;
const TRIPLE_DQ: i32 = 12;
const ESCAPE: i32 = 13;
const DATETIME: i32 = 14;
const STRING_EOL: i32 = 15;

const LINE_START: i32 = 1;
const LINE_END: i32 = 2;
const MORE: i32 = 4;

const FOLD_BASE: i32 = 0x400;
const FOLD_NUMBER: i32 = 0xfff;
const FOLD_HEADER: i32 = 0x2000;
const LINE_NONE: i32 = 0;
const LINE_TABLE: i32 = 1;
const LINE_COMMENT: i32 = 2;

#[repr(C)]
struct Cursor {
    position: usize,
    line: isize,
    next_line_start: usize,
    state: i32,
    previous: i32,
    current: i32,
    next: i32,
    flags: i32,
}

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a `StyleContext`, an `Accessor` and a `WordList`.
fn cursor_of(context: &StyleContext) -> Cursor {
    Cursor {
        position: context.current_pos,
        line: context.current_line,
        next_line_start: context.line_start_next as usize,
        state: context.state,
        previous: context.ch_prev,
        current: context.ch,
        next: context.ch_next,
        flags: i32::from(context.at_line_start)
            | if context.at_line_end { LINE_END } else { 0 }
            | if context.more() { MORE } else { 0 },
    }
}

unsafe fn notex_toml_forward(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = cursor_of(context) };
}

unsafe fn notex_toml_state(context: *mut c_void, style: i32, paint: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint != 0 {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_toml_read(styler: *mut c_void, start: usize, count: usize, text: *mut u8) {
    let styler = unsafe { &*styler.cast::<Accessor>() };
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
}

unsafe fn notex_toml_keyword(context: *mut c_void, keywords: *const c_void) -> i32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut word = [0u8; 8];
    unsafe { context.get_current_lowered_into(word.as_mut_ptr(), word.len()) };
    i32::from(unsafe { &*keywords.cast::<WordList>() }.in_list_cstr(&word))
}

unsafe fn notex_toml_line(styler: *mut c_void, position: isize) -> isize {
    unsafe { &*styler.cast::<Accessor>() }.get_line(position)
}

unsafe fn notex_toml_line_state(styler: *mut c_void, line: isize) -> i32 {
    unsafe { &*styler.cast::<Accessor>() }.get_line_state(line)
}

unsafe fn notex_toml_set_line_state(styler: *mut c_void, line: isize, state: i32) {
    unsafe { &mut *styler.cast::<Accessor>() }.set_line_state(line, state);
}

unsafe fn notex_toml_level(styler: *mut c_void, line: isize) -> i32 {
    unsafe { &*styler.cast::<Accessor>() }.level_at(line)
}

unsafe fn notex_toml_set_level(styler: *mut c_void, line: isize, level: i32) {
    unsafe { &mut *styler.cast::<Accessor>() }.set_level(line, level);
}

fn lex_toml(start: usize, length: isize, style: i32, keywords: Keywords, styler: &mut Accessor) {
    if valid_range(start, length, styler.length()) {
        let styler: *mut Accessor = styler;
        let style = if style == STRING_EOL { DEFAULT } else { style };
        let mut context = unsafe { StyleContext::new(start, length as usize, style, styler) };
        let mut cursor = cursor_of(&context);
        let keywords: *const WordList = keywords[0];
        unsafe {
            notex_toml_lex(
                (&raw mut context).cast(),
                styler.cast(),
                &mut cursor,
                keywords.cast(),
            )
        };
        context.complete();
    }
}

fn fold_toml(start: usize, length: isize, _: i32, _: Keywords, styler: &mut Accessor) {
    if valid_range(start, length, styler.length()) {
        let document_end = styler.length();
        let styler: *mut Accessor = styler;
        unsafe {
            notex_toml_fold(
                styler.cast(),
                start as isize,
                start as isize + length,
                document_end,
            )
        };
    }
}

pub static MODULE: LexerModule = LexerModule {
    language: 136, // SCLEX_TOML
    name: c"toml",
    create: Create::Functions {
        lexer: lex_toml,
        folder: Some(fold_toml),
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Keywords"]),
};

struct Context<'a> {
    native: *mut c_void,
    styler: *mut c_void,
    cursor: &'a mut Cursor,
}

impl Context<'_> {
    fn forward(&mut self) {
        unsafe { notex_toml_forward(self.native, self.cursor, -1) };
    }

    fn forward_set(&mut self, style: i32) {
        unsafe { notex_toml_forward(self.native, self.cursor, style) };
    }

    fn set(&mut self, style: i32) {
        unsafe { notex_toml_state(self.native, style, 1) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_toml_state(self.native, style, 0) };
        self.cursor.state = style;
    }

    fn flag(&self, flag: i32) -> bool {
        self.cursor.flags & flag != 0
    }

    fn read(&self, offset: usize, bytes: &mut [u8]) {
        let start = self.cursor.position.saturating_add(offset);
        unsafe { notex_toml_read(self.styler, start, bytes.len(), bytes.as_mut_ptr()) };
    }

    fn triple_quote(&self, quote: i32) -> bool {
        if self.cursor.current != quote || self.cursor.next != quote {
            return false;
        }
        let mut third = [0];
        self.read(2, &mut third);
        i32::from(third[0]) == quote
    }

    fn next_nonwhite(&self) -> i32 {
        let Cursor {
            current,
            position,
            next_line_start,
            next,
            ..
        } = *self.cursor;
        if !space(current) {
            return current;
        }
        if position + 1 == next_line_start {
            return 0;
        }
        if !space(next) {
            return next;
        }
        // The original bounds its relative scan by the absolute next line start.
        let mut offset = 2;
        let mut bytes = [0; 256];
        while offset < next_line_start {
            let count = (next_line_start - offset).min(bytes.len());
            self.read(offset, &mut bytes[..count]);
            if let Some(&byte) = bytes[..count].iter().find(|&&byte| !space(i32::from(byte))) {
                return i32::from(byte);
            }
            offset += count;
        }
        0
    }
}

fn one_of(character: i32, bytes: &[u8]) -> bool {
    u8::try_from(character).is_ok_and(|character| bytes.contains(&character))
}

fn digit(character: i32) -> bool {
    matches!(character, 48..=57)
}

fn identifier(character: i32) -> bool {
    u8::try_from(character)
        .is_ok_and(|character| character.is_ascii_alphanumeric() || character == b'_')
}

fn unquoted_key(character: i32) -> bool {
    identifier(character) || character == i32::from(b'-')
}

fn space(character: i32) -> bool {
    matches!(character, 9..=13 | 32)
}

fn decimal(previous: i32, current: i32, next: i32) -> bool {
    identifier(current)
        || (one_of(current, b"+-") && one_of(previous, b"eE"))
        || (current == i32::from(b'.') && next != i32::from(b'.'))
}

fn datetime(current: i32, next: i32) -> bool {
    (one_of(current, b"+-:.") && digit(next))
        || (current == i32::from(b' ') && (one_of(next, b"+-") || digit(next)))
}

fn triple(state: i32) -> bool {
    matches!(state, TRIPLE_SQ | TRIPLE_DQ)
}

fn double_quoted(state: i32) -> bool {
    matches!(state, STRING_DQ | TRIPLE_DQ)
}

#[derive(Default)]
struct EscapeSequence {
    outer_state: i32,
    digits_left: i32,
}

impl EscapeSequence {
    fn start(&mut self, style: i32, next: i32) -> bool {
        if one_of(next, b"\r\n") {
            return false;
        }
        self.outer_state = style;
        self.digits_left = match u8::try_from(next) {
            Ok(b'x') => 3,
            Ok(b'u') => 5,
            Ok(b'U') => 9,
            _ => 1,
        };
        true
    }

    fn ended(&mut self, current: i32) -> bool {
        self.digits_left = self.digits_left.saturating_sub(1);
        self.digits_left <= 0 || !u8::try_from(current).is_ok_and(|byte| byte.is_ascii_hexdigit())
    }
}

#[derive(PartialEq, Eq)]
enum KeyState {
    Unquoted,
    Literal,
    Quoted,
    End,
}

struct Lexer<'a> {
    context: Context<'a>,
    keywords: *const c_void,
    visible: bool,
    previous_nonwhite: i32,
    table_level: i32,
    braces: i32,
    line_type: i32,
    key_state: KeyState,
    escape: EscapeSequence,
}

impl Lexer<'_> {
    fn finish_word(&mut self) -> bool {
        if self.braces != 0 && one_of(self.context.next_nonwhite(), b"=.-") {
            self.context.change(KEY);
            self.key_state = KeyState::Unquoted;
            return true;
        }
        if self.context.cursor.state == IDENTIFIER
            && unsafe { notex_toml_keyword(self.context.native, self.keywords) } != 0
        {
            self.context.change(KEYWORD);
        }
        self.context.set(DEFAULT);
        false
    }

    fn key(&mut self) -> bool {
        let context = &mut self.context;
        if context.flag(LINE_START) {
            context.set(DEFAULT);
            return false;
        }
        let current = context.cursor.current;
        match self.key_state {
            KeyState::Literal if current == i32::from(b'\'') => {
                self.key_state = KeyState::Unquoted;
                context.forward();
            }
            KeyState::Quoted if current == i32::from(b'\\') => context.forward(),
            KeyState::Quoted if current == i32::from(b'"') => {
                self.key_state = KeyState::Unquoted;
                context.forward();
            }
            _ => {}
        }
        if self.key_state != KeyState::Unquoted {
            return false;
        }
        let current = context.cursor.current;
        let style = context.cursor.state;
        match u8::try_from(current) {
            Ok(b'\'') => self.key_state = KeyState::Literal,
            Ok(b'"') => self.key_state = KeyState::Quoted,
            Ok(b'.') if style == TABLE => self.table_level = self.table_level.wrapping_add(1),
            Ok(b'.') => {
                self.previous_nonwhite = current;
                context.set(OPERATOR);
                context.forward_set(KEY);
                return true;
            }
            Ok(b']') if style == TABLE => {
                self.key_state = KeyState::End;
                context.forward();
                if context.cursor.current == i32::from(b']') {
                    context.forward();
                }
                if context.next_nonwhite() == i32::from(b'#') {
                    context.set(DEFAULT);
                }
            }
            _ if style == KEY && !unquoted_key(current) => {
                let next = context.next_nonwhite();
                if next == i32::from(b'=')
                    || (next != i32::from(b'.') && self.previous_nonwhite != i32::from(b'.'))
                {
                    self.key_state = KeyState::End;
                    context.set(DEFAULT);
                }
            }
            _ => {}
        }
        false
    }

    fn string(&mut self) -> bool {
        let context = &mut self.context;
        let style = context.cursor.state;
        let current = context.cursor.current;
        if context.flag(LINE_START) && !triple(style) {
            context.set(DEFAULT);
        } else if context.flag(LINE_END) && !triple(style) {
            context.change(STRING_EOL);
        } else if current == i32::from(b'\\') && double_quoted(style) {
            if self.escape.start(style, context.cursor.next) {
                context.set(ESCAPE);
                context.forward();
            }
        } else {
            let quote = i32::from(if double_quoted(style) { b'"' } else { b'\'' });
            if current == quote && (!triple(style) || context.triple_quote(quote)) {
                // A partial range can stop inside the run of closing quotes.
                // The native cursor stops advancing once it reaches that limit.
                while context.flag(MORE) && context.cursor.current == context.cursor.next {
                    context.forward();
                }
                context.forward();
                if !triple(style) {
                    return self.finish_word();
                }
                context.set(DEFAULT);
            }
        }
        false
    }

    fn continue_token(&mut self) -> bool {
        let context = &mut self.context;
        let Cursor {
            state,
            previous,
            current,
            next,
            ..
        } = *context.cursor;
        match state {
            OPERATOR => context.set(DEFAULT),
            NUMBER if !decimal(previous, current, next) => {
                if datetime(current, next) {
                    context.change(DATETIME);
                } else {
                    return self.finish_word();
                }
            }
            DATETIME if !identifier(current) && !datetime(current, next) => {
                return self.finish_word();
            }
            IDENTIFIER if !identifier(current) => return self.finish_word(),
            TABLE | KEY => return self.key(),
            STRING_SQ | STRING_DQ | TRIPLE_SQ | TRIPLE_DQ => return self.string(),
            ESCAPE if self.escape.ended(current) => {
                context.set(self.escape.outer_state);
                return true;
            }
            STRING_EOL | ERROR | COMMENT if context.flag(LINE_START) => context.set(DEFAULT),
            ERROR if current == i32::from(b'#') => context.set(COMMENT),
            _ => {}
        }
        false
    }

    fn start_token(&mut self) {
        let context = &mut self.context;
        let current = context.cursor.current;
        if current == i32::from(b'#') {
            context.set(COMMENT);
            if !self.visible {
                self.line_type = LINE_COMMENT;
            }
        } else if !self.visible && self.braces == 0 {
            match u8::try_from(current) {
                Ok(b'[') => {
                    self.table_level = 0;
                    context.set(TABLE);
                    if context.cursor.next == i32::from(b'[') {
                        context.forward();
                    }
                    self.key_state = KeyState::Unquoted;
                    self.line_type = LINE_TABLE;
                }
                Ok(b'\'') => {
                    self.key_state = KeyState::Literal;
                    context.set(KEY);
                }
                Ok(b'"') => {
                    self.key_state = KeyState::Quoted;
                    context.set(KEY);
                }
                _ if unquoted_key(current) => {
                    self.key_state = KeyState::Unquoted;
                    context.set(KEY);
                }
                _ if !space(current) => context.set(ERROR),
                _ => {}
            }
        } else if one_of(current, b"'\"") {
            let (single, multi) = if current == i32::from(b'\'') {
                (STRING_SQ, TRIPLE_SQ)
            } else {
                (STRING_DQ, TRIPLE_DQ)
            };
            if context.triple_quote(current) {
                context.set(multi);
                context.forward();
                context.forward();
            } else {
                context.set(single);
            }
        } else if digit(current) {
            context.set(NUMBER);
        } else if matches!(current, 97..=122) {
            context.set(IDENTIFIER);
        } else if one_of(current, b"[]{},=.+-") {
            context.set(OPERATOR);
            if one_of(current, b"[{") {
                self.braces = self.braces.wrapping_add(1);
            } else if one_of(current, b"]}") && self.braces > 0 {
                self.braces -= 1;
            }
        } else if self.braces != 0 && unquoted_key(current) {
            self.key_state = KeyState::Unquoted;
            context.set(KEY);
        }
    }

    fn end_line(&mut self) {
        let context = &self.context;
        let state = (self.table_level << 2) | (self.braces << 10) | self.line_type;
        unsafe { notex_toml_set_line_state(context.styler, context.cursor.line, state) };
        self.line_type = LINE_NONE;
        self.visible = false;
        self.previous_nonwhite = 0;
        self.table_level = 0;
        self.key_state = KeyState::Unquoted;
    }
}

unsafe fn notex_toml_lex(
    native: *mut c_void,
    styler: *mut c_void,
    cursor: &mut Cursor,
    keywords: *const c_void,
) {
    let braces = if cursor.line > 0 {
        ((unsafe { notex_toml_line_state(styler, cursor.line - 1) }) >> 10) & 0xff
    } else {
        0
    };
    let mut lexer = Lexer {
        context: Context {
            native,
            styler,
            cursor,
        },
        keywords,
        visible: false,
        previous_nonwhite: 0,
        table_level: 0,
        braces,
        line_type: LINE_NONE,
        key_state: KeyState::Unquoted,
        escape: EscapeSequence::default(),
    };
    while lexer.context.flag(MORE) {
        if lexer.continue_token() {
            continue;
        }
        if lexer.context.cursor.state == DEFAULT {
            lexer.start_token();
        }
        if !space(lexer.context.cursor.current) {
            lexer.previous_nonwhite = lexer.context.cursor.current;
            lexer.visible = true;
        }
        if lexer.context.flag(LINE_END) {
            lexer.end_line();
        }
        lexer.context.forward();
    }
}

unsafe fn notex_toml_fold(
    styler: *mut c_void,
    start: isize,
    end: isize,
    document_end: isize,
) {
    let last = unsafe { notex_toml_line(styler, if end == document_end { end } else { end - 1 }) };
    let first = unsafe { notex_toml_line(styler, start) };
    let line_state = |line| unsafe { notex_toml_line_state(styler, line) };
    let mut previous_level = FOLD_BASE;
    let mut previous_type = LINE_NONE;
    let mut previous_two_type = LINE_NONE;
    if first > 0 {
        previous_level = unsafe { notex_toml_level(styler, first - 1) };
        previous_type = line_state(first - 1) & 3;
        if first >= 2 {
            previous_two_type = line_state(first - 2) & 3;
        }
    }

    let mut comment_head = previous_type == LINE_COMMENT && previous_level & FOLD_HEADER != 0;
    for line in first..=last {
        let state = line_state(line);
        let line_type = state & 3;
        let next_level = if line_type == LINE_COMMENT {
            let level = if previous_level & FOLD_HEADER != 0 {
                (previous_level & FOLD_NUMBER) + 1
            } else {
                previous_level
            };
            comment_head = previous_type != LINE_COMMENT;
            level | if comment_head { FOLD_HEADER } else { 0 }
        } else {
            let level = if line_type == LINE_TABLE {
                let level = FOLD_BASE + ((state >> 2) & 0xff);
                if previous_type == LINE_COMMENT && previous_level <= level {
                    comment_head = true;
                    previous_level = level - 1;
                } else if previous_type == LINE_TABLE && previous_level & FOLD_NUMBER >= level {
                    comment_head = true;
                }
                level | FOLD_HEADER
            } else if comment_head {
                previous_level & FOLD_NUMBER
            } else if previous_level & FOLD_HEADER != 0 {
                (previous_level & FOLD_NUMBER) + 1
            } else if previous_type == LINE_COMMENT && previous_two_type == LINE_COMMENT {
                previous_level - 1
            } else {
                previous_level
            };

            if comment_head {
                comment_head = false;
                unsafe { notex_toml_set_level(styler, line - 1, previous_level & FOLD_NUMBER) };
            }
            level
        };
        unsafe { notex_toml_set_level(styler, line, next_level) };
        previous_level = next_level;
        previous_two_type = previous_type;
        previous_type = line_type;
    }
}
