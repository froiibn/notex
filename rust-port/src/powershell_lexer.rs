//! Byte styling and folding for the vendored PowerShell lexer.
//! Ported from LexPowerShell.cxx, Copyright 2008 by Tim Gerundt.
//! See lexilla/License.txt for license terms.

use std::ffi::c_void;

const CHUNK: usize = 4096;

// SciLexer.h defines these ABI style numbers.
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const STRING: i32 = 2;
const CHARACTER: i32 = 3;
const NUMBER: i32 = 4;
const VARIABLE: i32 = 5;
const OPERATOR: i32 = 6;
const IDENTIFIER: i32 = 7;
const KEYWORD_STYLES: [i32; 5] = [8, 9, 10, 11, 12];
const COMMENT_STREAM: i32 = 13;
const HERE_STRING: i32 = 14;
const HERE_CHARACTER: i32 = 15;
const COMMENT_DOC_KEYWORD: i32 = 16;

const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    position: usize,
    previous: i32,
    current: i32,
    next: i32,
    style: i32,
    flags: i32,
}

impl Cursor {
    fn bytes(&self) -> [u8; 3] {
        [self.previous, self.current, self.next].map(|character| {
            if character >= 0x80 {
                0x80
            } else {
                character.max(0) as u8
            }
        })
    }
}

// IDocument methods can throw through the synchronous native adapter.
unsafe extern "C-unwind" {
    fn notex_powershell_forward(context: *mut c_void, cursor: *mut Cursor, count: i32, style: i32);
    fn notex_powershell_state(context: *mut c_void, style: i32, paint: bool);
    fn notex_powershell_keyword(
        context: *mut c_void,
        words: *const *mut c_void,
        start: i32,
        end: i32,
        skip: i32,
    ) -> i32;
    fn notex_powershell_read(
        styler: *mut c_void,
        start: usize,
        count: usize,
        text: *mut u8,
        styles: *mut u8,
    );
    fn notex_powershell_byte(styler: *mut c_void, position: usize) -> u8;
    fn notex_powershell_match(
        styler: *mut c_void,
        position: usize,
        word: *const u8,
        length: usize,
    ) -> bool;
    fn notex_powershell_line(styler: *mut c_void, position: usize) -> isize;
    fn notex_powershell_level(styler: *mut c_void, line: isize) -> i32;
    fn notex_powershell_set_level(styler: *mut c_void, line: isize, level: i32);
}

struct Lexer<'a> {
    context: *mut c_void,
    cursor: &'a mut Cursor,
    words: *const *mut c_void,
}

impl Lexer<'_> {
    fn forward(&mut self, count: i32, style: Option<i32>) {
        unsafe { notex_powershell_forward(self.context, self.cursor, count, style.unwrap_or(-1)) };
    }

    fn state(&mut self, style: i32, paint: bool) {
        unsafe { notex_powershell_state(self.context, style, paint) };
        self.cursor.style = style;
    }

    fn word_list(&self, start: i32, end: i32, skip: i32) -> i32 {
        unsafe { notex_powershell_keyword(self.context, self.words, start, end, skip) }
    }

    fn current_token(&mut self) {
        let [previous, current, next] = self.cursor.bytes();
        let line_start = self.cursor.flags & 1 != 0;
        let line_end = self.cursor.flags & 2 != 0;
        match self.cursor.style {
            COMMENT if line_end => self.state(DEFAULT, true),
            COMMENT_STREAM => {
                if line_start {
                    while space_or_tab(self.cursor.bytes()[1]) {
                        let position = self.cursor.position;
                        self.forward(1, None);
                        if self.cursor.position == position {
                            // An artificial range end can leave StyleContext on
                            // its sentinel space. Stop when it cannot advance.
                            break;
                        }
                    }
                    let [_, current, next] = self.cursor.bytes();
                    if current == b'.' && word_byte(next) {
                        self.state(COMMENT_DOC_KEYWORD, true);
                    }
                }
                let [previous, current, _] = self.cursor.bytes();
                if current == b'>' && previous == b'#' {
                    self.forward(1, Some(DEFAULT));
                }
            }
            COMMENT_DOC_KEYWORD if !word_byte(current) => {
                if self.word_list(5, 6, 1) < 0 {
                    self.state(COMMENT_STREAM, false);
                }
                self.state(COMMENT_STREAM, true);
            }
            STRING if current == b'"' => self.forward(1, Some(DEFAULT)),
            STRING if current == b'\x60' => self.forward(1, None),
            CHARACTER if current == b'\'' => self.forward(1, Some(DEFAULT)),
            HERE_STRING if line_start && current == b'"' && next == b'@' => {
                self.forward(2, Some(DEFAULT));
            }
            HERE_CHARACTER if line_start && current == b'\'' && next == b'@' => {
                self.forward(2, Some(DEFAULT));
            }
            NUMBER if !numeric_byte(previous, current, next) => {
                if line_end || space_or_tab(current) || operator(current) {
                    self.state(DEFAULT, true);
                } else {
                    self.state(IDENTIFIER, false);
                }
            }
            VARIABLE if !word_byte(current) => self.state(DEFAULT, true),
            OPERATOR if !operator(current) => self.state(DEFAULT, true),
            IDENTIFIER if !word_byte(current) => {
                let slot = self.word_list(0, 5, 0);
                if let Some(&style) = KEYWORD_STYLES.get(slot as usize) {
                    self.state(style, false);
                }
                self.state(DEFAULT, true);
            }
            _ => {}
        }
    }

    fn start_token(&mut self) {
        let [previous, current, next] = self.cursor.bytes();
        let style = match current {
            b'#' => COMMENT,
            b'<' if next == b'#' => COMMENT_STREAM,
            b'"' => STRING,
            b'\'' => CHARACTER,
            b'@' if next == b'"' => HERE_STRING,
            b'@' if next == b'\'' => HERE_CHARACTER,
            b'$' => VARIABLE,
            b'0'..=b'9' => NUMBER,
            b'.' if previous != b'.' && next.is_ascii_digit() => NUMBER,
            byte if operator(byte) => OPERATOR,
            byte if word_byte(byte) => IDENTIFIER,
            b'\x60' => {
                self.forward(1, None);
                return;
            }
            _ => return,
        };
        self.state(style, true);
    }
}

fn word_byte(byte: u8) -> bool {
    byte >= 0x80 || byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}

fn numeric_byte(previous: u8, current: u8, next: u8) -> bool {
    let previous = previous.to_ascii_lowercase();
    match current.to_ascii_lowercase() {
        b'0'..=b'9'
        | b'a'..=b'g'
        | b'k'
        | b'l'
        | b'm'
        | b'n'
        | b'p'
        | b's'
        | b't'
        | b'u'
        | b'y' => true,
        b'x' => previous == b'0',
        b'.' => next != b'.',
        b'+' | b'-' => previous == b'e',
        _ => false,
    }
}

fn operator(byte: u8) -> bool {
    b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&byte)
}

fn space_or_tab(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_powershell_lex(
    context: *mut c_void,
    cursor: &mut Cursor,
    words: *const *mut c_void,
) {
    let mut lexer = Lexer {
        context,
        cursor,
        words,
    };
    while lexer.cursor.flags & 4 != 0 {
        lexer.current_token();
        if lexer.cursor.style == DEFAULT {
            lexer.start_token();
        }
        lexer.forward(1, None);
    }
}

struct Document(*mut c_void);

impl Document {
    fn read(
        &self,
        position: usize,
        count: usize,
        bytes: &mut [u8; CHUNK + 1],
        styles: &mut [u8; CHUNK + 1],
    ) {
        unsafe {
            notex_powershell_read(
                self.0,
                position,
                count,
                bytes.as_mut_ptr(),
                styles.as_mut_ptr(),
            )
        };
    }

    fn line(&self, position: usize) -> isize {
        unsafe { notex_powershell_line(self.0, position) }
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { notex_powershell_level(self.0, line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        unsafe { notex_powershell_set_level(self.0, line, level) };
    }

    fn region(&self, mut position: usize, end: usize) -> i32 {
        while position < end && space_or_tab(unsafe { notex_powershell_byte(self.0, position) }) {
            position += 1;
        }
        let matches = |word: &[u8]| unsafe {
            notex_powershell_match(self.0, position, word.as_ptr(), word.len())
        };
        if matches(b"region") {
            1
        } else if matches(b"endregion") {
            -1
        } else {
            0
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_powershell_fold(
    styler: *mut c_void,
    start: usize,
    end: usize,
    initial_style: i32,
    comment: i32,
    compact: i32,
    at_else: i32,
) {
    let document = Document(styler);
    let mut line = document.line(start);
    let mut current_level = if line > 0 {
        document.level(line - 1) >> 16
    } else {
        FOLD_BASE
    };
    let mut minimum = current_level;
    let mut next_level = current_level;
    let mut previous_style = initial_style;
    let mut visible = false;
    let mut bytes = [0; CHUNK + 1];
    let mut styles = [0; CHUNK + 1];
    let mut position = start;
    while position < end {
        let count = (end - position).min(CHUNK);
        document.read(position, count, &mut bytes, &mut styles);
        for (index, &byte) in bytes[..count].iter().enumerate() {
            let style = i32::from(styles[index]);
            if style == OPERATOR {
                if byte == b'{' {
                    minimum = minimum.min(next_level);
                    next_level += 1;
                } else if byte == b'}' {
                    next_level -= 1;
                }
            } else if comment != 0 {
                if style == COMMENT_STREAM {
                    if !matches!(previous_style, COMMENT_STREAM | COMMENT_DOC_KEYWORD) {
                        next_level += 1;
                    } else if !matches!(
                        i32::from(styles[index + 1]),
                        COMMENT_STREAM | COMMENT_DOC_KEYWORD
                    ) {
                        next_level -= 1;
                    }
                } else if style == COMMENT && byte == b'#' {
                    next_level += document.region(position + index + 1, end);
                }
            }
            previous_style = style;
            visible |= !matches!(byte, b' ' | b'\t'..=b'\r');
            let line_end = byte == b'\n' || (byte == b'\r' && bytes[index + 1] != b'\n');
            if line_end || position + index + 1 == end {
                let level = if at_else != 0 { minimum } else { current_level };
                let mut packed = level | next_level << 16;
                if !visible && compact != 0 {
                    packed |= FOLD_WHITE;
                }
                if level < next_level {
                    packed |= FOLD_HEADER;
                }
                if packed != document.level(line) {
                    document.set_level(line, packed);
                }
                line += 1;
                current_level = next_level;
                minimum = next_level;
                visible = false;
            }
        }
        position += count;
    }
}
