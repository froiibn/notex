//! Python styling and indentation folding for the Lexilla document ABI.
//! Based on the original lexer by Neil Hodgson. See ../lexilla/License.txt.

use crate::lexlib::{
    accessor::{Accessor, CommentLeader},
    document::{Document as NativeDocument, IDocument, Position},
    lexer::{self, LexicalClass, into_raw},
    module::{Create, LexerModule, valid_range},
    option_set::OptionSet,
    style_context::StyleContext,
    sub_styles::{SubStyles, WordClassifier},
    support,
    word_list::WordList,
};
use std::collections::BTreeMap;
use std::ffi::{CStr, c_char, c_void};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const STRING: i32 = 3;
const CHARACTER: i32 = 4;
const WORD: i32 = 5;
const TRIPLE: i32 = 6;
const TRIPLE_DOUBLE: i32 = 7;
const CLASS_NAME: i32 = 8;
const DEF_NAME: i32 = 9;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const COMMENT_BLOCK: i32 = 12;
const STRING_EOL: i32 = 13;
const WORD2: i32 = 14;
const DECORATOR: i32 = 15;
const F_STRING: i32 = 16;
const F_CHARACTER: i32 = 17;
const F_TRIPLE: i32 = 18;
const F_TRIPLE_DOUBLE: i32 = 19;
const ATTRIBUTE: i32 = 20;

const STRINGS_U: u32 = 1;
const STRINGS_B: u32 = 2;
const STRINGS_F: u32 = 4;
const STRINGS_T: u32 = 8;
const STRINGS_OVER_NEWLINE: u32 = 16;
const NO_SUB_IDENTIFIERS: u32 = 32;
const UNICODE_IDENTIFIERS: u32 = 64;
const BINARY_OCTAL: u32 = 128;
const PEP_701: u32 = 256;

const AT_LINE_START: u32 = 1;
const AT_LINE_END: u32 = 2;
const MORE: u32 = 4;
const SPACE: i32 = 1;
const TAB: i32 = 2;
const SPACE_TAB: i32 = 4;
const INCONSISTENT: i32 = 8;

const WHITE: i32 = 0x1000;
const HEADER: i32 = 0x2000;
const LEVEL_MASK: i32 = 0x0fff;

#[derive(Default)]
#[repr(C)]
struct Cursor {
    position: isize,
    segment: isize,
    line: isize,
    line_end: isize,
    previous: i32,
    current: i32,
    next: i32,
    style: i32,
    flags: u32,
}

/// One `Lex` call: the accessor, the word lists and the styling context.
/// `call` pointers below point to this; accessor pointers to an [`Accessor`].
struct LexCall {
    accessor: Accessor,
    keywords: *const WordList,
    highlighted: *const WordList,
    identifiers: *const WordClassifier,
    context: Option<StyleContext>,
}

unsafe fn lex_call<'a>(call: *mut c_void) -> &'a mut LexCall {
    unsafe { &mut *call.cast::<LexCall>() }
}

unsafe fn accessor<'a>(accessor: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *accessor.cast::<Accessor>() }
}

fn cursor_of(call: &LexCall) -> Cursor {
    let context = call.context.as_ref().expect("styling context");
    Cursor {
        position: context.current_pos as isize,
        segment: call.accessor.get_start_segment() as isize,
        line: context.current_line,
        line_end: context.line_end,
        previous: context.ch_prev,
        current: context.ch,
        next: context.ch_next,
        style: context.state,
        flags: u32::from(context.at_line_start)
            | (u32::from(context.at_line_end) << 1)
            | (u32::from(context.more()) << 2),
    }
}

unsafe fn notex_python_begin(call: *mut c_void, start: isize, end: isize, initial: i32, cursor: *mut Cursor) {
    let call = unsafe { lex_call(call) };
    let styler: *mut Accessor = &mut call.accessor;
    call.context = Some(unsafe { StyleContext::new(start as usize, (end - start) as usize, initial, styler) });
    unsafe { *cursor = cursor_of(call) };
}

unsafe fn notex_python_move(call: *mut c_void, cursor: *mut Cursor, steps: i32, style: i32) {
    let call = unsafe { lex_call(call) };
    let context = call.context.as_mut().expect("styling context");
    context.forward_by(steps as isize);
    if style >= 0 {
        context.set_state(style);
    }
    unsafe { *cursor = cursor_of(call) };
}

unsafe fn notex_python_change(call: *mut c_void, cursor: *mut Cursor, style: i32) {
    let call = unsafe { lex_call(call) };
    call.context.as_mut().expect("styling context").change_state(style);
    unsafe { *cursor = cursor_of(call) };
}

unsafe fn notex_python_finish(call: *mut c_void) {
    unsafe { lex_call(call) }.context.as_mut().expect("styling context").complete();
}

unsafe fn notex_python_accessor(call: *mut c_void) -> *mut c_void {
    (&mut unsafe { lex_call(call) }.accessor as *mut Accessor).cast()
}

unsafe fn notex_python_identifier_start(character: i32) -> bool {
    support::xid_start(character)
}

unsafe fn notex_python_identifier_continue(character: i32) -> bool {
    support::xid_continue(character)
}

unsafe fn notex_python_token(call: *mut c_void, token: *mut u8, size: isize) {
    let call = unsafe { lex_call(call) };
    let context = call.context.as_ref().expect("styling context");
    unsafe { context.get_current_into(token, size as usize) };
}

unsafe fn notex_python_keyword(call: *mut c_void, token: *const u8, secondary: bool) -> bool {
    let call = unsafe { lex_call(call) };
    let words = unsafe { &*if secondary { call.highlighted } else { call.keywords } };
    words.in_list_cstr(unsafe { CStr::from_ptr(token.cast()) }.to_bytes())
}

unsafe fn notex_python_substyle(call: *mut c_void, token: *const u8) -> i32 {
    let call = unsafe { lex_call(call) };
    unsafe { &*call.identifiers }.value_for(unsafe { CStr::from_ptr(token.cast()) }.to_bytes())
}

unsafe fn notex_python_byte(styler: *mut c_void, position: isize) -> u8 {
    unsafe { accessor(styler) }.safe_get_char_at(position, 0)
}

unsafe fn notex_python_line(styler: *mut c_void, position: isize) -> isize {
    unsafe { accessor(styler) }.get_line(position)
}

unsafe fn notex_python_line_start(styler: *mut c_void, line: isize) -> isize {
    unsafe { accessor(styler) }.line_start(line)
}

unsafe fn notex_python_length(styler: *mut c_void) -> isize {
    unsafe { accessor(styler) }.length()
}

unsafe fn notex_python_style_at(styler: *mut c_void, position: isize, buffered: bool) -> i32 {
    let styler = unsafe { accessor(styler) };
    if buffered { styler.buffer_style_at(position) } else { styler.style_index_at(position) }
}

unsafe fn notex_python_indent(styler: *mut c_void, line: isize, flags: *mut i32, comment: bool) -> i32 {
    let mut is_comment =
        |styler: &mut Accessor, position: isize, length: isize| length > 0 && styler.at(position) == b'#';
    let leader: Option<CommentLeader> = if comment { Some(&mut is_comment) } else { None };
    unsafe { accessor(styler) }.indent_amount(line, Some(unsafe { &mut *flags }), leader)
}

unsafe fn notex_python_indicator(styler: *mut c_void, start: isize, end: isize, value: i32) {
    unsafe { accessor(styler) }.indicator_fill(start, end, 1, value);
}

unsafe fn notex_python_set_level(styler: *mut c_void, line: isize, level: i32) {
    unsafe { accessor(styler) }.set_level(line, level);
}

#[derive(Clone, Copy)]
struct Document(*mut c_void);

impl Document {
    fn byte(self, position: isize) -> u8 {
        unsafe { notex_python_byte(self.0, position) }
    }

    fn line(self, position: isize) -> isize {
        unsafe { notex_python_line(self.0, position) }
    }

    fn line_start(self, line: isize) -> isize {
        unsafe { notex_python_line_start(self.0, line) }
    }

    fn length(self) -> isize {
        unsafe { notex_python_length(self.0) }
    }

    fn style_at(self, position: isize) -> i32 {
        unsafe { notex_python_style_at(self.0, position, false) }
    }

    fn buffered_style_at(self, position: isize) -> i32 {
        unsafe { notex_python_style_at(self.0, position, true) }
    }

    fn indent(self, line: isize, comment: bool) -> (i32, i32) {
        let mut flags = 0;
        let level = unsafe { notex_python_indent(self.0, line, &mut flags, comment) };
        (level, flags)
    }

    fn set_level(self, line: isize, level: i32) {
        unsafe { notex_python_set_level(self.0, line, level) }
    }

    fn indicator(self, start: isize, end: isize, value: i32) {
        unsafe { notex_python_indicator(self.0, start, end, value) }
    }

    fn first_non_whitespace(self, position: isize) -> bool {
        (self.line_start(self.line(position))..position).all(|i| space_or_tab(self.byte(i)))
    }

    fn next_non_whitespace(self, start: isize, limit: isize) -> (isize, u8) {
        (start..limit)
            .find_map(|i| {
                let ch = self.byte(i);
                (!space_or_newline(ch)).then_some((i, ch))
            })
            .unwrap_or((0, 0))
    }

    fn comment_line(self, line: isize) -> bool {
        for position in self.line_start(line)..self.line_start(line + 1) - 1 {
            match self.byte(position) {
                b'#' => return true,
                b' ' | b'\t' => {}
                _ => return false,
            }
        }
        false
    }
}

fn space_or_tab(ch: u8) -> bool {
    matches!(ch, b' ' | b'\t')
}

fn space_or_newline(ch: u8) -> bool {
    matches!(ch, b' ' | b'\t' | b'\r' | b'\n')
}

fn ascii(character: i32) -> u8 {
    u8::try_from(character)
        .ok()
        .filter(u8::is_ascii)
        .unwrap_or(0)
}

fn word_start(ch: i32, unicode: bool) -> bool {
    if ch < 128 {
        let ch = ascii(ch);
        ch.is_ascii_alphabetic() || ch == b'_'
    } else {
        unicode && unsafe { notex_python_identifier_start(ch) }
    }
}

fn word_continue(ch: i32, unicode: bool) -> bool {
    if ch < 128 {
        let ch = ascii(ch);
        ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'_')
    } else {
        unicode && unsafe { notex_python_identifier_continue(ch) }
    }
}

fn operator(ch: u8) -> bool {
    b"%^&*()-+=|{}[]:;<>,/?!.~`".contains(&ch)
}

fn quote(ch: u8) -> bool {
    matches!(ch, b'\'' | b'"')
}

fn raw_prefix(ch: u8) -> bool {
    matches!(ch, b'r' | b'R')
}

fn formatted_prefix(ch: u8) -> bool {
    matches!(ch, b'f' | b'F' | b't' | b'T')
}

fn type_prefix(ch: u8, flags: u32) -> bool {
    let option = match ch.to_ascii_lowercase() {
        b'u' => STRINGS_U,
        b'b' => STRINGS_B,
        b'f' => STRINGS_F,
        b't' => STRINGS_T,
        _ => return false,
    };
    flags & option != 0
}

fn single_string(style: i32) -> bool {
    matches!(style, CHARACTER | STRING | F_CHARACTER | F_STRING)
}

fn triple_string(style: i32) -> bool {
    matches!(style, TRIPLE | TRIPLE_DOUBLE | F_TRIPLE | F_TRIPLE_DOUBLE)
}

fn formatted_string(style: i32) -> bool {
    matches!(style, F_CHARACTER | F_STRING | F_TRIPLE | F_TRIPLE_DOUBLE)
}

fn quote_character(style: i32) -> u8 {
    match style {
        CHARACTER | F_CHARACTER | TRIPLE | F_TRIPLE => b'\'',
        STRING | F_STRING | TRIPLE_DOUBLE | F_TRIPLE_DOUBLE => b'"',
        _ => 0,
    }
}

#[derive(Clone, Copy)]
struct Expression {
    style: i32,
    nesting: i32,
}

type LineExpressions = BTreeMap<isize, Vec<Expression>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Keyword {
    Other,
    Class,
    Def,
    Import,
    Cdef,
    Cpdef,
}

impl Keyword {
    fn cython_definition(self) -> bool {
        matches!(self, Self::Cdef | Self::Cpdef)
    }
}

struct Lexer<'a> {
    call: *mut c_void,
    document: Document,
    cursor: Cursor,
    options: u32,
    indentation: i32,
    attributes: i32,
    decorators: i32,
    line_expressions: &'a mut LineExpressions,
    expressions: Vec<Expression>,
    line_current: isize,
    last_keyword: Keyword,
    continued_string: bool,
    base_number: bool,
    indent_good: bool,
    start_indent: isize,
}

impl Lexer<'_> {
    fn enabled(&self, flag: u32) -> bool {
        self.options & flag != 0
    }

    fn forward(&mut self) {
        unsafe { notex_python_move(self.call, &mut self.cursor, 1, -1) }
    }

    fn forward_state(&mut self, style: i32) {
        unsafe { notex_python_move(self.call, &mut self.cursor, 1, style) }
    }

    fn state(&mut self, style: i32) {
        unsafe { notex_python_move(self.call, &mut self.cursor, 0, style) }
    }

    fn change_state(&mut self, style: i32) {
        unsafe { notex_python_change(self.call, &mut self.cursor, style) }
    }

    fn more(&self) -> bool {
        self.cursor.flags & MORE != 0
    }

    fn at_line_end(&self) -> bool {
        self.cursor.flags & AT_LINE_END != 0
    }

    fn current(&self) -> u8 {
        ascii(self.cursor.current)
    }

    fn next(&self) -> u8 {
        ascii(self.cursor.next)
    }

    fn relative_byte(&self, offset: isize) -> u8 {
        self.document.byte(self.cursor.position + offset)
    }

    fn triple_match(&self, quote: u8) -> bool {
        self.current() == quote && self.next() == quote && self.relative_byte(2) == quote
    }

    fn process_line_end(&mut self) {
        if !self.enabled(PEP_701)
            && let Some(index) = self
                .expressions
                .iter()
                .position(|expression| single_string(expression.style))
        {
            self.state(self.expressions[index].style);
            self.expressions.truncate(index);
        }
        if !self.expressions.is_empty() {
            self.line_expressions
                .entry(self.cursor.line)
                .or_insert_with(|| self.expressions.clone());
        }
        if self.cursor.style == DEFAULT || triple_string(self.cursor.style) {
            self.state(self.cursor.style);
        }
        if single_string(self.cursor.style) {
            if self.continued_string || self.enabled(STRINGS_OVER_NEWLINE) {
                self.continued_string = false;
            } else {
                self.change_state(STRING_EOL);
                self.forward_state(DEFAULT);
            }
        }
    }

    fn process_line_start(&mut self) {
        let bad = match self.indentation {
            1 => INCONSISTENT,
            2 => SPACE_TAB,
            3 => SPACE,
            4 => TAB,
            _ => 0,
        };
        self.indent_good = self.document.indent(self.line_current, true).1 & bad == 0;
        if !self.indent_good {
            self.document
                .indicator(self.start_indent, self.cursor.position, 0);
            self.start_indent = self.cursor.position;
        }
    }

    fn match_or_case_identifier(&self, token: &[u8]) -> bool {
        if token != b"match" && token != b"case" {
            return false;
        }
        if !self
            .document
            .first_non_whitespace(self.cursor.position - token.len() as isize)
        {
            return true;
        }
        let (position, ch) = self
            .document
            .next_non_whitespace(self.cursor.position, self.cursor.line_end);
        matches!(ch, b'=' | b'#')
            || (ch == b'.'
                && !self
                    .document
                    .next_non_whitespace(position + 1, self.cursor.line_end)
                    .1
                    .is_ascii_digit())
    }

    fn attribute_style(&self, style: i32) -> i32 {
        if self.attributes <= 0 && self.decorators <= 0 {
            return style;
        }
        let mut position = self.cursor.segment - 1;
        while matches!(
            self.document.byte(position),
            b' ' | b'\\' | b'\t' | b'\n' | b'\r'
        ) {
            position -= 1;
        }
        if self.document.byte(position) != b'.'
            || matches!(
                self.document.buffered_style_at(position),
                COMMENT | COMMENT_BLOCK
            )
        {
            return style;
        }
        let first = (self.document.line_start(self.document.line(position))..position)
            .map(|i| self.document.byte(i))
            .find(|&ch| !space_or_tab(ch));
        match first {
            Some(b'#') => style,
            Some(b'@') if self.decorators == 2 || (self.decorators == 1 && style == IDENTIFIER) => {
                DECORATOR
            }
            Some(b'@') => style,
            _ if self.attributes == 2 || (self.attributes == 1 && style == IDENTIFIER) => ATTRIBUTE,
            _ => style,
        }
    }

    fn finish_identifier(&mut self) {
        let mut token = [0u8; 100];
        unsafe { notex_python_token(self.call, token.as_mut_ptr(), token.len() as isize) };
        let end = token
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(token.len());
        let name = &token[..end];
        let style = if (self.last_keyword == Keyword::Import && name == b"as")
            || (unsafe { notex_python_keyword(self.call, token.as_ptr(), false) }
                && !self.match_or_case_identifier(name))
        {
            WORD
        } else {
            match self.last_keyword {
                Keyword::Class => CLASS_NAME,
                Keyword::Def => DEF_NAME,
                keyword if keyword.cython_definition() => {
                    match self
                        .document
                        .next_non_whitespace(self.cursor.position, self.document.length())
                        .1
                    {
                        b'(' => DEF_NAME,
                        b':' => CLASS_NAME,
                        _ => IDENTIFIER,
                    }
                }
                _ if unsafe { notex_python_keyword(self.call, token.as_ptr(), true) } => {
                    if self.enabled(NO_SUB_IDENTIFIERS)
                        && self.document.byte(self.cursor.segment - 1) == b'.'
                    {
                        IDENTIFIER
                    } else {
                        WORD2
                    }
                }
                _ => {
                    let substyle = unsafe { notex_python_substyle(self.call, token.as_ptr()) };
                    self.attribute_style(if substyle >= 0 { substyle } else { IDENTIFIER })
                }
            }
        };
        self.change_state(style);
        self.state(DEFAULT);
        self.last_keyword = match (style, name) {
            (WORD, b"class") => Keyword::Class,
            (WORD, b"def") => Keyword::Def,
            (WORD, b"import" | b"cimport") => Keyword::Import,
            (WORD, b"cdef") => Keyword::Cdef,
            (WORD, b"cpdef") => Keyword::Cpdef,
            _ if self.last_keyword.cython_definition() => self.last_keyword,
            _ => Keyword::Other,
        };
    }

    fn new_string(&mut self) -> bool {
        let current = self.current();
        let next = self.next();
        let next2 = self.relative_byte(2);
        let (prefix, formatted) = if quote(current) {
            (0, false)
        } else if type_prefix(current, self.options) && quote(next) {
            (1, formatted_prefix(current))
        } else if type_prefix(current, self.options) && raw_prefix(next) && quote(next2) {
            (2, formatted_prefix(current))
        } else if raw_prefix(current) && quote(next) {
            (1, false)
        } else if raw_prefix(current)
            && type_prefix(next, self.options)
            && !matches!(next, b'u' | b'U')
            && quote(next2)
        {
            (2, formatted_prefix(next))
        } else {
            return false;
        };
        let ch = self.relative_byte(prefix);
        let triple = self.relative_byte(prefix + 1) == ch && self.relative_byte(prefix + 2) == ch;
        let style = match (ch, triple, formatted) {
            (b'"', true, true) => F_TRIPLE_DOUBLE,
            (b'"', true, false) => TRIPLE_DOUBLE,
            (b'"', false, true) => F_STRING,
            (b'"', false, false) => STRING,
            (_, true, true) => F_TRIPLE,
            (_, true, false) => TRIPLE,
            (_, false, true) => F_CHARACTER,
            (_, false, false) => CHARACTER,
        };
        self.state(style);
        let end = self.cursor.position + prefix + if triple { 3 } else { 1 };
        while end > self.cursor.position + 1 && self.more() {
            self.forward();
        }
        true
    }

    fn finish_state(&mut self) -> bool {
        let style = self.cursor.style;
        let ch = self.current();
        match style {
            OPERATOR => {
                self.last_keyword = Keyword::Other;
                self.state(DEFAULT);
            }
            NUMBER => {
                let exponent_sign = !self.base_number
                    && matches!(ch, b'+' | b'-')
                    && matches!(ascii(self.cursor.previous), b'e' | b'E');
                if !word_continue(self.cursor.current, false) && !exponent_sign {
                    self.state(DEFAULT);
                }
            }
            IDENTIFIER
                if ch == b'.'
                    || !word_continue(self.cursor.current, self.enabled(UNICODE_IDENTIFIERS)) =>
            {
                self.finish_identifier();
            }
            COMMENT | COMMENT_BLOCK if matches!(ch, b'\r' | b'\n') => self.state(DEFAULT),
            DECORATOR if !word_start(self.cursor.current, self.enabled(UNICODE_IDENTIFIERS)) => {
                self.state(DEFAULT);
            }
            _ if single_string(style) => {
                if ch == b'\\' {
                    if self.next() == b'\r' && self.relative_byte(2) == b'\n' {
                        self.forward();
                    }
                    if matches!(self.next(), b'\r' | b'\n') {
                        self.continued_string = true;
                    } else {
                        self.forward();
                    }
                } else if ch == quote_character(style) {
                    self.forward_state(DEFAULT);
                    return true;
                }
            }
            _ if triple_string(style) => {
                if ch == b'\\' {
                    self.forward();
                } else if self.triple_match(quote_character(style)) {
                    self.forward();
                    self.forward();
                    self.forward_state(DEFAULT);
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    fn open_expression(&mut self) -> bool {
        if !formatted_string(self.cursor.style) || self.current() != b'{' {
            return false;
        }
        if self.next() == b'{' {
            self.forward();
        } else {
            self.expressions.push(Expression {
                style: self.cursor.style,
                nesting: 0,
            });
            self.forward_state(DEFAULT);
        }
        true
    }

    fn finish_legacy_expression(&mut self) -> bool {
        if self.enabled(PEP_701) || !quote(self.current()) {
            return false;
        }
        let Some(index) = self.expressions.iter().position(|entry| {
            let quote = quote_character(entry.style);
            self.current() == quote && (single_string(entry.style) || self.triple_match(quote))
        }) else {
            return false;
        };
        let style = self.expressions[index].style;
        self.state(style);
        if triple_string(style) {
            self.forward();
            self.forward();
        }
        self.forward_state(DEFAULT);
        self.expressions.truncate(index);
        true
    }

    fn update_expression(&mut self) {
        if single_string(self.cursor.style) || triple_string(self.cursor.style) {
            return;
        }
        let ch = self.current();
        let tail = matches!(ch, b'}' | b':') || (ch == b'!' && self.next() != b'=');
        let Some(expression) = self.expressions.last_mut() else {
            return;
        };
        if expression.nesting == 0 && tail {
            let style = expression.style;
            self.expressions.pop();
            self.state(style);
        } else if matches!(ch, b'{' | b'[' | b'(') {
            expression.nesting = expression.nesting.saturating_add(1);
        } else if matches!(ch, b'}' | b']' | b')') {
            expression.nesting = expression.nesting.saturating_sub(1);
        }
    }

    fn begin_state(&mut self) {
        let ch = self.current();
        let next = self.next();
        if ch.is_ascii_digit() || (ch == b'.' && next.is_ascii_digit()) {
            if ch == b'0' && matches!(next, b'x' | b'X') {
                self.base_number = true;
                self.state(NUMBER);
            } else if ch == b'0' && matches!(next, b'o' | b'O' | b'b' | b'B') {
                self.state(NUMBER);
                if self.enabled(BINARY_OCTAL) {
                    self.base_number = true;
                } else {
                    self.forward_state(IDENTIFIER);
                }
            } else {
                self.base_number = false;
                self.state(NUMBER);
            }
        } else if operator(ch) {
            self.state(OPERATOR);
        } else if ch == b'#' {
            self.state(if next == b'#' { COMMENT_BLOCK } else { COMMENT });
        } else if ch == b'@' {
            self.state(
                if self.document.first_non_whitespace(self.cursor.position) {
                    DECORATOR
                } else {
                    OPERATOR
                },
            );
        } else if !self.new_string()
            && word_start(self.cursor.current, self.enabled(UNICODE_IDENTIFIERS))
        {
            self.state(IDENTIFIER);
        }
    }

    fn run(&mut self) {
        while self.more() {
            if self.cursor.flags & AT_LINE_START != 0 {
                self.process_line_start();
            }
            if self.at_line_end() {
                self.process_line_end();
                self.line_current += 1;
                if !self.more() {
                    break;
                }
            }
            let mut moved_to_end = self.finish_state();
            moved_to_end |= self.open_expression();
            moved_to_end |= self.finish_legacy_expression();
            if !self.indent_good && !space_or_tab(self.current()) {
                self.document
                    .indicator(self.start_indent, self.cursor.position, 1);
                self.start_indent = self.cursor.position;
                self.indent_good = true;
            }
            if self.last_keyword.cython_definition() && self.at_line_end() {
                self.last_keyword = Keyword::Other;
            }
            if moved_to_end && self.at_line_end() {
                self.process_line_end();
                self.line_current += 1;
                if !self.more() {
                    break;
                }
            }
            self.update_expression();
            if self.cursor.style == DEFAULT {
                self.begin_state();
            }
            self.forward();
        }
        self.document
            .indicator(self.start_indent, self.cursor.position, 0);
        unsafe { notex_python_finish(self.call) };
    }
}

unsafe fn notex_python_state_free(state: *mut c_void) {
    if !state.is_null() {
        drop(unsafe { Box::from_raw(state.cast::<LineExpressions>()) });
    }
}

#[expect(clippy::too_many_arguments, reason = "The lexer passes its options as the former adapter did")]
unsafe fn notex_python_lex(
    call: *mut c_void,
    mut start: isize,
    end: isize,
    mut initial: i32,
    state: *mut *mut c_void,
    options: u32,
    indentation: i32,
    attributes: i32,
    decorators: i32,
) {
    let document = Document(unsafe { notex_python_accessor(call) });
    let slot = unsafe { &mut *state };
    if slot.is_null() {
        *slot = Box::into_raw(Box::<LineExpressions>::default()).cast();
    }
    let line_expressions = unsafe { &mut *slot.cast::<LineExpressions>() };
    let mut line = document.line(start);
    if start > 0 {
        if line > 0 {
            line -= 1;
            while line > 0
                && matches!(
                    document.style_at(document.line_start(line) - 1),
                    STRING | CHARACTER | STRING_EOL
                )
            {
                line -= 1;
            }
            start = document.line_start(line);
        }
        initial = if start == 0 {
            DEFAULT
        } else {
            document.style_at(start - 1)
        };
    }
    if initial == STRING_EOL {
        initial = DEFAULT;
    }
    let expressions = line_expressions
        .get(&(line - 1))
        .cloned()
        .unwrap_or_default();
    drop(line_expressions.split_off(&line));
    let _ = document.indent(line, true);
    let mut cursor = Cursor::default();
    unsafe { notex_python_begin(call, start, end, initial, &mut cursor) };
    Lexer {
        call,
        document,
        cursor,
        options,
        indentation,
        attributes,
        decorators,
        line_expressions,
        expressions,
        line_current: line,
        last_keyword: Keyword::Other,
        continued_string: false,
        base_number: false,
        indent_good: true,
        start_indent: start,
    }
    .run();
}

unsafe fn notex_python_fold(
    accessor: *mut c_void,
    start: isize,
    end: isize,
    quotes: bool,
    compact: bool,
) {
    let document = Document(accessor);
    let last_line = document.line(document.length());
    let requested_line = document.line(if end == document.length() {
        end
    } else {
        end - 1
    });
    let mut line = document.line(start);
    let mut indent = document.indent(line, false).0;
    while line > 0 {
        line -= 1;
        indent = document.indent(line, false).0;
        if indent & WHITE == 0
            && !document.comment_line(line)
            && !triple_string(document.style_at(document.line_start(line)))
        {
            break;
        }
    }
    let mut indent_level = indent & LEVEL_MASK;
    let mut previous_quote =
        quotes && line >= 1 && triple_string(document.style_at(document.line_start(line) - 1));
    while line <= last_line && (line <= requested_line || previous_quote) {
        let mut level = indent;
        let mut next = line + 1;
        let mut next_indent = indent;
        let mut quote = false;
        if next <= last_line {
            next_indent = document.indent(next, false).0;
            let position = document.line_start(next).min(document.length() - 1);
            quote = quotes && triple_string(document.style_at(position));
        }
        if !quote || !previous_quote {
            indent_level = indent & LEVEL_MASK;
        }
        if quote {
            next_indent = indent_level;
        }
        if next_indent & WHITE != 0 {
            next_indent = WHITE | indent_level;
        }
        if quote && !previous_quote {
            level |= HEADER;
        } else if previous_quote {
            level += 1;
        }

        let mut min_comment = indent_level;
        while !quote
            && next < last_line
            && (next_indent & WHITE != 0 || document.comment_line(next))
        {
            if document.comment_line(next) {
                min_comment = min_comment.min(next_indent);
            }
            next += 1;
            next_indent = document.indent(next, false).0;
        }
        let after_comments = if next < last_line {
            next_indent & LEVEL_MASK
        } else {
            min_comment
        };
        let before_comments = indent_level.max(after_comments);
        let mut skip_level = after_comments;
        for skipped in (line + 1..next).rev() {
            let skipped_indent = document.indent(skipped, false).0;
            if skipped_indent & LEVEL_MASK > after_comments
                && (compact || (skipped_indent & WHITE == 0 && !document.comment_line(skipped)))
            {
                skip_level = before_comments;
            }
            document.set_level(
                skipped,
                if compact {
                    skip_level | (skipped_indent & WHITE)
                } else {
                    skip_level
                },
            );
        }
        if !quote && indent & WHITE == 0 && (indent & LEVEL_MASK) < (next_indent & LEVEL_MASK) {
            level |= HEADER;
        }
        previous_quote = quote;
        document.set_level(line, if compact { level } else { level & !WHITE });
        indent = next_indent;
        line = next;
    }
}

const SCLEX_PYTHON: i32 = 2;
const SC_LINE_END_TYPE_UNICODE: i32 = 1;

const WORD_LISTS: &[&CStr] = &[c"Keywords", c"Highlighted identifiers"];

const STYLE_SUBABLE: &[u8] = &[IDENTIFIER as u8];

static LEXICAL_CLASSES: [LexicalClass; 21] = [
    LexicalClass::new(0, c"SCE_P_DEFAULT", c"default", c"White space"),
    LexicalClass::new(1, c"SCE_P_COMMENTLINE", c"comment line", c"Comment"),
    LexicalClass::new(2, c"SCE_P_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(3, c"SCE_P_STRING", c"literal string", c"String"),
    LexicalClass::new(4, c"SCE_P_CHARACTER", c"literal string", c"Single quoted string"),
    LexicalClass::new(5, c"SCE_P_WORD", c"keyword", c"Keyword"),
    LexicalClass::new(6, c"SCE_P_TRIPLE", c"literal string", c"Triple quotes"),
    LexicalClass::new(7, c"SCE_P_TRIPLEDOUBLE", c"literal string", c"Triple double quotes"),
    LexicalClass::new(8, c"SCE_P_CLASSNAME", c"identifier", c"Class name definition"),
    LexicalClass::new(9, c"SCE_P_DEFNAME", c"identifier", c"Function or method name definition"),
    LexicalClass::new(10, c"SCE_P_OPERATOR", c"operator", c"Operators"),
    LexicalClass::new(11, c"SCE_P_IDENTIFIER", c"identifier", c"Identifiers"),
    LexicalClass::new(12, c"SCE_P_COMMENTBLOCK", c"comment", c"Comment-blocks"),
    LexicalClass::new(13, c"SCE_P_STRINGEOL", c"error literal string", c"End of line where string is not closed"),
    LexicalClass::new(14, c"SCE_P_WORD2", c"identifier", c"Highlighted identifiers"),
    LexicalClass::new(15, c"SCE_P_DECORATOR", c"preprocessor", c"Decorators"),
    LexicalClass::new(16, c"SCE_P_FSTRING", c"literal string interpolated", c"F-String"),
    LexicalClass::new(17, c"SCE_P_FCHARACTER", c"literal string interpolated", c"Single quoted f-string"),
    LexicalClass::new(18, c"SCE_P_FTRIPLE", c"literal string interpolated", c"Triple quoted f-string"),
    LexicalClass::new(19, c"SCE_P_FTRIPLEDOUBLE", c"literal string interpolated", c"Triple double quoted f-string"),
    LexicalClass::new(20, c"SCE_P_ATTRIBUTE", c"identifier", c"Attribute of identifier"),
];

/// Lexilla's `OptionsPython`.
struct Options {
    whinge_level: i32,
    base2or8_literals: bool,
    strings_u: bool,
    strings_b: bool,
    strings_f: bool,
    strings_t: bool,
    strings_over_newline: bool,
    keywords2_no_sub_identifiers: bool,
    fold: bool,
    fold_quotes: bool,
    fold_compact: bool,
    unicode_identifiers: bool,
    identifier_attributes: i32,
    decorator_attributes: i32,
    pep701_strings_f: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            whinge_level: 0,
            base2or8_literals: true,
            strings_u: true,
            strings_b: true,
            strings_f: true,
            strings_t: true,
            strings_over_newline: false,
            keywords2_no_sub_identifiers: false,
            fold: false,
            fold_quotes: false,
            fold_compact: false,
            unicode_identifiers: true,
            identifier_attributes: 0,
            decorator_attributes: 0,
            pep701_strings_f: true,
        }
    }
}

/// Lexilla's `OptionSetPython`.
fn option_set() -> OptionSet<Options> {
    let mut set = OptionSet::new();
    set.define_int(
        "tab.timmy.whinge.level",
        |o: &mut Options| &mut o.whinge_level,
        "For Python code, checks whether indenting is consistent. \
         The default, 0 turns off indentation checking, \
         1 checks whether each line is potentially inconsistent with the previous line, \
         2 checks whether any space characters occur before a tab character in the indentation, \
         3 checks whether any spaces are in the indentation, and \
         4 checks for any tab characters in the indentation. \
         1 is a good level to use.",
    );
    set.define_bool(
        "lexer.python.literals.binary",
        |o: &mut Options| &mut o.base2or8_literals,
        "Set to 0 to not recognise Python 3 binary and octal literals: 0b1011 0o712.",
    );
    set.define_bool(
        "lexer.python.strings.u",
        |o: &mut Options| &mut o.strings_u,
        "Set to 0 to not recognise Python Unicode literals u\"x\" as used before Python 3.",
    );
    set.define_bool(
        "lexer.python.strings.b",
        |o: &mut Options| &mut o.strings_b,
        "Set to 0 to not recognise Python 3 bytes literals b\"x\".",
    );
    set.define_bool(
        "lexer.python.strings.f",
        |o: &mut Options| &mut o.strings_f,
        "Set to 0 to not recognise Python 3.6 f-string literals f\"var={var}\".",
    );
    set.define_bool(
        "lexer.python.strings.f.pep.701",
        |o: &mut Options| &mut o.pep701_strings_f,
        "Set to 0 to use pre-PEP 701 / Python 3.12 f-string lexing.",
    );
    set.define_bool(
        "lexer.python.strings.t",
        |o: &mut Options| &mut o.strings_t,
        "Set to 0 to not recognise Python 3.14 t-string literals t\"var={var}\".",
    );
    set.define_bool(
        "lexer.python.strings.over.newline",
        |o: &mut Options| &mut o.strings_over_newline,
        "Set to 1 to allow strings to span newline characters.",
    );
    set.define_bool(
        "lexer.python.keywords2.no.sub.identifiers",
        |o: &mut Options| &mut o.keywords2_no_sub_identifiers,
        "When enabled, it will not style keywords2 items that are used as a sub-identifier. \
         Example: when set, will not highlight \"foo.open\" when \"open\" is a keywords2 item.",
    );
    set.define_bool("fold", |o: &mut Options| &mut o.fold, "");
    set.define_bool(
        "fold.quotes.python",
        |o: &mut Options| &mut o.fold_quotes,
        "This option enables folding multi-line quoted strings when using the Python lexer.",
    );
    set.define_bool("fold.compact", |o: &mut Options| &mut o.fold_compact, "");
    set.define_bool(
        "lexer.python.unicode.identifiers",
        |o: &mut Options| &mut o.unicode_identifiers,
        "Set to 0 to not recognise Python 3 Unicode identifiers.",
    );
    set.define_int(
        "lexer.python.identifier.attributes",
        |o: &mut Options| &mut o.identifier_attributes,
        "Set to 1 to recognise Python identifier attributes.",
    );
    set.define_int(
        "lexer.python.decorator.attributes",
        |o: &mut Options| &mut o.decorator_attributes,
        "Set to 1 to recognise Python decorator attributes.",
    );
    set.define_word_list_sets(WORD_LISTS);
    set
}

/// Lexilla's `LexerPython`. The f-string expression states at line ends
/// live in `state` between calls.
struct LexerPython {
    keywords: WordList,
    keywords2: WordList,
    options: Options,
    option_set: OptionSet<Options>,
    sub_styles: SubStyles,
    state: *mut c_void,
}

impl Drop for LexerPython {
    fn drop(&mut self) {
        unsafe { notex_python_state_free(self.state) };
    }
}

impl lexer::Lexer for LexerPython {
    fn property_names(&mut self) -> *const c_char {
        self.option_set.property_names()
    }
    fn property_type(&mut self, name: &[u8]) -> i32 {
        self.option_set.property_type(name)
    }
    fn describe_property(&mut self, name: &[u8]) -> *const c_char {
        self.option_set.describe_property(name)
    }
    fn property_set(&mut self, key: &[u8], value: &[u8]) -> Position {
        if self.option_set.property_set(&mut self.options, key, value) { 0 } else { -1 }
    }
    fn property_get(&mut self, key: &[u8]) -> *const c_char {
        self.option_set.property_get(key)
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        self.option_set.describe_word_list_sets()
    }
    fn word_list_set(&mut self, n: i32, list: &[u8]) -> Position {
        let words = match n {
            0 => &mut self.keywords,
            1 => &mut self.keywords2,
            _ => return -1,
        };
        if words.set(list, false) { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, initial: i32, document: *mut IDocument) {
        if !valid_range(start, length, NativeDocument(document).length()) {
            return;
        }
        let mut call = LexCall {
            accessor: unsafe { Accessor::new(document, std::ptr::null()) },
            keywords: &self.keywords,
            highlighted: &self.keywords2,
            identifiers: self.sub_styles.classifier(IDENTIFIER),
            context: None,
        };
        let options = &self.options;
        let flags = u32::from(options.strings_u)
            | (u32::from(options.strings_b) << 1)
            | (u32::from(options.strings_f) << 2)
            | (u32::from(options.strings_t) << 3)
            | (u32::from(options.strings_over_newline) << 4)
            | (u32::from(options.keywords2_no_sub_identifiers) << 5)
            | (u32::from(options.unicode_identifiers) << 6)
            | (u32::from(options.base2or8_literals) << 7)
            | (u32::from(options.pep701_strings_f) << 8);
        let start = start as isize;
        unsafe {
            notex_python_lex(
                (&mut call as *mut LexCall).cast(),
                start,
                start + length,
                initial,
                &mut self.state,
                flags,
                options.whinge_level,
                options.identifier_attributes,
                options.decorator_attributes,
            )
        };
    }
    fn fold(&mut self, start: usize, length: Position, _initial: i32, document: *mut IDocument) {
        if !self.options.fold || !valid_range(start, length, NativeDocument(document).length()) {
            return;
        }
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let start = start as isize;
        unsafe {
            notex_python_fold(
                (&mut styler as *mut Accessor).cast(),
                start,
                start + length,
                self.options.fold_quotes,
                self.options.fold_compact,
            )
        };
    }
    fn line_end_types_supported(&mut self) -> i32 {
        SC_LINE_END_TYPE_UNICODE
    }
    fn allocate_sub_styles(&mut self, style_base: i32, number_styles: i32) -> i32 {
        self.sub_styles.allocate(style_base, number_styles)
    }
    fn sub_styles_start(&mut self, style_base: i32) -> i32 {
        self.sub_styles.start(style_base)
    }
    fn sub_styles_length(&mut self, style_base: i32) -> i32 {
        self.sub_styles.length(style_base)
    }
    fn style_from_sub_style(&mut self, sub_style: i32) -> i32 {
        self.sub_styles.base_style(sub_style)
    }
    fn primary_style_from_style(&mut self, style: i32) -> i32 {
        style
    }
    fn free_sub_styles(&mut self) {
        self.sub_styles.free();
    }
    fn set_identifiers(&mut self, style: i32, identifiers: Option<&[u8]>) {
        self.sub_styles.set_identifiers(style, identifiers, false);
    }
    fn distance_to_secondary_styles(&mut self) -> i32 {
        0
    }
    fn get_sub_style_bases(&mut self) -> *const c_char {
        self.sub_styles.bases()
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"python".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_PYTHON
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerPython {
        keywords: WordList::default(),
        keywords2: WordList::default(),
        options: Options::default(),
        option_set: option_set(),
        sub_styles: SubStyles::new(STYLE_SUBABLE),
        state: std::ptr::null_mut(),
    }))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_PYTHON,
    name: c"python",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
