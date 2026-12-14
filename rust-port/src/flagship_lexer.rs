//! FlagShip/Harbour styling based on the vendored Lexilla lexer.
//! See lexilla/License.txt.

use crate::lexlib::{
    accessor::Accessor,
    module::{Create, Keywords, LexerModule, valid_range, words_pointer},
    style_context::StyleContext,
    word_list::WordList,
};
use std::ffi::{CStr, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const COMMENT_LINE: i32 = 2;
const DOC: i32 = 3;
const DOC_LINE: i32 = 4;
const DOC_KEYWORD: i32 = 5;
const DOC_ERROR: i32 = 6;
const KEYWORD: i32 = 7;
const KEYWORD2: i32 = 8;
const KEYWORD3: i32 = 9;
const KEYWORD4: i32 = 10;
const NUMBER: i32 = 11;
const STRING: i32 = 12;
const PREPROCESSOR: i32 = 13;
const OPERATOR: i32 = 14;
const IDENTIFIER: i32 = 15;
const DATE: i32 = 16;
const STRING_EOL: i32 = 17;
const CONSTANT: i32 = 18;
const WORD_OPERATOR: i32 = 19;
const DISABLED: i32 = 20;
const C_DEFAULT: i32 = 21;
const C_DOC: i32 = 22;
const C_DOC_LINE: i32 = 23;
const C_KEYWORD: i32 = 24;
const C_KEYWORD2: i32 = 25;
const C_NUMBER: i32 = 26;
const C_STRING: i32 = 27;
const C_PREPROCESSOR: i32 = 28;
const C_OPERATOR: i32 = 29;
const C_IDENTIFIER: i32 = 30;
const C_STRING_EOL: i32 = 31;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

#[repr(C)]
struct Cursor {
    position: isize,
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
        position: context.current_pos as isize,
        current: context.ch,
        previous: context.ch_prev,
        next: context.ch_next,
        state: context.state,
        line_start: context.at_line_start,
        line_end: context.at_line_end,
        more: context.more(),
    }
}

unsafe fn accessor_of<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

unsafe fn notex_flagship_advance(context: *mut c_void, cursor: *mut Cursor, style: i32) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if style < 0 {
        context.forward();
    } else {
        context.forward_set_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_flagship_state(context: *mut c_void, cursor: *mut Cursor, style: i32, paint: bool) {
    let context = unsafe { &mut *context.cast::<StyleContext>() };
    if paint {
        context.set_state(style);
    } else {
        context.change_state(style);
    }
    unsafe { *cursor = snapshot(context) };
}

unsafe fn notex_flagship_token(context: *mut c_void, buffer: *mut u8, length: usize) {
    unsafe { (*context.cast::<StyleContext>()).get_current_lowered_into(buffer, length) };
}

unsafe fn notex_flagship_word(words: *const c_void, index: i32, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &**words.cast::<*const WordList>().offset(index as isize) }.in_list_cstr(token)
}

unsafe fn notex_flagship_matches(context: *mut c_void, token: *const u8) -> bool {
    let token = unsafe { CStr::from_ptr(token.cast()) }.to_bytes();
    unsafe { &mut *context.cast::<StyleContext>() }.match_ignore_case(token)
}

unsafe fn notex_flagship_relative(context: *mut c_void, offset: isize) -> u8 {
    unsafe { &mut *context.cast::<StyleContext>() }.get_relative(offset) as u8
}

unsafe fn notex_flagship_byte(accessor: *mut c_void, position: isize) -> u8 {
    unsafe { accessor_of(accessor) }.safe_get_char_at(position, b' ')
}

unsafe fn notex_flagship_line(accessor: *mut c_void, position: isize) -> isize {
    unsafe { accessor_of(accessor) }.get_line(position)
}

unsafe fn notex_flagship_line_start(accessor: *mut c_void, line: isize) -> isize {
    unsafe { accessor_of(accessor) }.line_start(line)
}

unsafe fn notex_flagship_indent(accessor: *mut c_void, line: isize) -> i32 {
    let mut flags = 0;
    unsafe { accessor_of(accessor) }.indent_amount(line, Some(&mut flags), None)
}

unsafe fn notex_flagship_set_level(accessor: *mut c_void, line: isize, level: i32) {
    unsafe { accessor_of(accessor) }.set_level(line, level);
}

fn ascii(value: i32) -> u8 {
    u8::try_from(value).unwrap_or_default()
}

fn word(value: i32) -> bool {
    value >= 0x80 || ascii(value).is_ascii_alphanumeric() || value == i32::from(b'_')
}

fn space(byte: u8) -> bool {
    matches!(byte, b'\t'..=b'\r' | b' ')
}

fn space_tab(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

struct Lexer {
    context: *mut c_void,
    words: *const c_void,
    end: isize,
    within_preprocessor: bool,
    harbour: bool,
    visible: bool,
    closing_quote: i32,
    doc_style: i32,
}

impl Lexer {
    fn style(&self, harbour: i32, embedded: i32) -> i32 {
        if self.harbour { harbour } else { embedded }
    }

    fn paint(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_flagship_state(self.context, cursor, style, true) };
    }

    fn change(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_flagship_state(self.context, cursor, style, false) };
    }

    fn advance(&self, cursor: &mut Cursor, style: i32) {
        unsafe { notex_flagship_advance(self.context, cursor, style) };
    }

    fn skip(&self, cursor: &mut Cursor, count: usize) {
        for _ in 0..count {
            self.advance(cursor, -1);
        }
    }

    fn skip_space_after(&self, cursor: &mut Cursor) {
        self.advance(cursor, -1);
        while cursor.more && space_tab(ascii(cursor.current)) {
            self.advance(cursor, -1);
        }
    }

    fn matches(&self, token: &[u8]) -> bool {
        unsafe { notex_flagship_matches(self.context, token.as_ptr()) }
    }

    fn relative(&self, offset: isize) -> u8 {
        unsafe { notex_flagship_relative(self.context, offset) }
    }

    fn token(&self) -> [u8; 64] {
        let mut token = [0; 64];
        unsafe { notex_flagship_token(self.context, token.as_mut_ptr(), token.len()) };
        token
    }

    fn keyword(&self, index: i32, token: &[u8]) -> bool {
        unsafe { notex_flagship_word(self.words, index, token.as_ptr()) }
    }

    fn classify(&self, cursor: &mut Cursor) {
        let token = self.token();
        let styles = [
            self.style(KEYWORD, C_KEYWORD),
            self.style(KEYWORD2, C_KEYWORD2),
            KEYWORD3,
            KEYWORD4,
        ];
        let limit = if self.harbour { 4 } else { 2 };
        if let Some(index) = (0..limit).find(|&index| self.keyword(index, &token)) {
            self.change(cursor, styles[index as usize]);
        }
        self.paint(cursor, self.style(DEFAULT, C_DEFAULT));
    }

    fn end_dump(&mut self, cursor: &mut Cursor) {
        self.harbour = true;
        self.paint(cursor, DISABLED);
        self.skip(cursor, if ascii(cursor.current) == b'_' { 8 } else { 6 });
        self.advance(cursor, DEFAULT);
    }

    fn dump_directive(&mut self, cursor: &mut Cursor, was_disabled: bool) {
        self.paint(cursor, self.style(PREPROCESSOR, C_PREPROCESSOR));
        self.skip_space_after(cursor);
        if !was_disabled && cursor.line_end {
            self.paint(cursor, self.style(DEFAULT, C_DEFAULT));
        } else if !was_disabled && self.matches(b"include\0") {
            if self.within_preprocessor {
                self.closing_quote = i32::from(b'>');
            }
        } else if self.matches(b"pragma\0") {
            self.skip(cursor, 6);
            self.skip_space_after(cursor);
            if !was_disabled && (self.matches(b"begindump\0") || self.matches(b"__cstream\0")) {
                self.harbour = false;
                self.paint(cursor, DISABLED);
                if self.within_preprocessor {
                    self.skip(cursor, 8);
                    self.advance(cursor, C_DEFAULT);
                }
            } else if self.matches(b"enddump\0") || self.matches(b"__endtext\0") {
                self.end_dump(cursor);
            } else if was_disabled {
                self.change(cursor, DISABLED);
            }
        } else if was_disabled {
            self.change(cursor, DISABLED);
        }
    }

    fn terminate(&mut self, cursor: &mut Cursor) {
        let current = ascii(cursor.current);
        let previous = ascii(cursor.previous);
        let next = ascii(cursor.next);
        let default = self.style(DEFAULT, C_DEFAULT);
        match cursor.state {
            OPERATOR | C_OPERATOR | WORD_OPERATOR => self.paint(cursor, default),
            IDENTIFIER | C_IDENTIFIER if !word(cursor.current) => self.classify(cursor),
            NUMBER if !word(cursor.current) && !(current == b'.' && next.is_ascii_digit()) => {
                self.paint(cursor, DEFAULT)
            }
            C_NUMBER if !word(cursor.current) && current != b'.' => self.paint(cursor, C_DEFAULT),
            CONSTANT if !word(cursor.current) => self.paint(cursor, DEFAULT),
            STRING | C_STRING if cursor.current == self.closing_quote => {
                self.advance(cursor, default)
            }
            STRING | C_STRING if cursor.line_end => {
                self.change(cursor, self.style(STRING_EOL, C_STRING_EOL))
            }
            STRING_EOL | C_STRING_EOL if cursor.line_start => self.paint(cursor, default),
            DOC | C_DOC if (current, next) == (b'*', b'/') => {
                self.advance(cursor, -1);
                self.advance(cursor, default);
            }
            DOC | C_DOC
                if matches!(current, b'@' | b'\\')
                    && (space(previous) || previous == b'*')
                    && !space(next) =>
            {
                self.doc_style = self.style(DOC, C_DOC);
                self.paint(cursor, DOC_KEYWORD);
            }
            COMMENT | COMMENT_LINE if cursor.line_start => self.paint(cursor, DEFAULT),
            DOC_LINE | C_DOC_LINE if cursor.line_start => self.paint(cursor, default),
            DOC_LINE | C_DOC_LINE
                if matches!(current, b'@' | b'\\')
                    && (space(previous) || matches!(previous, b'/' | b'!'))
                    && !space(next) =>
            {
                self.doc_style = self.style(DOC_LINE, C_DOC_LINE);
                self.paint(cursor, DOC_KEYWORD);
            }
            DOC_KEYWORD
                if matches!(self.doc_style, DOC | C_DOC) && (current, next) == (b'*', b'/') =>
            {
                self.change(cursor, DOC_ERROR);
                self.advance(cursor, -1);
                self.advance(cursor, default);
            }
            DOC_KEYWORD
                if !(current.is_ascii_alphabetic() || b"$@\\&<>#{}[]".contains(&current)) =>
            {
                if !space(current) || !self.keyword(4, &self.token()[1..]) {
                    self.change(cursor, DOC_ERROR);
                }
                self.paint(cursor, self.doc_style);
            }
            PREPROCESSOR | C_PREPROCESSOR => {
                let ends = if cursor.line_end {
                    previous != b';' && self.relative(-2) != b';'
                } else if self.within_preprocessor {
                    space_tab(current)
                } else {
                    matches!((current, next), (b'/', b'*' | b'/') | (b'&', b'&'))
                };
                if ends {
                    self.paint(cursor, default);
                }
            }
            DISABLED if current == b'#' && !self.visible => self.dump_directive(cursor, true),
            DATE if current == b'}' => self.advance(cursor, DEFAULT),
            DATE if cursor.line_end => self.change(cursor, STRING_EOL),
            _ => {}
        }
    }

    fn enter(&mut self, cursor: &mut Cursor) {
        let current = ascii(cursor.current);
        let next = ascii(cursor.next);
        if self.harbour && (self.matches(b".and.\0") || self.matches(b".not.\0")) {
            self.paint(cursor, WORD_OPERATOR);
            self.skip(cursor, 4);
        } else if self.harbour && self.matches(b".or.\0") {
            self.paint(cursor, WORD_OPERATOR);
            self.skip(cursor, 3);
        } else if self.harbour
            && (self.matches(b".t.\0")
                || self.matches(b".f.\0")
                || (!word(i32::from(self.relative(3))) && self.matches(b"nil\0")))
        {
            self.paint(cursor, CONSTANT);
            self.skip(cursor, 2);
        } else if (current, next) == (b'/', b'*') {
            self.paint(cursor, self.style(DOC, C_DOC));
            self.advance(cursor, -1);
        } else if self.harbour && (current, next) == (b'&', b'&') {
            self.paint(cursor, COMMENT_LINE);
            self.advance(cursor, -1);
        } else if (current, next) == (b'/', b'/') {
            self.paint(cursor, self.style(DOC_LINE, C_DOC_LINE));
            self.advance(cursor, -1);
        } else if self.harbour && current == b'*' && !self.visible {
            self.paint(cursor, COMMENT);
        } else if matches!(current, b'"' | b'\'') {
            self.paint(cursor, self.style(STRING, C_STRING));
            self.closing_quote = cursor.current;
        } else if self.closing_quote == i32::from(b'>') && current == b'<' {
            self.paint(cursor, self.style(STRING, C_STRING));
        } else if current == b'#' && !self.visible {
            self.dump_directive(cursor, false);
        } else if self.harbour && current == b'{' {
            let mut offset = 1;
            let mut byte = self.relative(offset);
            while space_tab(byte) && cursor.position + offset < self.end {
                offset += 1;
                byte = self.relative(offset);
            }
            self.paint(cursor, if byte == b'^' { DATE } else { OPERATOR });
        } else if current.is_ascii_digit() || current == b'.' && next.is_ascii_digit() {
            self.paint(cursor, self.style(NUMBER, C_NUMBER));
        } else if word(cursor.current) {
            self.paint(cursor, self.style(IDENTIFIER, C_IDENTIFIER));
        } else if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&(cursor.current as u8))
            || self.harbour && current == b'@'
        {
            self.paint(cursor, self.style(OPERATOR, C_OPERATOR));
        }
    }
}

unsafe fn notex_flagship_lex(
    context: *mut c_void,
    cursor: &mut Cursor,
    words: *const c_void,
    end: isize,
    within_preprocessor: bool,
) {
    let mut lexer = Lexer {
        context,
        words,
        end,
        within_preprocessor,
        harbour: cursor.state < DISABLED,
        visible: false,
        closing_quote: 0,
        doc_style: DEFAULT,
    };
    while cursor.more {
        lexer.terminate(cursor);
        if matches!(cursor.state, DEFAULT | C_DEFAULT) {
            lexer.enter(cursor);
        }
        if cursor.line_end {
            lexer.visible = false;
            lexer.closing_quote = 0;
        }
        lexer.visible |= !space(ascii(cursor.current));
        lexer.advance(cursor, -1);
    }
}

unsafe fn notex_flagship_fold(
    accessor: *mut c_void,
    mut start: isize,
    end: isize,
) {
    let mut line = unsafe { notex_flagship_line(accessor, start) };
    if start > 0 && line > 0 {
        line -= 1;
        start = unsafe { notex_flagship_line_start(accessor, line) };
    }
    let indent = |line| unsafe { notex_flagship_indent(accessor, line) };
    let byte = |position| unsafe { notex_flagship_byte(accessor, position) };
    let mut current = indent(line);
    for position in start..end {
        let at = byte(position);
        if at != b'\n' && !(at == b'\r' && byte(position + 1) != b'\n') && position != end - 1 {
            continue;
        }
        let mut fold = current;
        let next = indent(line + 1);
        let level = current & FOLD_MASK;
        if current & FOLD_WHITE == 0
            && (level < next & FOLD_MASK
                || next & FOLD_WHITE != 0 && level < indent(line + 2) & FOLD_MASK)
        {
            fold |= FOLD_HEADER;
        }
        unsafe { notex_flagship_set_level(accessor, line, fold) };
        line += 1;
        current = next;
    }
}

fn lex_flagship(start: usize, length: isize, initial: i32, words: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let pointer: *mut Accessor = accessor;
    let mut context = unsafe { StyleContext::new(start, length as usize, initial, pointer) };
    let mut cursor = snapshot(&context);
    let within = unsafe { &*pointer }.get_property_int(b"lexer.flagship.styling.within.preprocessor", 1) != 0;
    unsafe {
        notex_flagship_lex(
            (&raw mut context).cast(),
            &mut cursor,
            words_pointer(words),
            start as isize + length,
            within,
        )
    };
    context.complete();
}

fn fold_flagship(start: usize, length: isize, _: i32, _: Keywords, accessor: &mut Accessor) {
    if !valid_range(start, length, accessor.length()) {
        return;
    }
    let first = start as isize;
    let accessor: *mut Accessor = accessor;
    unsafe { notex_flagship_fold(accessor.cast(), first, first + length) };
}

pub static MODULE: LexerModule = LexerModule {
    language: 73, // SCLEX_FLAGSHIP
    name: c"flagship",
    create: Create::Functions {
        lexer: lex_flagship,
        folder: Some(fold_flagship),
        classes: &[],
    },
    word_list_descriptions: Some(&[
        c"Keywords Commands",
        c"Std Library Functions",
        c"Procedure, return, exit",
        c"Class (oop)",
        c"Doxygen keywords",
    ]),
};
