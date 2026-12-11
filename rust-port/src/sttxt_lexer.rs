//! Structured Text styling based on Pavel Bulochkin's vendored Lexilla lexer.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor as Styler,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const KEYWORD: i32 = 3;
const NUMBER: i32 = 7;
const HEX_NUMBER: i32 = 8;
const PRAGMA: i32 = 9;
const OPERATOR: i32 = 10;
const CHARACTER: i32 = 11;
const STRING_SINGLE: i32 = 12;
const STRING_DOUBLE: i32 = 13;
const STRING_EOL: i32 = 14;
const IDENTIFIER: i32 = 15;
const DATE_TIME: i32 = 16;
const WORD_STYLES: [i32; 6] = [KEYWORD, 4, 5, 6, 17, 18];
const FOLD_BASE: i32 = 0x0400;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    current: i32,
    previous: i32,
    next: i32,
    state: i32,
    line_start: bool,
    line_end: bool,
    more: bool,
}

// The native adapter's callbacks, now over the Rust lexer runtime. The opaque
// pointers are a `StyleContext`, an `Accessor` and the module's `WordList *` array.
fn snapshot(context: &StyleContext) -> Cursor {
    Cursor {
        current: context.ch,
        previous: context.ch_prev,
        next: context.ch_next,
        state: context.state,
        line_start: context.at_line_start,
        line_end: context.at_line_end,
        more: context.more(),
    }
}

unsafe fn accessor_of<'a>(accessor: *mut c_void) -> &'a mut Styler {
    unsafe { &mut *accessor.cast::<Styler>() }
}

unsafe fn notex_sttxt_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_sttxt_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_sttxt_token(context: *mut c_void, buffer: *mut u8, length: usize) {
    unsafe { (*context.cast::<StyleContext>()).get_current_lowered_into(buffer, length) };
}

unsafe fn notex_sttxt_word(words: *const c_void, index: usize, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &**words.cast::<*const WordList>().add(index) }.in_list_cstr(token)
}

unsafe fn notex_sttxt_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_sttxt_style(accessor: *mut c_void, position: isize) -> i32 {
    // `StyleAt` returns a `char`.
    i32::from(unsafe { accessor_of(accessor) }.style_at(position) as i8)
}

unsafe fn notex_sttxt_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_sttxt_line_start(accessor: *mut c_void, line: isize) -> isize {
    unsafe { accessor_of(accessor) }.line_start(line)
}

unsafe fn notex_sttxt_level(accessor: *mut c_void, line: isize) -> i32 {
    unsafe { accessor_of(accessor) }.level_at(line)
}

unsafe fn notex_sttxt_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

fn is(value: i32, byte: u8) -> bool {
    value == i32::from(byte)
}

fn word(value: i32, digits: bool) -> bool {
    value >= 0x80
        || u8::try_from(value).is_ok_and(|byte| {
            byte.is_ascii_alphabetic() || byte == b'_' || digits && byte.is_ascii_digit()
        })
}

fn contains(value: i32, predicate: impl FnOnce(u8) -> bool) -> bool {
    u8::try_from(value).is_ok_and(predicate)
}

struct Lexer {
    context: *mut c_void,
    words: *const c_void,
}

impl Lexer {
    fn paint(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_sttxt_state(self.context, cursor, style, true) };
    }

    fn change(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_sttxt_state(self.context, cursor, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_sttxt_advance(self.context, cursor, style) };
    }

    fn classify(&self, cursor: &mut Cursor) {
        let mut token = [0; 256];
        unsafe { notex_sttxt_token(self.context, token.as_mut_ptr(), token.len()) };
        for (index, style) in WORD_STYLES.into_iter().enumerate() {
            if unsafe { notex_sttxt_word(self.words, index, token.as_ptr()) } {
                self.change(cursor, style);
                break;
            }
        }
        self.paint(cursor, DEFAULT);
    }

    fn step(&self, cursor: &mut Cursor) {
        if cursor.line_start && cursor.state != COMMENT {
            self.paint(cursor, DEFAULT);
        }
        let current = cursor.current;
        let hex = contains(current, |byte| byte.is_ascii_hexdigit() || byte == b'_');
        let date = contains(current, |byte| {
            byte.is_ascii_digit() || b"_.-:dmshDMSH".contains(&byte)
        });
        match cursor.state {
            NUMBER
                if !contains(current, |byte| {
                    byte.is_ascii_digit() || b"_.eE".contains(&byte)
                }) =>
            {
                self.paint(cursor, DEFAULT);
            }
            HEX_NUMBER if hex => return,
            HEX_NUMBER if date => self.change(cursor, DATE_TIME),
            DATE_TIME if date => return,
            HEX_NUMBER | DATE_TIME if word(current, true) => self.change(cursor, DEFAULT),
            HEX_NUMBER | DATE_TIME | OPERATOR => self.paint(cursor, DEFAULT),
            PRAGMA if is(current, b'}') => self.advance(cursor, DEFAULT),
            COMMENT if is(current, b'*') && is(cursor.next, b')') => {
                self.advance(cursor, -1);
                self.advance(cursor, DEFAULT);
            }
            STRING_SINGLE | STRING_DOUBLE => {
                let quote = if cursor.state == STRING_SINGLE {
                    b'\''
                } else {
                    b'"'
                };
                if cursor.line_end {
                    self.paint(cursor, STRING_EOL);
                } else if is(current, quote) && !is(cursor.previous, b'$') {
                    self.advance(cursor, DEFAULT);
                }
            }
            CHARACTER => self.paint(
                cursor,
                if hex {
                    HEX_NUMBER
                } else if date {
                    DATE_TIME
                } else {
                    DEFAULT
                },
            ),
            IDENTIFIER if !word(current, true) => self.classify(cursor),
            _ => {}
        }
        if cursor.state != DEFAULT {
            return;
        }
        let current = cursor.current;
        let next = cursor.next;
        let state = if contains(current, |byte| byte.is_ascii_digit()) {
            NUMBER
        } else if word(current, false) {
            IDENTIFIER
        } else if is(current, b'/') && is(next, b'/') {
            COMMENT_LINE
        } else if is(current, b'(') && is(next, b'*') {
            COMMENT
        } else {
            match u8::try_from(current).unwrap_or_default() {
                b'{' => PRAGMA,
                b'\'' => STRING_SINGLE,
                b'"' => STRING_DOUBLE,
                b'#' => CHARACTER,
                byte if b",.+-*/:;<=>[]()%&".contains(&byte) => OPERATOR,
                _ => return,
            }
        };
        self.paint(cursor, state);
    }
}

unsafe fn notex_sttxt_lex(
    context: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
) {
    let lexer = Lexer { context, words };
    while cursor.more {
        lexer.step(cursor);
        lexer.advance(cursor, -1);
    }
    if cursor.state == IDENTIFIER && word(cursor.previous, true) {
        lexer.classify(cursor);
    }
}

fn space_tab(byte: u8) -> bool {
    matches!(byte, b'\t' | b' ')
}

struct Accessor(*mut c_void);

impl Accessor {
    fn byte(&self, position: isize) -> u8 {
        unsafe { notex_sttxt_byte(self.0, position) }
    }

    fn style(&self, position: isize) -> i32 {
        unsafe { notex_sttxt_style(self.0, position) }
    }

    fn line_bounds(&self, line: isize) -> (isize, isize) {
        let start = unsafe { notex_sttxt_line_start(self.0, line) };
        let end = unsafe { notex_sttxt_line_start(self.0, line + 1) } - 1;
        (start, end)
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { notex_sttxt_level(self.0, line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        unsafe { notex_sttxt_set_level(self.0, line, level) };
    }

    fn comment_line(&self, line: isize, slash: bool) -> bool {
        let (start, end) = self.line_bounds(line);
        for position in start..end {
            let byte = self.byte(position);
            let next = self.byte(position + 1);
            if slash {
                if (byte, next) == (b'/', b'/') && self.style(position) == COMMENT_LINE {
                    return true;
                }
            } else if (byte, next) == (b'(', b'*') && self.style(position) == COMMENT {
                break;
            }
            if !space_tab(byte) {
                return false;
            }
        }
        for position in (start + 1..=end - 2).rev() {
            let byte = self.byte(position);
            if byte == b')' && self.byte(position - 1) == b'*' && self.style(position) == COMMENT {
                return true;
            }
            if !space_tab(byte) {
                return false;
            }
        }
        false
    }

    fn pragma_line(&self, line: isize) -> bool {
        let (start, end) = self.line_bounds(line);
        (start..end)
            .find(|&position| !space_tab(self.byte(position)))
            .is_some_and(|position| self.byte(position) == b'{' && self.style(position) == PRAGMA)
    }

    fn fold_word(&self, start: isize, end: isize, level: i32) -> i32 {
        let mut token = [0; 256];
        for (slot, position) in token[..255].iter_mut().zip(start..=end) {
            *slot = self.byte(position).to_ascii_uppercase();
        }
        let word = token.split(|&byte| byte == 0).next().unwrap_or_default();
        match word {
            b"ACTION" | b"CASE" | b"CONFIGURATION" | b"FOR" | b"FUNCTION" | b"FUNCTION_BLOCK"
            | b"IF" | b"INITIAL_STEP" | b"REPEAT" | b"RESOURCE" | b"STEP" | b"STRUCT"
            | b"TRANSITION" | b"TYPE" | b"VAR" | b"VAR_INPUT" | b"VAR_OUTPUT" | b"VAR_IN_OUT"
            | b"VAR_TEMP" | b"VAR_EXTERNAL" | b"VAR_ACCESS" | b"VAR_CONFIG" | b"VAR_GLOBAL"
            | b"WHILE" => level + 1,
            b"END_ACTION"
            | b"END_CASE"
            | b"END_CONFIGURATION"
            | b"END_FOR"
            | b"END_FUNCTION"
            | b"END_FUNCTION_BLOCK"
            | b"END_IF"
            | b"END_REPEAT"
            | b"END_RESOURCE"
            | b"END_STEP"
            | b"END_STRUCT"
            | b"END_TRANSITION"
            | b"END_TYPE"
            | b"END_VAR"
            | b"END_WHILE" => (level - 1).max(FOLD_BASE),
            _ => level,
        }
    }
}

unsafe fn notex_sttxt_fold(
    handle: *mut c_void,
    start: isize,
    end: isize,
    mut previous_style: i32,
    comments: bool,
    preprocessor: bool,
    compact: bool,
) {
    let accessor = Accessor(handle);
    let mut line = unsafe { notex_sttxt_line(handle, start) };
    let mut previous_level = accessor.level(line) & FOLD_MASK;
    let mut level = previous_level;
    let mut visible = false;
    let mut last_word = 0;
    let mut style = accessor.style(start);
    for position in start..end {
        let byte = accessor.byte(position);
        let next = accessor.byte(position + 1);
        let next_style = accessor.style(position + 1);
        let line_end = byte == b'\n' || byte == b'\r' && next != b'\n';
        if comments && style == COMMENT {
            if previous_style != COMMENT {
                level += 1;
            } else if next_style != COMMENT && !line_end {
                level -= 1;
            }
        }
        if comments
            && line_end
            && (accessor.comment_line(line, false) || accessor.comment_line(line, true))
        {
            for slash in [true, false] {
                level += i32::from(accessor.comment_line(line + 1, slash))
                    - i32::from(accessor.comment_line(line - 1, slash));
            }
        }
        if preprocessor && line_end && accessor.pragma_line(line) {
            level += i32::from(accessor.pragma_line(line + 1))
                - i32::from(accessor.pragma_line(line - 1));
        }
        if previous_style != KEYWORD && style == KEYWORD {
            last_word = position;
        }
        if previous_style == KEYWORD && word(i32::from(byte), true) && !word(i32::from(next), true)
        {
            level = accessor.fold_word(last_word, position, level);
        }
        visible |= !matches!(byte, b'\t'..=b'\r' | b' ');
        if line_end {
            let mut fold = previous_level;
            if !visible && compact {
                fold |= FOLD_WHITE;
            }
            if visible && level > previous_level {
                fold |= FOLD_HEADER;
            }
            if fold != accessor.level(line) {
                accessor.set_level(line, fold);
            }
            line += 1;
            previous_level = level;
            visible = false;
        }
        accessor.set_level(
            line,
            previous_level | if !visible && compact { FOLD_WHITE } else { 0 },
        );
        previous_style = style;
        style = next_style;
    }
}

fn lex_sttxt(start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let accessor: *mut Styler = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, initial, accessor) };
    let mut cursor = snapshot(&context);
    unsafe { notex_sttxt_lex((&raw mut context).cast(), &mut cursor, words_pointer(words)) };
    context.complete();
}

fn fold_sttxt(start: usize, length: isize, initial: i32, _: Keywords, accessor: &mut Styler) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let comments = accessor.get_property_int(b"fold.comment", 0) != 0;
    let preprocessor = accessor.get_property_int(b"fold.preprocessor", 0) != 0;
    let compact = accessor.get_property_int(b"fold.compact", 1) != 0;
    let accessor: *mut Styler = accessor;
    unsafe {
        notex_sttxt_fold(accessor.cast(), first, first + length, initial, comments, preprocessor, compact)
    };
}

pub static MODULE: LexerModule = LexerModule {
    language: 109, // SCLEX_STTXT
    name: c"fcST",
    create: Create::Functions {
        lexer: lex_sttxt,
        folder: Some(fold_sttxt),
        classes: &[],
    },
    word_list_descriptions: Some(&[c"Keywords", c"Types", c"Functions", c"FB", c"Local_Var", c"Local_Pragma"]),
};
