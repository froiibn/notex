//! APDL lexer based on the vendored Lexilla implementation.
//! Original author Hadar Raz. Copyright 1998–2003 Neil Hodgson.
//! Fold implementation by Sergio Lucato. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_BLOCK: i32 = 2;
const NUMBER: i32 = 3;
const STRING: i32 = 4;
const OPERATOR: i32 = 5;
const WORD: i32 = 6;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    next: i32,
    state: i32,
    line_end: bool,
    more: bool,
    previous: i32,
}

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a `StyleContext`, an `Accessor` and the module's `WordList *` array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
        next: context.ch_next,
        state: context.state,
        line_end: context.at_line_end,
        more: context.more(),
        previous: context.ch_prev,
    }
}

unsafe fn accessor_of<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_apdl_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_apdl_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_apdl_word(context: *mut c_void, words: *const c_void) -> i32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut buffer = [0u8; 100];
    unsafe { context.get_current_lowered_into(buffer.as_mut_ptr(), buffer.len()) };
    // SCE_APDL_PROCESSOR, COMMAND, SLASHCOMMAND, STARCOMMAND, ARGUMENT, FUNCTION.
    const STYLES: [i32; 6] = [7, 8, 9, 10, 11, 12];
    let words = words.cast::<*const WordList>();
    for index in [0, 2, 3, 1, 4, 5] {
        if unsafe { &**words.add(index) }.in_list_cstr(&buffer) {
            return STYLES[index];
        }
    }
    WORD
}

unsafe fn notex_apdl_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_apdl_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_apdl_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_apdl_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn operator(ch: i32) -> bool {
    b"*/-+()=^[]<&>,|~$:%".contains(&(ch as u8))
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_apdl_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn change(&mut self, style: i32) {
        unsafe { notex_apdl_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_apdl_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
        let mut quote = 0;
        while self.cursor.more {
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let previous = u8::try_from(self.cursor.previous).unwrap_or(0);
            match self.cursor.state {
                NUMBER => {
                    if !(byte.is_ascii_digit()
                        || matches!(byte, b'.' | b'e' | b'E')
                        || (matches!(byte, b'+' | b'-') && matches!(previous, b'e' | b'E')))
                    {
                        self.set(DEFAULT);
                    }
                }
                COMMENT if self.cursor.line_end => self.set(DEFAULT),
                COMMENT_BLOCK if self.cursor.line_end => {
                    if byte == b'\r' {
                        self.advance(-1);
                    }
                    self.advance(DEFAULT);
                }
                STRING => {
                    if self.cursor.line_end {
                        self.set(DEFAULT);
                    } else if byte == quote {
                        self.advance(DEFAULT);
                    }
                }
                WORD if !word(byte) => {
                    let style = unsafe { notex_apdl_word(self.context, self.words) };
                    if style != WORD {
                        self.change(style);
                    }
                    self.set(DEFAULT);
                }
                OPERATOR if !operator(self.cursor.current) => self.set(DEFAULT),
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                let previous = u8::try_from(self.cursor.previous).unwrap_or(0);
                match (byte, next) {
                    (b'!', b'!') => self.set(COMMENT_BLOCK),
                    (b'!', _) => self.set(COMMENT),
                    (b'0'..=b'9', _) | (b'.', b'0'..=b'9') => self.set(NUMBER),
                    (b'\'' | b'"', _) => {
                        self.set(STRING);
                        quote = byte;
                    }
                    _ if word(byte)
                        || matches!(byte, b'*' | b'/') && !previous.is_ascii_graphic() =>
                    {
                        self.set(WORD);
                    }
                    _ if operator(self.cursor.current) => self.set(OPERATOR),
                    _ => {}
                }
            }
            self.advance(-1);
        }
    }
}

unsafe fn notex_apdl_lex(
    context: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
) {
    Lexer {
        context,
        cursor: unsafe { &mut *cursor },
        words,
    }
    .lex();
}

fn fold_identifier(byte: u8) -> bool {
    word(byte) || matches!(byte, b'*' | b'/')
}

fn fold_space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | b'\r' | b' ')
}

unsafe fn notex_apdl_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    compact: bool,
) {
    let mut line = unsafe { notex_apdl_line(accessor, start) };
    let mut level = unsafe { notex_apdl_level(accessor, line) };
    let mut direction = 0;
    let mut done = false;
    let mut token = [0; 255];
    let mut length = 0;
    for position in start..end {
        let byte = unsafe { notex_apdl_byte(accessor, position) };
        if !done && direction == 0 {
            if length > 0 {
                if fold_identifier(byte) {
                    if length < token.len() {
                        token[length] = byte.to_ascii_lowercase();
                        length += 1;
                    }
                } else {
                    direction = match &token[..length] {
                        b"*if" | b"*do" | b"*dowhile" => {
                            level |= FOLD_HEADER;
                            1
                        }
                        b"*endif" | b"*enddo" => -1,
                        _ => 0,
                    };
                    if direction == 0 {
                        if fold_space(byte) && fold_identifier(token[length - 1]) {
                            if length < token.len() {
                                token[length] = b' ';
                                length += 1;
                            }
                        } else {
                            done = true;
                        }
                    }
                }
            } else if !fold_space(byte) {
                if fold_identifier(byte) {
                    token[0] = byte.to_ascii_lowercase();
                    length = 1;
                } else {
                    done = true;
                }
            }
        }
        if byte == b'\n' {
            if !done && length == 0 && compact {
                level |= FOLD_WHITE;
            }
            if level != unsafe { notex_apdl_level(accessor, line) } {
                unsafe { notex_apdl_set_level(accessor, line, level) };
            }
            level = (level + direction) & !(FOLD_HEADER | FOLD_WHITE);
            line += 1;
            length = 0;
            direction = 0;
            done = false;
        }
    }
}

fn lex_apdl(start: usize, length: isize, _: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let accessor: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, DEFAULT, accessor) };
    let mut cursor = snapshot(&context);
    unsafe { notex_apdl_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_apdl(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_apdl_fold(accessor.cast(), first, first + length, compact) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 61, // SCLEX_APDL
    name: c"apdl",
    create: Create::Functions {
        lexer: lex_apdl,
        folder: Some(fold_apdl),
        classes: &[],
    },
    word_list_descriptions: Some(&[
        c"processors",
        c"commands",
        c"slashommands",
        c"starcommands",
        c"arguments",
        c"functions",
    ]),
};
