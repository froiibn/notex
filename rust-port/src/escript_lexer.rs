//! EScript lexer based on the vendored Lexilla implementation.
//! Original copyright 2003 by Patrizio Bekerle. See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const DOC_COMMENT: i32 = 3;
const NUMBER: i32 = 4;
const STRING: i32 = 6;
const OPERATOR: i32 = 7;
const IDENTIFIER: i32 = 8;
const BRACE: i32 = 9;
const WORD3: i32 = 11;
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
// pointers are a `StyleContext`, an `Accessor` and the module's `WordList *` array.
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

unsafe fn notex_escript_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_escript_state(context: *mut c_void, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
}

unsafe fn notex_escript_word(context: *mut c_void, words: *const c_void, case_sensitive: bool) -> i32 {
    let context = unsafe { &*context.cast::<StyleContext>() };
    let mut buffer = [0u8; 100];
    unsafe {
        if case_sensitive {
            context.get_current_into(buffer.as_mut_ptr(), buffer.len());
        } else {
            context.get_current_lowered_into(buffer.as_mut_ptr(), buffer.len());
        }
    }
    // SCE_ESCRIPT_WORD, WORD2, WORD3.
    let words = words.cast::<*const WordList>();
    for (index, style) in [5, 10, WORD3].into_iter().enumerate() {
        if unsafe { &**words.add(index) }.in_list_cstr(&buffer) {
            return style;
        }
    }
    IDENTIFIER
}

unsafe fn notex_escript_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_escript_style_at(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { accessor_of(accessor) }.style_at(position) as i8)
}

unsafe fn notex_escript_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_escript_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_escript_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_')
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
    case_sensitive: bool,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_escript_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_escript_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
        while self.cursor.more {
            let byte = u8::try_from(self.cursor.current).unwrap_or(0);
            let next = u8::try_from(self.cursor.next).unwrap_or(0);
            if byte == b'\\' && matches!(next, b'\n' | b'\r') {
                self.advance(-1);
                if self.cursor.current == 13 && self.cursor.next == 10 {
                    self.advance(-1);
                }
                self.advance(-1);
                continue;
            }
            match self.cursor.state {
                // The original numeric condition terminates at every byte.
                OPERATOR | BRACE | NUMBER => self.set(DEFAULT),
                IDENTIFIER if !word(byte) || byte == b'.' => {
                    let style = unsafe {
                        notex_escript_word(self.context, self.words, self.case_sensitive)
                    };
                    unsafe { notex_escript_state(self.context, style, false) };
                    self.set(DEFAULT);
                }
                COMMENT | DOC_COMMENT if (byte, next) == (b'*', b'/') => {
                    self.advance(-1);
                    self.advance(DEFAULT);
                }
                LINE_COMMENT if self.cursor.line_end => self.set(DEFAULT),
                STRING if byte == b'\\' && matches!(next, b'"' | b'\\') => self.advance(-1),
                STRING if byte == b'"' => self.advance(DEFAULT),
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let byte = u8::try_from(self.cursor.current).unwrap_or(0);
                let next = u8::try_from(self.cursor.next).unwrap_or(0);
                match (byte, next) {
                    (b'0'..=b'9', _) | (b'.', b'0'..=b'9') => self.set(NUMBER),
                    (b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'#', _) => self.set(IDENTIFIER),
                    (b'/', b'*') => {
                        self.set(COMMENT);
                        self.advance(-1);
                    }
                    (b'/', b'/') => self.set(LINE_COMMENT),
                    (b'"', _) => self.set(STRING),
                    (b'{' | b'}', _) => self.set(BRACE),
                    (byte, _) if b"+-*/=<>&|!?:".contains(&byte) => self.set(OPERATOR),
                    _ => {}
                }
            }
            self.advance(-1);
        }
    }
}

fn stream_comment(style: i32) -> bool {
    matches!(style, COMMENT | DOC_COMMENT | LINE_COMMENT)
}

fn fold_keyword(token: &[u8], previous: &[u8]) -> i32 {
    if previous == b"end" {
        return 0;
    }
    if token == b"elseif" || (previous == b"else" && token == b"if") {
        return -1;
    }
    match token {
        b"for" | b"foreach" | b"program" | b"function" | b"while" | b"case" | b"if" => 1,
        b"endfor" | b"endforeach" | b"endprogram" | b"endfunction" | b"endwhile" | b"endcase"
        | b"endif" => -1,
        _ => 0,
    }
}

/// # Safety
/// The native cursor, accessor and word lists remain live during styling.
unsafe fn notex_escript_lex(
    context: *mut c_void,
    cursor: *mut Cursor,
    words: *const c_void,
    case_sensitive: bool,
) {
    Lexer {
        context,
        cursor: unsafe { &mut *cursor },
        words,
        case_sensitive,
    }
    .lex();
}

/// # Safety
/// The accessor remains live during the folding pass.
unsafe fn notex_escript_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    initial_style: i32,
    compact: bool,
) {
    let byte_at = |position| unsafe { notex_escript_byte(accessor, position) };
    let style_at = |position| unsafe { notex_escript_style_at(accessor, position) };
    let mut line = unsafe { notex_escript_line(accessor, start) };
    let mut previous_level = unsafe { notex_escript_level(accessor, line) } & FOLD_MASK;
    let mut level = previous_level;
    let mut previous_style = initial_style;
    let mut visible = false;
    let mut word_start = 0;
    let mut previous_word = [0; 31];
    let mut previous_word_len = 0;
    for position in start..end {
        let byte = byte_at(position);
        let next = byte_at(position + 1);
        let style = style_at(position);
        let line_end = byte == b'\n' || (byte == b'\r' && next != b'\n');
        if stream_comment(style) {
            if !stream_comment(previous_style) {
                level += 1;
            } else if !line_end && !stream_comment(style_at(position + 1)) {
                level -= 1;
            }
        }
        if style == LINE_COMMENT && (byte, next) == (b'/', b'/') {
            match byte_at(position + 2) {
                b'{' => level += 1,
                b'}' => level -= 1,
                _ => {}
            }
        }
        if style == WORD3 {
            if previous_style == DEFAULT {
                word_start = position;
            }
            if word(byte) && !word(next) {
                let mut token = [0; 31];
                let length = (position - word_start + 1).clamp(0, 31) as usize;
                for (offset, slot) in token[..length].iter_mut().enumerate() {
                    *slot = byte_at(word_start + offset as isize).to_ascii_lowercase();
                }
                let length = token[..length]
                    .iter()
                    .position(|&byte| byte == 0)
                    .unwrap_or(length);
                level += fold_keyword(&token[..length], &previous_word[..previous_word_len]);
                previous_word = token;
                previous_word_len = length;
            }
        }
        if line_end {
            let mut stored = previous_level;
            if visible && level > previous_level {
                stored |= FOLD_HEADER;
            } else if !visible && compact {
                stored |= FOLD_WHITE;
            }
            if stored != unsafe { notex_escript_level(accessor, line) } {
                unsafe { notex_escript_set_level(accessor, line, stored) };
            }
            line += 1;
            previous_level = level;
            visible = false;
            previous_word_len = 0;
        }
        visible |= !matches!(byte, 9..=13 | b' ');
        previous_style = style;
    }
    let flags = unsafe { notex_escript_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_escript_set_level(accessor, line, previous_level | flags) };
}

fn lex_escript(start: usize, length: isize, style: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let pointer: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, style, pointer) };
    let mut cursor = snapshot(&context);
    let case_sensitive = unsafe { &*pointer }.get_property_int(b"escript.case.sensitive", 0) != 0;
    unsafe {
        notex_escript_lex((&raw mut context).cast(), &mut cursor, words_pointer(words), case_sensitive)
    };
    context.complete();
}

fn fold_escript(start: usize, length: isize, style: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_escript_fold(accessor.cast(), first, first + length, style, compact) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 41, // SCLEX_ESCRIPT
    name: c"escript",
    create: Create::Functions {
        lexer: lex_escript,
        folder: Some(fold_escript),
        classes: &[],
    },
    word_list_descriptions: Some(&[
        c"Primary keywords and identifiers",
        c"Intrinsic functions",
        c"Extended and user defined functions",
    ]),
};
