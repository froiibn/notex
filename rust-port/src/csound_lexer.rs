//! Csound orchestra and score lexer based on the vendored implementation.
//! Original copyright 1998–2003 by Neil Hodgson, written by Georg Ritter.
//! See lexilla/License.txt.

use std::ffi::c_void;

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const OPERATOR: i32 = 3;
const IDENTIFIER: i32 = 5;
const OPCODE: i32 = 6;
const PARAMETER: i32 = 10;
const AUDIO_RATE: i32 = 11;
const CONTROL_RATE: i32 = 12;
const INIT_RATE: i32 = 13;
const GLOBAL: i32 = 14;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    character: i32,
    next: i32,
    state: i32,
    line_end: bool,
    more: bool,
}

#[repr(C)]
struct Word {
    style: i32,
    first: u8,
}

unsafe extern "C-unwind" {
    fn notex_csound_advance(context: *mut c_void, cursor: *mut Cursor);
    fn notex_csound_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_csound_word(context: *mut c_void, words: *const c_void) -> Word;
    fn notex_csound_byte(accessor: *mut c_void, position: isize) -> u8;
    fn notex_csound_style_at(accessor: *mut c_void, position: isize) -> i32;
    fn notex_csound_line(accessor: *mut c_void, position: isize) -> isize;
    fn notex_csound_level(accessor: *mut c_void, line: isize) -> i32;
    fn notex_csound_set_level(accessor: *mut c_void, line: isize, level: i32);
}

fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'?')
}

fn operator(character: i32) -> bool {
    b"*/-+()=^[]<&,>|~%:".contains(&(character as u8))
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const c_void,
}

impl Lexer<'_> {
    fn set(&mut self, style: i32) {
        unsafe { notex_csound_state(self.context, style, true) };
        self.cursor.state = style;
    }

    fn advance(&mut self) {
        unsafe { notex_csound_advance(self.context, self.cursor) };
    }

    fn lex(&mut self) {
        while self.cursor.more {
            let character = self.cursor.character;
            let byte = u8::try_from(character).unwrap_or(0);
            if byte == b'\\' && matches!(self.cursor.next, 10 | 13) {
                self.advance();
                if self.cursor.character == 13 && self.cursor.next == 10 {
                    self.advance();
                }
                self.advance();
                continue;
            }
            match self.cursor.state {
                OPERATOR if !operator(character) => self.set(DEFAULT),
                NUMBER | AUDIO_RATE | CONTROL_RATE | INIT_RATE if !word_byte(byte) => {
                    self.set(DEFAULT);
                }
                IDENTIFIER if !word_byte(byte) => {
                    let word = unsafe { notex_csound_word(self.context, self.words) };
                    let style = if word.style == IDENTIFIER {
                        match word.first {
                            b'p' => PARAMETER,
                            b'a' => AUDIO_RATE,
                            b'k' => CONTROL_RATE,
                            b'i' => INIT_RATE,
                            b'g' => GLOBAL,
                            _ => IDENTIFIER,
                        }
                    } else {
                        word.style
                    };
                    unsafe { notex_csound_state(self.context, style, false) };
                    self.set(DEFAULT);
                }
                COMMENT if self.cursor.line_end => self.set(DEFAULT),
                _ => {}
            }
            if self.cursor.state == DEFAULT {
                let next_digit =
                    u8::try_from(self.cursor.next).is_ok_and(|byte| byte.is_ascii_digit());
                let state = match byte {
                    b';' => COMMENT,
                    b'0'..=b'9' => NUMBER,
                    b'.' if next_digit => NUMBER,
                    b'%' | b'@' | b'$' => IDENTIFIER,
                    _ if word_byte(byte) => IDENTIFIER,
                    _ if operator(character) => OPERATOR,
                    _ => DEFAULT,
                };
                if state != DEFAULT {
                    self.set(state);
                }
            }
            self.advance();
        }
    }
}

/// # Safety
/// The native accessor cursor and word lists remain live during styling.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_csound_lex(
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

/// # Safety
/// The accessor remains live throughout the folding pass.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_csound_fold(accessor: *mut c_void, start: isize, end: isize) {
    let byte_at = |position| unsafe { notex_csound_byte(accessor, position) };
    let mut line = unsafe { notex_csound_line(accessor, start) };
    let mut level_previous = unsafe { notex_csound_level(accessor, line) } & FOLD_MASK;
    let mut level_current = level_previous;
    let mut style_previous = DEFAULT;
    let mut visible = false;
    for position in start..end {
        let byte = byte_at(position);
        let style = unsafe { notex_csound_style_at(accessor, position) };
        if style == OPCODE && style_previous != OPCODE {
            let mut word = [0; 19];
            let mut length = 0;
            for (offset, slot) in word.iter_mut().enumerate() {
                let current = byte_at(position + offset as isize);
                if !(current.is_ascii_alphanumeric() || matches!(current, b'.' | b'_')) {
                    break;
                }
                *slot = current;
                length += 1;
            }
            match &word[..length] {
                b"instr" => level_current += 1,
                b"endin" => level_current -= 1,
                _ => {}
            }
        }
        if byte == b'\n' || (byte == b'\r' && byte_at(position + 1) != b'\n') {
            let mut level = level_previous;
            if !visible {
                level |= FOLD_WHITE;
            } else if level_current > level_previous {
                level |= FOLD_HEADER;
            }
            if level != unsafe { notex_csound_level(accessor, line) } {
                unsafe { notex_csound_set_level(accessor, line, level) };
            }
            line += 1;
            level_previous = level_current;
            visible = false;
        }
        visible |= !matches!(byte, 9..=13 | b' ');
        style_previous = style;
    }
    let flags = unsafe { notex_csound_level(accessor, line) } & !FOLD_MASK;
    unsafe { notex_csound_set_level(accessor, line, level_previous | flags) };
}
