//! MMIX assembly lexer based on the vendored Lexilla implementation.
//! Original copyright 1998–2003 by Neil Hodgson, written by Christoph Hösler.
//! See lexilla/License.txt.

use std::ffi::c_void;

const LEADING_SPACE: i32 = 0;
const COMMENT: i32 = 1;
const LABEL: i32 = 2;
const OPCODE: i32 = 3;
const BEFORE_OPCODE: i32 = 4;
const KNOWN_OPCODE: i32 = 5;
const UNKNOWN_OPCODE: i32 = 6;
const AFTER_OPCODE: i32 = 7;
const OPERANDS: i32 = 8;
const NUMBER: i32 = 9;
const REFERENCE: i32 = 10;
const CHARACTER: i32 = 11;
const STRING: i32 = 12;
const REGISTER: i32 = 13;
const HEX: i32 = 14;
const OPERATOR: i32 = 15;
const SYMBOL: i32 = 16;
const INCLUDE: i32 = 17;

#[repr(C)]
struct Cursor {
    character: i32,
    next: i32,
    state: i32,
    line_start: bool,
    line_end: bool,
    more: bool,
}

unsafe extern "C-unwind" {
    fn notex_mmix_advance(context: *mut c_void, cursor: *mut Cursor, style: i32);
    fn notex_mmix_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_mmix_word(context: *mut c_void, words: *const c_void, opcode: bool) -> i32;
}

fn space(character: i32) -> bool {
    matches!(character, 9..=13 | 32)
}

fn word(character: i32) -> bool {
    u8::try_from(character)
        .is_ok_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'_'))
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_mmix_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn recolor(&mut self, style: i32) {
        unsafe { notex_mmix_state(self.context, style, false) };
        self.cursor.state = style;
    }

    fn advance(&mut self, style: i32) {
        unsafe { notex_mmix_advance(self.context, self.cursor, style) };
    }

    fn lex(&mut self) {
        while self.cursor.more {
            let character = self.cursor.character;
            if self.cursor.line_start {
                self.set(
                    if character == i32::from(b'@') && self.cursor.next == i32::from(b'i') {
                        INCLUDE
                    } else {
                        LEADING_SPACE
                    },
                );
            }
            if self.cursor.state == LEADING_SPACE && !space(character) {
                self.set(if !word(character) {
                    COMMENT
                } else if self.cursor.line_start {
                    LABEL
                } else {
                    BEFORE_OPCODE
                });
            }
            let byte = u8::try_from(character).unwrap_or(0);
            match self.cursor.state {
                OPERATOR => self.set(OPERANDS),
                NUMBER if !byte.is_ascii_digit() => {
                    if word(character) {
                        self.recolor(REFERENCE);
                        self.set(REFERENCE);
                    } else {
                        self.set(OPERANDS);
                    }
                }
                LABEL if !word(character) => self.set(BEFORE_OPCODE),
                REFERENCE if !word(character) => {
                    let style = unsafe { notex_mmix_word(self.context, self.words, false) };
                    match style {
                        1 => self.recolor(REGISTER),
                        2 => self.recolor(SYMBOL),
                        _ => {}
                    }
                    self.set(OPERANDS);
                }
                BEFORE_OPCODE if !space(character) => self.set(OPCODE),
                OPCODE if !word(character) => {
                    let style = unsafe { notex_mmix_word(self.context, self.words, true) };
                    self.recolor(if style == 1 {
                        KNOWN_OPCODE
                    } else {
                        UNKNOWN_OPCODE
                    });
                    self.set(AFTER_OPCODE);
                }
                STRING if byte == b'"' || self.cursor.line_end => self.advance(OPERANDS),
                CHARACTER if byte == b'\'' || self.cursor.line_end => self.advance(OPERANDS),
                REGISTER if !byte.is_ascii_digit() => self.set(OPERANDS),
                HEX if !byte.is_ascii_hexdigit() => self.set(OPERANDS),
                _ => {}
            }
            if matches!(self.cursor.state, AFTER_OPCODE | OPERANDS) {
                let character = self.cursor.character;
                let byte = u8::try_from(character).unwrap_or(0);
                let state = match byte {
                    _ if self.cursor.state == OPERANDS && space(character) => COMMENT,
                    b'0'..=b'9' => NUMBER,
                    b'@' => REFERENCE,
                    b'"' => STRING,
                    b'\'' => CHARACTER,
                    b'$' => REGISTER,
                    b'#' => HEX,
                    _ if word(character) => REFERENCE,
                    _ if b"+-|^*/%<>&~$,()[]".contains(&(character as u8)) => OPERATOR,
                    _ => self.cursor.state,
                };
                if state != self.cursor.state {
                    self.set(state);
                }
            }
            self.advance(-1);
        }
    }
}

/// # Safety
/// The accessor cursor and three native word lists remain live during styling.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_mmix_lex(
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
