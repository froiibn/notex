//! HTML, XML and embedded-script lexing.
//! Ported from lexilla/lexers/LexHTML.cxx under lexilla/License.txt.

#[path = "html_lexer_markup.rs"]
mod markup;

use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{self, LexicalClass, into_raw},
    module::{Create, LexerModule},
    option_set::OptionSet,
    sub_styles::{SubStyles, WordClassifier},
    word_list::WordList,
};
use std::ffi::{CStr, c_char, c_void};

const TAG: i32 = 1;
const TAG_UNKNOWN: i32 = 2;
const ATTRIBUTE: i32 = 3;
const ATTRIBUTE_UNKNOWN: i32 = 4;
const NUMBER: i32 = 5;
const SGML_DEFAULT: i32 = 21;
const SGML_BLOCK_DEFAULT: i32 = 31;

const JS: i32 = 1;
const VB: i32 = 2;
const PYTHON: i32 = 3;
const PHP: i32 = 4;
const XML: i32 = 5;
const SCRIPT_TAG: i32 = 1;

const JS_NUMBER: i32 = 45;
const JS_WORD: i32 = 46;
const JS_KEYWORD: i32 = 47;
const VB_COMMENT: i32 = 72;
const VB_NUMBER: i32 = 73;
const VB_KEYWORD: i32 = 74;
const VB_IDENTIFIER: i32 = 76;
const PYTHON_NUMBER: i32 = 93;
const PYTHON_KEYWORD: i32 = 96;
const PYTHON_CLASS: i32 = 99;
const PYTHON_FUNCTION: i32 = 100;
const PYTHON_IDENTIFIER: i32 = 102;
const PHP_DEFAULT: i32 = 118;
const PHP_DQ_STRING: i32 = 119;
const PHP_SQ_STRING: i32 = 120;
const PHP_KEYWORD: i32 = 121;
const PHP_NUMBER: i32 = 122;
const PHP_VARIABLE: i32 = 123;
const PHP_COMMENT: i32 = 124;
const PHP_LINE_COMMENT: i32 = 125;
const PHP_STRING_VARIABLE: i32 = 126;
const PHP_OPERATOR: i32 = 127;
const PHP_COMPLEX_VARIABLE: i32 = 104;

// Document and word list access on the Rust lexer runtime: a styler is an
// [`Accessor`], a keyword list a [`WordList`] and a classifier a
// [`WordClassifier`].
unsafe fn styler<'a>(styler: *mut c_void) -> &'a mut Accessor {
    unsafe { &mut *styler.cast::<Accessor>() }
}

unsafe fn notex_html_keyword(words: *const c_void, text: *const u8, length: usize) -> i32 {
    let text = unsafe { std::slice::from_raw_parts(text, length) };
    i32::from(unsafe { &*words.cast::<WordList>() }.in_list(text))
}

unsafe fn notex_html_has_keywords(words: *const c_void) -> i32 {
    i32::from(!unsafe { &*words.cast::<WordList>() }.is_empty())
}

unsafe fn notex_html_substyle(classifier: *const c_void, text: *const u8, length: usize) -> i32 {
    let text = unsafe { std::slice::from_raw_parts(text, length) };
    unsafe { &*classifier.cast::<WordClassifier>() }.value_for(text)
}

unsafe fn notex_html_byte(doc: *mut c_void, position: isize, fallback: i32) -> i32 {
    i32::from(unsafe { styler(doc) }.safe_get_char_at(position, fallback as u8))
}

unsafe fn notex_html_char_at(doc: *mut c_void, position: isize) -> i32 {
    unsafe { notex_html_byte(doc, position, i32::from(b' ')) }
}

unsafe fn notex_html_match(doc: *mut c_void, position: isize, text: *const c_char) -> i32 {
    let text = unsafe { CStr::from_ptr(text) }.to_bytes();
    i32::from(unsafe { styler(doc) }.matches(position, text))
}

unsafe fn notex_html_colour(doc: *mut c_void, end: isize, style: i32) {
    unsafe { styler(doc) }.colour_to(end as usize, style);
}

unsafe fn notex_html_start(doc: *mut c_void, start: isize) {
    let styler = unsafe { styler(doc) };
    styler.start_at(start as usize);
    styler.start_segment(start as usize);
}

unsafe fn notex_html_flush(doc: *mut c_void) {
    unsafe { styler(doc) }.flush();
}

unsafe fn notex_html_segment(doc: *mut c_void) -> isize {
    unsafe { styler(doc) }.get_start_segment() as isize
}

unsafe fn notex_html_style(doc: *mut c_void, position: isize) -> i32 {
    unsafe { styler(doc) }.style_index_at(position)
}

unsafe fn notex_html_get_line(doc: *mut c_void, position: isize) -> isize {
    unsafe { styler(doc) }.get_line(position)
}

unsafe fn notex_html_line_start(doc: *mut c_void, line: isize) -> isize {
    unsafe { styler(doc) }.line_start(line)
}

unsafe fn notex_html_get_line_state(doc: *mut c_void, line: isize) -> i32 {
    unsafe { styler(doc) }.get_line_state(line)
}

unsafe fn notex_html_set_line_state(doc: *mut c_void, line: isize, state: i32) {
    unsafe { styler(doc) }.set_line_state(line, state);
}

unsafe fn notex_html_get_level(doc: *mut c_void, line: isize) -> i32 {
    unsafe { styler(doc) }.level_at(line)
}

unsafe fn notex_html_set_level(doc: *mut c_void, line: isize, level: i32) {
    unsafe { styler(doc) }.set_level(line, level);
}

unsafe fn notex_html_range(doc: *mut c_void, start: isize, end: isize, output: *mut u8, capacity: usize) -> usize {
    let styler = unsafe { styler(doc) };
    let length = end.min(styler.length()) - start;
    if start < 0 || length <= 0 {
        return 0;
    }
    let count = (length as usize).min(capacity);
    unsafe { styler.multi_byte_access().get_char_range(output, start, count as isize) };
    count
}

unsafe fn notex_html_is_lead(doc: *mut c_void, ch: i32) -> i32 {
    i32::from(unsafe { styler(doc) }.is_lead_byte(ch as u8))
}

struct Styles {
    keywords: *const c_void,
    classifier: *const c_void,
}

impl Styles {
    fn keyword(&self, text: &[u8]) -> bool {
        unsafe { notex_html_keyword(self.keywords, text.as_ptr(), text.len()) != 0 }
    }

    fn has_keywords(&self) -> bool {
        unsafe { notex_html_has_keywords(self.keywords) != 0 }
    }

    fn substyle(&self, text: &[u8]) -> Option<i32> {
        let style = unsafe { notex_html_substyle(self.classifier, text.as_ptr(), text.len()) };
        (style >= 0).then_some(style)
    }
}

fn starts_with_number(text: &[u8]) -> bool {
    text.first().is_some_and(u8::is_ascii_digit)
        || (text.first() == Some(&b'.') && text.get(1).is_some_and(u8::is_ascii_digit))
}

fn line_state(mode: i32, asp: i32, client: i32, prior: i32, sgml: i32) -> i32 {
    (mode & 3) | ((asp & 15) << 4) | ((client & 15) << 8) | ((prior & 255) << 12) | (sgml << 21)
}

fn is_string_style(state: i32) -> bool {
    matches!(
        state,
        48..=49 | 52..=53 | 63..=64 | 67..=68 | 75 | 85 | 94..=95 | 97..=98
            | 109..=110 | 112..=113 | 104 | 119..=120 | 126
    )
}

#[expect(clippy::too_many_arguments, reason = "Native adapter keeps pointer ownership and call arguments explicit")]
fn fold_script(
    styler: *mut c_void,
    at: isize,
    end: isize,
    script: i32,
    state: i32,
    level: i32,
    ch: i32,
    next: i32,
    after: i32,
    fold_comment: bool,
    mako: bool,
) -> i32 {
    let byte = |ch| u8::try_from(ch).ok();
    let ch = byte(ch);
    let next = byte(next);
    let after = byte(after);
    let at_byte = |position| byte(unsafe { notex_html_char_at(styler, position) });
    match script {
        JS | PHP => {
            let block_comment = matches!(state, 42 | 44 | 124);
            let line_comment = matches!(state, 43 | 125);
            if block_comment || line_comment || is_string_style(state) {
                return level
                    - i32::from(
                        block_comment && fold_comment && ch == Some(b'*') && next == Some(b'/'),
                    );
            }
            match ch {
                Some(b'#') => {
                    let mut at = at + 1;
                    while at < end && matches!(at_byte(at), Some(b' ' | b'\t')) {
                        at += 1;
                    }
                    let matches = |word: &std::ffi::CStr| unsafe {
                        notex_html_match(styler, at, word.as_ptr()) != 0
                    };
                    if matches(c"region") || matches(c"if") {
                        level + 1
                    } else {
                        level - i32::from(matches(c"end"))
                    }
                }
                Some(b'{') => level + 1,
                Some(b'}') => level - 1,
                Some(b'/') if fold_comment && next == Some(b'*') => level + 1,
                _ => level,
            }
        }
        PYTHON if state != 92 && !mako => {
            let next_crlf = next == Some(b'\r') && after == Some(b'\n');
            if ch == Some(b':') && (next == Some(b'\n') || next_crlf) {
                return level + 1;
            }
            if ch == Some(b'\n') && next != Some(b'\n') && !next_crlf {
                const TAB_WIDTH: i32 = 8;
                let mut indent = (level & !0x400).saturating_mul(TAB_WIDTH);
                let mut at = at + 1;
                while indent > 0 {
                    match at_byte(at) {
                        Some(b'\t') => indent -= TAB_WIDTH,
                        Some(b' ') => indent -= 1,
                        _ => break,
                    }
                    at += 1;
                }
                if indent > 0 {
                    return level - (indent / TAB_WIDTH + i32::from(indent % TAB_WIDTH != 0));
                }
            }
            level
        }
        _ => level,
    }
}

fn script_indicator(text: &[u8], previous: i32, asp: i32) -> i32 {
    let contains = |needle: &[u8]| text.windows(needle.len()).any(|part| part == needle);
    for (token, script) in [
        (&b"java"[..], JS),
        (b"vb", VB),
        (b"python", PYTHON),
        (b"ecma", JS),
        (b"module", JS),
        (b"php", PHP),
        (b"c#", JS),
        (b"script", JS),
        (b"server", asp),
    ] {
        if contains(token) {
            return script;
        }
    }
    if let Some(at) = text.windows(3).position(|part| part == b"xml")
        && text[..at]
            .iter()
            .all(|ch| matches!(ch, b'\t'..=b'\r' | b' '))
    {
        return XML;
    }
    previous
}

fn instruction(text: &[u8], allow_php: i32, state: i32, is_xml: bool) -> i32 {
    if allow_php != 0 {
        if text == b"php" {
            return 4;
        }
        if text.first() == Some(&b'=') {
            return 3;
        }
    }
    if is_xml || text == b"xml" {
        return i32::from(matches!(state, 0 | SGML_BLOCK_DEFAULT));
    }
    if allow_php == 2 { 2 } else { 0 }
}

fn classify_tag(text: &[u8], styles: &Styles, is_xml: bool) -> i32 {
    if text.first() == Some(&b'!') {
        return SGML_DEFAULT;
    }
    if !styles.has_keywords()
        || styles.keyword(text)
        || (!is_xml && text.first().is_some_and(u8::is_ascii_alphabetic) && text.contains(&b'-'))
    {
        TAG
    } else {
        styles.substyle(text).unwrap_or(TAG_UNKNOWN)
    }
}

fn classify_attribute(text: &[u8], styles: &Styles, tag: &[u8], mode: i32) -> (i32, bool) {
    let language = mode == SCRIPT_TAG && matches!(text, b"type" | b"language" | b"runat");
    (attribute_style(text, styles, tag), language)
}

fn attribute_style(text: &[u8], styles: &Styles, tag: &[u8]) -> i32 {
    if text
        .first()
        .is_some_and(|ch| ch.is_ascii_digit() || matches!(ch, b'.' | b'-' | b'#'))
    {
        return NUMBER;
    }
    if styles.keyword(text) {
        return ATTRIBUTE;
    }
    if let Some(style) = styles.substyle(text) {
        return style;
    }
    let mut qualified = Vec::new();
    qualified.extend_from_slice(tag);
    qualified.push(b'.');
    qualified.extend_from_slice(text);
    styles.substyle(&qualified).unwrap_or_else(|| {
        if styles.has_keywords() {
            ATTRIBUTE_UNKNOWN
        } else {
            ATTRIBUTE
        }
    })
}

fn classify_word(text: &[u8], previous: &[u8], styles: &Styles, script: i32, mako: bool) -> i32 {
    let (number, keyword, identifier) = match script {
        JS => {
            if starts_with_number(text) {
                return JS_NUMBER;
            }
            (JS_NUMBER, JS_KEYWORD, JS_WORD)
        }
        VB => {
            if text.first() == Some(&b'.') {
                return VB_NUMBER;
            }
            if text == b"rem" && styles.keyword(text) {
                return VB_COMMENT;
            }
            (VB_NUMBER, VB_KEYWORD, VB_IDENTIFIER)
        }
        PYTHON => {
            if previous == b"class" {
                return PYTHON_CLASS;
            }
            if previous == b"def" {
                return PYTHON_FUNCTION;
            }
            (PYTHON_NUMBER, PYTHON_KEYWORD, PYTHON_IDENTIFIER)
        }
        PHP => {
            if starts_with_number(text) {
                return PHP_NUMBER;
            }
            (PHP_NUMBER, PHP_KEYWORD, PHP_DEFAULT)
        }
        _ => return 0,
    };
    if text.first().is_some_and(u8::is_ascii_digit) {
        number
    } else if styles.keyword(text) || (script == PYTHON && mako && text == b"block") {
        keyword
    } else {
        styles.substyle(text).unwrap_or(identifier)
    }
}

const BASE_MASK: u16 = 3;
const BASE_10: u16 = 0;
const BASE_2: u16 = 1;
const BASE_8: u16 = 2;
const BASE_16: u16 = 3;

const DECIMAL_PART: u16 = 1 << 2;
const EXPONENT_PART: u16 = 1 << 3;
const INVALID: u16 = 1 << 4;
const FINISHED: u16 = 1 << 5;
const LEADING_ZERO: u16 = 1 << 6;
const INVALID_OCTAL: u16 = 1 << 7;
const BETWEEN_DIGITS: u16 = 1 << 8;
const DECIMAL_CHARACTER: u16 = 1 << 9;
const EXPONENT_CHARACTER: u16 = 1 << 10;

fn digit_in_base(base: u16, ch: i32, between_digits: bool) -> bool {
    // The original tests a C string with strchr, which also finds the NUL
    // terminator. Keep its treatment of embedded NUL in numeric input.
    match ch {
        0 => true,
        95 => between_digits,
        48..=49 => true,
        50..=55 => base != BASE_2,
        56..=57 => matches!(base, BASE_10 | BASE_16),
        65..=70 | 97..=102 => base == BASE_16,
        _ => false,
    }
}

fn php_word(ch: i32) -> bool {
    ch > 0x7f || u8::try_from(ch).is_ok_and(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
}

fn php_word_start(ch: i32) -> bool {
    php_word(ch) && !matches!(ch, 48..=57)
}

struct PhpDelimiter {
    start: isize,
    end: isize,
    last: isize,
    simple: i32,
}

fn php_delimiter(styler: *mut c_void, start: isize, end: isize) -> PhpDelimiter {
    let byte = |at| unsafe { notex_html_char_at(styler, at) as i8 as i32 };
    let eol = |ch| matches!(ch, 10 | 13);
    let failure = PhpDelimiter {
        start: 0,
        end: 0,
        last: start - 1,
        simple: 0,
    };
    let mut at = start;
    while at < end && matches!(byte(at), 32 | 9) {
        at += 1;
    }
    let ch = byte(at);
    let quote = if php_word_start(ch) {
        None
    } else if matches!(ch, 39 | 34) && php_word_start(byte(at + 1)) {
        at += 1;
        Some(ch)
    } else {
        return failure;
    };
    let first = at;
    at += 1;
    while at < end && !eol(byte(at)) {
        let ch = byte(at);
        if let Some(delimiter) = quote
            && !php_word(ch)
        {
            if ch == delimiter && eol(byte(at + 1)) {
                return PhpDelimiter {
                    start: first,
                    end: at,
                    last: at,
                    simple: i32::from(delimiter == i32::from(b'\'')),
                };
            }
            return failure;
        }
        at += 1;
    }
    if quote.is_some() {
        return failure;
    }
    PhpDelimiter {
        start: first,
        end: at,
        last: at - 1,
        simple: 0,
    }
}

fn check_number(state: &mut u16, ch: i32, next: i32) -> bool {
    let base = *state & BASE_MASK;
    let between = *state & BETWEEN_DIGITS != 0;
    let ch_byte = u8::try_from(ch).ok();
    if digit_in_base(base, ch, between) {
        if *state & LEADING_ZERO != 0 && !digit_in_base(BASE_8, ch, between) {
            *state |= INVALID_OCTAL;
        }
        *state &= !(BETWEEN_DIGITS | DECIMAL_CHARACTER | EXPONENT_CHARACTER);
        if ch_byte != Some(b'_') {
            *state |= BETWEEN_DIGITS;
        }
    } else if ch_byte == Some(b'_') {
        *state = (*state | INVALID) & !(BETWEEN_DIGITS | DECIMAL_CHARACTER);
    } else if base == BASE_10
        && ch_byte == Some(b'.')
        && (*state & (DECIMAL_PART | EXPONENT_PART) == 0 || digit_in_base(BASE_10, next, between))
    {
        if !between || *state & (DECIMAL_PART | EXPONENT_PART) != 0 {
            *state |= INVALID;
        }
        *state =
            (*state | DECIMAL_PART | DECIMAL_CHARACTER) & !(BETWEEN_DIGITS | EXPONENT_CHARACTER);
    } else if base == BASE_10 && matches!(ch_byte, Some(b'e' | b'E')) {
        if *state & (BETWEEN_DIGITS | DECIMAL_CHARACTER) == 0 || *state & EXPONENT_PART != 0 {
            *state |= INVALID;
        }
        *state =
            (*state | EXPONENT_PART | EXPONENT_CHARACTER) & !(BETWEEN_DIGITS | DECIMAL_CHARACTER);
    } else if base == BASE_10
        && matches!(ch_byte, Some(b'-' | b'+'))
        && *state & EXPONENT_CHARACTER != 0
    {
        if !digit_in_base(BASE_10, next, between) {
            *state |= INVALID;
        }
        *state &= !(BETWEEN_DIGITS | DECIMAL_CHARACTER);
    } else if php_word(ch) {
        *state = (*state | INVALID) & !(BETWEEN_DIGITS | DECIMAL_CHARACTER | EXPONENT_CHARACTER);
    } else {
        if *state & (BETWEEN_DIGITS | DECIMAL_CHARACTER) == 0 {
            *state |= INVALID;
        }
        *state |= FINISHED;
        if base == BASE_10 && *state & (LEADING_ZERO | DECIMAL_PART | EXPONENT_PART) == LEADING_ZERO
        {
            *state = (*state & !BASE_MASK) | BASE_8;
            if *state & INVALID_OCTAL != 0 {
                *state |= INVALID;
            }
        }
    }
    *state & FINISHED != 0
}

fn init_number(state: &mut u16, ch: i32, next: i32, after: i32) -> bool {
    *state = BASE_10;
    if ch == i32::from(b'.') && digit_in_base(BASE_10, next, false) {
        *state |= DECIMAL_PART | BETWEEN_DIGITS;
    } else if ch == i32::from(b'0')
        && let Some(base) = match u8::try_from(next).ok() {
            Some(b'b' | b'B') => Some(BASE_2),
            Some(b'o' | b'O') => Some(BASE_8),
            Some(b'x' | b'X') => Some(BASE_16),
            _ => None,
        }
    {
        *state = base;
    } else if digit_in_base(BASE_10, ch, false) {
        if ch == i32::from(b'0') {
            *state |= LEADING_ZERO;
        }
        *state |= BETWEEN_DIGITS;
        if check_number(state, next, after) && *state & LEADING_ZERO != 0 {
            *state &= !BASE_MASK;
        }
    } else {
        return false;
    }
    true
}

#[repr(C)]
struct PhpCursor {
    position: isize,
    range_end: isize,
    state: i32,
    style_to_print: i32,
    fold_level: i32,
    previous: i32,
    current: i32,
    next: i32,
    after: i32,
    first_visible: i32,
    fold_heredoc: i32,
    number: u16,
}

struct PhpDocument<'a> {
    styler: *mut c_void,
    delimiter: &'a mut Vec<u8>,
}

impl PhpDocument<'_> {
    fn colour(&self, end: isize, style: i32) {
        unsafe { notex_html_colour(self.styler, end, style) };
    }

    fn quote(&self) -> Option<u8> {
        match self.delimiter.as_slice() {
            [quote @ (b'"' | b'\'')] => Some(*quote),
            _ => None,
        }
    }

    fn save_quote(&mut self, quote: u8) {
        self.delimiter.clear();
        self.delimiter.push(quote);
    }

    fn heredoc(&mut self, cursor: &mut PhpCursor) {
        let parsed = php_delimiter(self.styler, cursor.position + 3, cursor.range_end);
        cursor.position = parsed.last;
        *self.delimiter = markup::range(self.styler, parsed.start, parsed.end, false);
        if !self.delimiter.is_empty() {
            cursor.state = if parsed.simple != 0 {
                PHP_SQ_STRING
            } else {
                PHP_DQ_STRING
            };
            cursor.fold_level += i32::from(cursor.fold_heredoc != 0);
        }
    }

    fn check_end_delimiter(&self, cursor: &mut PhpCursor) {
        let len = self.delimiter.len() as isize;
        if !self.delimiter.iter().enumerate().all(|(i, &expected)| {
            (unsafe { notex_html_char_at(self.styler, cursor.position + i as isize) }) as u8
                == expected
        }) {
            return;
        }
        if self.quote() == Some(b'"') {
            self.colour(cursor.position, cursor.style_to_print);
            cursor.state = PHP_DEFAULT;
        } else if cursor.first_visible != 0
            && !php_word(unsafe {
                notex_html_char_at(self.styler, cursor.position + len) as i8 as i32
            })
        {
            // Retain the native range-end expression, including the behavior
            // when an incremental lex ends inside the closing delimiter.
            cursor.position += if cursor.position + len < cursor.range_end {
                len
            } else {
                cursor.range_end
            } - 1;
            self.colour(cursor.position, cursor.style_to_print);
            cursor.state = PHP_DEFAULT;
            cursor.fold_level -= i32::from(cursor.fold_heredoc != 0);
        }
    }

    // Returns true when the current input started another lexeme. The native
    // operator path deliberately retains an operator state over unstyled bytes.
    fn transition(&mut self, cursor: &mut PhpCursor) -> bool {
        let ch = u8::try_from(cursor.current).ok();
        let next = u8::try_from(cursor.next).ok();
        match ch {
            Some(b'/') if next == Some(b'*') => {
                cursor.position += 1;
                cursor.state = PHP_COMMENT;
            }
            Some(b'/') if next == Some(b'/') => {
                cursor.position += 1;
                cursor.state = PHP_LINE_COMMENT;
            }
            Some(b'#') if next != Some(b'[') => cursor.state = PHP_LINE_COMMENT,
            Some(b'"') => {
                cursor.state = PHP_DQ_STRING;
                self.save_quote(b'"');
            }
            Some(b'<') if next == Some(b'<') && cursor.after == i32::from(b'<') => {
                self.heredoc(cursor);
            }
            Some(b'\'') => {
                cursor.state = PHP_SQ_STRING;
                self.save_quote(b'\'');
            }
            Some(b'$') if php_word_start(cursor.next) || next == Some(b'$') => {
                cursor.state = PHP_VARIABLE;
            }
            Some(ch) if b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&ch) => {
                cursor.state = PHP_OPERATOR;
            }
            _ => return false,
        }
        true
    }

    fn paint_number(&self, cursor: &mut PhpCursor) {
        let style = if cursor.number & INVALID != 0 {
            PHP_DEFAULT
        } else {
            PHP_NUMBER
        };
        self.colour(cursor.position, style);
        cursor.state = PHP_DEFAULT;
    }
}

fn php_step(mut doc: PhpDocument<'_>, styles: Styles, segment: isize, cursor: &mut PhpCursor) {
    let ch = u8::try_from(cursor.current).ok();
    let prev = u8::try_from(cursor.previous).ok();
    let next = u8::try_from(cursor.next).ok();
    let colour_to_here = |cursor: &mut PhpCursor, next_state| {
        doc.colour(cursor.position, cursor.style_to_print);
        cursor.state = next_state;
    };
    match cursor.state {
        PHP_KEYWORD if !php_word(cursor.current) => {
            let word = markup::range(doc.styler, segment, cursor.position, true);
            doc.colour(
                cursor.position - 1,
                classify_word(&word, &[], &styles, PHP, false),
            );
            if !doc.transition(cursor) {
                cursor.state = PHP_DEFAULT;
            }
        }
        PHP_NUMBER => {
            if check_number(&mut cursor.number, cursor.next, cursor.after) {
                doc.paint_number(cursor);
            }
        }
        PHP_VARIABLE if !php_word(cursor.next) => {
            doc.colour(cursor.position, PHP_VARIABLE);
            cursor.state = PHP_DEFAULT;
        }
        PHP_COMMENT if ch == Some(b'/') && prev == Some(b'*') => {
            colour_to_here(cursor, PHP_DEFAULT);
        }
        PHP_LINE_COMMENT if matches!(ch, Some(b'\r' | b'\n')) => {
            doc.colour(cursor.position - 1, cursor.style_to_print);
            cursor.state = PHP_DEFAULT;
        }
        PHP_DQ_STRING => {
            if ch == Some(b'\\') && (matches!(next, Some(b'$' | b'{')) || doc.quote() == Some(b'"'))
            {
                cursor.position += 1;
            } else if matches!(
                (ch, next),
                (Some(b'{'), Some(b'$')) | (Some(b'$'), Some(b'{'))
            ) && php_word_start(cursor.after)
            {
                doc.colour(cursor.position - 1, cursor.style_to_print);
                cursor.state = PHP_COMPLEX_VARIABLE;
            } else if ch == Some(b'$') && php_word_start(cursor.next) {
                doc.colour(cursor.position - 1, cursor.style_to_print);
                cursor.state = PHP_STRING_VARIABLE;
            } else {
                doc.check_end_delimiter(cursor);
            }
        }
        PHP_SQ_STRING => {
            if doc.quote() == Some(b'\'') {
                if ch == Some(b'\\') {
                    cursor.position += 1;
                } else if ch == Some(b'\'') {
                    colour_to_here(cursor, PHP_DEFAULT);
                }
            } else if cursor.first_visible != 0 {
                doc.check_end_delimiter(cursor);
            }
        }
        PHP_STRING_VARIABLE if !php_word(cursor.next) => colour_to_here(cursor, PHP_DQ_STRING),
        PHP_COMPLEX_VARIABLE if ch == Some(b'}') => colour_to_here(cursor, PHP_DQ_STRING),
        PHP_OPERATOR | PHP_DEFAULT => {
            doc.colour(cursor.position - 1, cursor.style_to_print);
            if init_number(
                &mut cursor.number,
                cursor.current,
                cursor.next,
                cursor.after,
            ) {
                if cursor.number & FINISHED != 0 {
                    doc.paint_number(cursor);
                } else {
                    cursor.state = PHP_NUMBER;
                }
            } else if php_word_start(cursor.current) {
                cursor.state = PHP_KEYWORD;
            } else if !doc.transition(cursor)
                && cursor.state == PHP_OPERATOR
                && matches!(ch, Some(b'\t'..=b'\r' | b' '))
            {
                cursor.state = PHP_DEFAULT;
            }
        }
        _ => {}
    }
}

const SCLEX_HTML: i32 = 4;
const SCLEX_XML: i32 = 5;
const SCLEX_PHPSCRIPT: i32 = 69;
/// `eScriptJS`.
const SCRIPT_JS: i32 = 1;
/// `AllowPHP::Question`.
const ALLOW_PHP_QUESTION: i32 = 2;

const SCE_HB_WORD: i32 = VB_KEYWORD;
const SCE_HP_WORD: i32 = PYTHON_KEYWORD;
const SCE_HPHP_WORD: i32 = PHP_KEYWORD;

const HTML_WORD_LISTS: &[&CStr] = &[
    c"HTML elements and attributes",
    c"JavaScript keywords",
    c"VBScript keywords",
    c"Python keywords",
    c"PHP keywords",
    c"SGML and DTD keywords",
];

const PHPSCRIPT_WORD_LISTS: &[&CStr] = &[c"", c"", c"", c"", c"PHP keywords", c""];

const STYLE_SUBABLE: &[u8] = &[
    TAG as u8,
    ATTRIBUTE as u8,
    JS_WORD as u8,
    61, // SCE_HJA_WORD
    SCE_HB_WORD as u8,
    SCE_HP_WORD as u8,
    SCE_HPHP_WORD as u8,
];
/// Sub-styles go from 0xC0 to 0xFF so that 0x80 to 0xBF stay contiguous.
const SUB_STYLES_HTML: i32 = 0xC0;

macro_rules! classes {
    ($($value:literal $name:literal $tags:literal $description:literal),* $(,)?) => {
        [$(LexicalClass::new($value, $name, $tags, $description)),*]
    };
}

static LEXICAL_CLASSES_HTML: [LexicalClass; 128] = classes![
    0 c"SCE_H_DEFAULT" c"default" c"Text",
    1 c"SCE_H_TAG" c"tag" c"Tags",
    2 c"SCE_H_TAGUNKNOWN" c"error tag" c"Unknown Tags",
    3 c"SCE_H_ATTRIBUTE" c"attribute" c"Attributes",
    4 c"SCE_H_ATTRIBUTEUNKNOWN" c"error attribute" c"Unknown Attributes",
    5 c"SCE_H_NUMBER" c"literal numeric" c"Numbers",
    6 c"SCE_H_DOUBLESTRING" c"literal string" c"Double quoted strings",
    7 c"SCE_H_SINGLESTRING" c"literal string" c"Single quoted strings",
    8 c"SCE_H_OTHER" c"tag operator" c"Other inside tag, including space and '='",
    9 c"SCE_H_COMMENT" c"comment" c"Comment",
    10 c"SCE_H_ENTITY" c"literal" c"Entities",
    11 c"SCE_H_TAGEND" c"tag" c"XML style tag ends '/>'",
    12 c"SCE_H_XMLSTART" c"identifier" c"XML identifier start '<?'",
    13 c"SCE_H_XMLEND" c"identifier" c"XML identifier end '?>'",
    14 c"SCE_H_SCRIPT" c"error" c"Internal state which should never be visible",
    15 c"SCE_H_ASP" c"preprocessor" c"ASP <% ... %>",
    16 c"SCE_H_ASPAT" c"preprocessor" c"ASP <%@ ... %>",
    17 c"SCE_H_CDATA" c"literal" c"CDATA",
    18 c"SCE_H_QUESTION" c"preprocessor" c"PHP",
    19 c"SCE_H_VALUE" c"literal string" c"Unquoted values",
    20 c"SCE_H_XCCOMMENT" c"comment" c"ASP.NET, JSP Comment <%-- ... --%>",
    21 c"SCE_H_SGML_DEFAULT" c"default" c"SGML tags <! ... >",
    22 c"SCE_H_SGML_COMMAND" c"preprocessor" c"SGML command",
    23 c"SCE_H_SGML_1ST_PARAM" c"preprocessor" c"SGML 1st param",
    24 c"SCE_H_SGML_DOUBLESTRING" c"literal string" c"SGML double string",
    25 c"SCE_H_SGML_SIMPLESTRING" c"literal string" c"SGML single string",
    26 c"SCE_H_SGML_ERROR" c"error" c"SGML error",
    27 c"SCE_H_SGML_SPECIAL" c"literal" c"SGML special (#XXXX type)",
    28 c"SCE_H_SGML_ENTITY" c"literal" c"SGML entity",
    29 c"SCE_H_SGML_COMMENT" c"comment" c"SGML comment",
    30 c"SCE_H_SGML_1ST_PARAM_COMMENT" c"error comment" c"SGML first parameter - lexer internal. It is an error if any text is in this style.",
    31 c"SCE_H_SGML_BLOCK_DEFAULT" c"default" c"SGML block",
    32 c"" c"predefined" c"",
    33 c"" c"predefined" c"",
    34 c"" c"predefined" c"",
    35 c"" c"predefined" c"",
    36 c"" c"predefined" c"",
    37 c"" c"predefined" c"",
    38 c"" c"predefined" c"",
    39 c"" c"predefined" c"",
    40 c"SCE_HJ_START" c"client javascript default" c"JS Start - allows eol filled background to not start on same line as SCRIPT tag",
    41 c"SCE_HJ_DEFAULT" c"client javascript default" c"JS Default",
    42 c"SCE_HJ_COMMENT" c"client javascript comment" c"JS Comment",
    43 c"SCE_HJ_COMMENTLINE" c"client javascript comment line" c"JS Line Comment",
    44 c"SCE_HJ_COMMENTDOC" c"client javascript comment documentation" c"JS Doc comment",
    45 c"SCE_HJ_NUMBER" c"client javascript literal numeric" c"JS Number",
    46 c"SCE_HJ_WORD" c"client javascript identifier" c"JS Word",
    47 c"SCE_HJ_KEYWORD" c"client javascript keyword" c"JS Keyword",
    48 c"SCE_HJ_DOUBLESTRING" c"client javascript literal string" c"JS Double quoted string",
    49 c"SCE_HJ_SINGLESTRING" c"client javascript literal string" c"JS Single quoted string",
    50 c"SCE_HJ_SYMBOLS" c"client javascript operator" c"JS Symbols",
    51 c"SCE_HJ_STRINGEOL" c"client javascript error literal string" c"JavaScript EOL",
    52 c"SCE_HJ_REGEX" c"client javascript literal regex" c"JavaScript RegEx",
    53 c"SCE_HJ_TEMPLATELITERAL" c"client javascript literal template" c"JS Template Literal",
    54 c"" c"unused" c"",
    55 c"SCE_HJA_START" c"server javascript default" c"JS Start - allows eol filled background to not start on same line as SCRIPT tag",
    56 c"SCE_HJA_DEFAULT" c"server javascript default" c"JS Default",
    57 c"SCE_HJA_COMMENT" c"server javascript comment" c"JS Comment",
    58 c"SCE_HJA_COMMENTLINE" c"server javascript comment line" c"JS Line Comment",
    59 c"SCE_HJA_COMMENTDOC" c"server javascript comment documentation" c"JS Doc comment",
    60 c"SCE_HJA_NUMBER" c"server javascript literal numeric" c"JS Number",
    61 c"SCE_HJA_WORD" c"server javascript identifier" c"JS Word",
    62 c"SCE_HJA_KEYWORD" c"server javascript keyword" c"JS Keyword",
    63 c"SCE_HJA_DOUBLESTRING" c"server javascript literal string" c"JS Double quoted string",
    64 c"SCE_HJA_SINGLESTRING" c"server javascript literal string" c"JS Single quoted string",
    65 c"SCE_HJA_SYMBOLS" c"server javascript operator" c"JS Symbols",
    66 c"SCE_HJA_STRINGEOL" c"server javascript error literal string" c"JavaScript EOL",
    67 c"SCE_HJA_REGEX" c"server javascript literal regex" c"JavaScript RegEx",
    68 c"SCE_HJA_TEMPLATELITERAL" c"server javascript literal template" c"JS Template Literal",
    69 c"" c"unused" c"",
    70 c"SCE_HB_START" c"client basic default" c"Start",
    71 c"SCE_HB_DEFAULT" c"client basic default" c"Default",
    72 c"SCE_HB_COMMENTLINE" c"client basic comment line" c"Comment",
    73 c"SCE_HB_NUMBER" c"client basic literal numeric" c"Number",
    74 c"SCE_HB_WORD" c"client basic keyword" c"KeyWord",
    75 c"SCE_HB_STRING" c"client basic literal string" c"String",
    76 c"SCE_HB_IDENTIFIER" c"client basic identifier" c"Identifier",
    77 c"SCE_HB_STRINGEOL" c"client basic literal string" c"Unterminated string",
    78 c"" c"unused" c"",
    79 c"" c"unused" c"",
    80 c"SCE_HBA_START" c"server basic default" c"Start",
    81 c"SCE_HBA_DEFAULT" c"server basic default" c"Default",
    82 c"SCE_HBA_COMMENTLINE" c"server basic comment line" c"Comment",
    83 c"SCE_HBA_NUMBER" c"server basic literal numeric" c"Number",
    84 c"SCE_HBA_WORD" c"server basic keyword" c"KeyWord",
    85 c"SCE_HBA_STRING" c"server basic literal string" c"String",
    86 c"SCE_HBA_IDENTIFIER" c"server basic identifier" c"Identifier",
    87 c"SCE_HBA_STRINGEOL" c"server basic literal string" c"Unterminated string",
    88 c"" c"unused" c"",
    89 c"" c"unused" c"",
    90 c"SCE_HP_START" c"client python default" c"Embedded Python",
    91 c"SCE_HP_DEFAULT" c"client python default" c"Embedded Python",
    92 c"SCE_HP_COMMENTLINE" c"client python comment line" c"Comment",
    93 c"SCE_HP_NUMBER" c"client python literal numeric" c"Number",
    94 c"SCE_HP_STRING" c"client python literal string" c"String",
    95 c"SCE_HP_CHARACTER" c"client python literal string character" c"Single quoted string",
    96 c"SCE_HP_WORD" c"client python keyword" c"Keyword",
    97 c"SCE_HP_TRIPLE" c"client python literal string" c"Triple quotes",
    98 c"SCE_HP_TRIPLEDOUBLE" c"client python literal string" c"Triple double quotes",
    99 c"SCE_HP_CLASSNAME" c"client python identifier" c"Class name definition",
    100 c"SCE_HP_DEFNAME" c"client python identifier" c"Function or method name definition",
    101 c"SCE_HP_OPERATOR" c"client python operator" c"Operators",
    102 c"SCE_HP_IDENTIFIER" c"client python identifier" c"Identifiers",
    103 c"" c"unused" c"",
    104 c"SCE_HPHP_COMPLEX_VARIABLE" c"server php identifier" c"PHP complex variable",
    105 c"SCE_HPA_START" c"server python default" c"ASP Python",
    106 c"SCE_HPA_DEFAULT" c"server python default" c"ASP Python",
    107 c"SCE_HPA_COMMENTLINE" c"server python comment line" c"Comment",
    108 c"SCE_HPA_NUMBER" c"server python literal numeric" c"Number",
    109 c"SCE_HPA_STRING" c"server python literal string" c"String",
    110 c"SCE_HPA_CHARACTER" c"server python literal string character" c"Single quoted string",
    111 c"SCE_HPA_WORD" c"server python keyword" c"Keyword",
    112 c"SCE_HPA_TRIPLE" c"server python literal string" c"Triple quotes",
    113 c"SCE_HPA_TRIPLEDOUBLE" c"server python literal string" c"Triple double quotes",
    114 c"SCE_HPA_CLASSNAME" c"server python identifier" c"Class name definition",
    115 c"SCE_HPA_DEFNAME" c"server python identifier" c"Function or method name definition",
    116 c"SCE_HPA_OPERATOR" c"server python operator" c"Operators",
    117 c"SCE_HPA_IDENTIFIER" c"server python identifier" c"Identifiers",
    118 c"SCE_HPHP_DEFAULT" c"server php default" c"Default",
    119 c"SCE_HPHP_HSTRING" c"server php literal string" c"Double quoted String",
    120 c"SCE_HPHP_SIMPLESTRING" c"server php literal string" c"Single quoted string",
    121 c"SCE_HPHP_WORD" c"server php keyword" c"Keyword",
    122 c"SCE_HPHP_NUMBER" c"server php literal numeric" c"Number",
    123 c"SCE_HPHP_VARIABLE" c"server php identifier" c"Variable",
    124 c"SCE_HPHP_COMMENT" c"server php comment" c"Comment",
    125 c"SCE_HPHP_COMMENTLINE" c"server php comment line" c"One line comment",
    126 c"SCE_HPHP_HSTRING_VARIABLE" c"server php literal string identifier" c"PHP variable in double quoted string",
    127 c"SCE_HPHP_OPERATOR" c"server php operator" c"PHP operator",
];

static LEXICAL_CLASSES_XML: [LexicalClass; 32] = classes![
    0 c"SCE_H_DEFAULT" c"default" c"Default",
    1 c"SCE_H_TAG" c"tag" c"Tags",
    2 c"SCE_H_TAGUNKNOWN" c"error tag" c"Unknown Tags",
    3 c"SCE_H_ATTRIBUTE" c"attribute" c"Attributes",
    4 c"SCE_H_ATTRIBUTEUNKNOWN" c"error attribute" c"Unknown Attributes",
    5 c"SCE_H_NUMBER" c"literal numeric" c"Numbers",
    6 c"SCE_H_DOUBLESTRING" c"literal string" c"Double quoted strings",
    7 c"SCE_H_SINGLESTRING" c"literal string" c"Single quoted strings",
    8 c"SCE_H_OTHER" c"tag operator" c"Other inside tag, including space and '='",
    9 c"SCE_H_COMMENT" c"comment" c"Comment",
    10 c"SCE_H_ENTITY" c"literal" c"Entities",
    11 c"SCE_H_TAGEND" c"tag" c"XML style tag ends '/>'",
    12 c"SCE_H_XMLSTART" c"identifier" c"XML identifier start '<?'",
    13 c"SCE_H_XMLEND" c"identifier" c"XML identifier end '?>'",
    14 c"" c"unused" c"",
    15 c"" c"unused" c"",
    16 c"" c"unused" c"",
    17 c"SCE_H_CDATA" c"literal" c"CDATA",
    18 c"SCE_H_QUESTION" c"preprocessor" c"Question",
    19 c"SCE_H_VALUE" c"literal string" c"Unquoted Value",
    20 c"" c"unused" c"",
    21 c"SCE_H_SGML_DEFAULT" c"default" c"SGML tags <! ... >",
    22 c"SCE_H_SGML_COMMAND" c"preprocessor" c"SGML command",
    23 c"SCE_H_SGML_1ST_PARAM" c"preprocessor" c"SGML 1st param",
    24 c"SCE_H_SGML_DOUBLESTRING" c"literal string" c"SGML double string",
    25 c"SCE_H_SGML_SIMPLESTRING" c"literal string" c"SGML single string",
    26 c"SCE_H_SGML_ERROR" c"error" c"SGML error",
    27 c"SCE_H_SGML_SPECIAL" c"literal" c"SGML special (#XXXX type)",
    28 c"SCE_H_SGML_ENTITY" c"literal" c"SGML entity",
    29 c"SCE_H_SGML_COMMENT" c"comment" c"SGML comment",
    30 c"" c"unused" c"",
    31 c"SCE_H_SGML_BLOCK_DEFAULT" c"default" c"SGML block",
];

/// Lexilla's `OptionsHTML`. The `AllowPHP` fields hold the enumeration's value.
struct OptionsHtml {
    asp_default_language: i32,
    case_sensitive: bool,
    allow_scripts: bool,
    allow_php_in_xml: i32,
    allow_php_in_html: i32,
    is_mako: bool,
    is_django: bool,
    allow_asp_in_xml: bool,
    allow_asp_in_html: bool,
    fold: bool,
    fold_html: bool,
    fold_html_preprocessor: bool,
    fold_compact: bool,
    fold_comment: bool,
    fold_heredoc: bool,
    fold_xml_at_tag_open: bool,
}

impl Default for OptionsHtml {
    fn default() -> Self {
        Self {
            asp_default_language: SCRIPT_JS,
            case_sensitive: false,
            allow_scripts: true,
            allow_php_in_xml: ALLOW_PHP_QUESTION,
            allow_php_in_html: ALLOW_PHP_QUESTION,
            is_mako: false,
            is_django: false,
            allow_asp_in_xml: true,
            allow_asp_in_html: true,
            fold: false,
            fold_html: false,
            fold_html_preprocessor: true,
            fold_compact: true,
            fold_comment: false,
            fold_heredoc: false,
            fold_xml_at_tag_open: false,
        }
    }
}

/// Lexilla's `OptionSetHTML`.
fn option_set(is_php_script: bool) -> OptionSet<OptionsHtml> {
    type O = OptionsHtml;
    let mut set = OptionSet::new();
    set.define_int(
        "asp.default.language",
        |o: &mut O| &mut o.asp_default_language,
        "Script in ASP code is initially assumed to be in JavaScript. \
         To change this to VBScript set asp.default.language to 2. Python is 3.",
    );
    set.define_bool(
        "html.tags.case.sensitive",
        |o: &mut O| &mut o.case_sensitive,
        "For XML and HTML, setting this property to 1 will make tags match in a case \
         sensitive way which is the expected behaviour for XML and XHTML.",
    );
    set.define_bool(
        "lexer.xml.allow.scripts",
        |o: &mut O| &mut o.allow_scripts,
        "Set to 0 to disable scripts in XML.",
    );
    set.define_int(
        "lexer.xml.allow.php",
        |o: &mut O| &mut o.allow_php_in_xml,
        "Set to 0 to disable PHP in XML, 1 to accept <?php and <?=, 2 to also accept <?.\
         The default is 2.",
    );
    set.define_int(
        "lexer.html.allow.php",
        |o: &mut O| &mut o.allow_php_in_html,
        "Set to 0 to disable PHP in HTML, 1 to accept <?php and <?=, 2 to also accept <?.\
         The default is 2.",
    );
    set.define_bool(
        "lexer.html.mako",
        |o: &mut O| &mut o.is_mako,
        "Set to 1 to enable the mako template language.",
    );
    set.define_bool(
        "lexer.html.django",
        |o: &mut O| &mut o.is_django,
        "Set to 1 to enable the django template language.",
    );
    set.define_bool(
        "lexer.xml.allow.asp",
        |o: &mut O| &mut o.allow_asp_in_xml,
        "Set to 0 to disable ASP in XML.",
    );
    set.define_bool(
        "lexer.html.allow.asp",
        |o: &mut O| &mut o.allow_asp_in_html,
        "Set to 0 to disable ASP in HTML.",
    );
    set.define_bool("fold", |o: &mut O| &mut o.fold, "");
    set.define_bool(
        "fold.html",
        |o: &mut O| &mut o.fold_html,
        "Folding is turned on or off for HTML and XML files with this option. \
         The fold option must also be on for folding to occur.",
    );
    set.define_bool(
        "fold.html.preprocessor",
        |o: &mut O| &mut o.fold_html_preprocessor,
        "Folding is turned on or off for scripts embedded in HTML files with this option. \
         The default is on.",
    );
    set.define_bool("fold.compact", |o: &mut O| &mut o.fold_compact, "");
    set.define_bool(
        "fold.hypertext.comment",
        |o: &mut O| &mut o.fold_comment,
        "Allow folding for comments in scripts embedded in HTML. \
         The default is off.",
    );
    set.define_bool(
        "fold.hypertext.heredoc",
        |o: &mut O| &mut o.fold_heredoc,
        "Allow folding for heredocs in scripts embedded in HTML. \
         The default is off.",
    );
    set.define_bool(
        "fold.xml.at.tag.open",
        |o: &mut O| &mut o.fold_xml_at_tag_open,
        "Enable folding for XML at the start of open tag. \
         The default is off.",
    );
    set.define_word_list_sets(if is_php_script { PHPSCRIPT_WORD_LISTS } else { HTML_WORD_LISTS });
    set
}

/// Lexilla's `LexerHTML`, which serves the HTML, XML and PHP script modules.
/// Folding happens while lexing, so it has no `Fold`.
struct LexerHtml {
    is_xml: bool,
    is_php_script: bool,
    /// HTML, JavaScript, VBScript, Python, PHP and SGML keywords.
    keywords: [WordList; 6],
    options: OptionsHtml,
    option_set: OptionSet<OptionsHtml>,
    /// The string interpolation states at line ends.
    interpolating_at_eol: *mut markup::LineInterpolation,
    sub_styles: SubStyles,
}

impl LexerHtml {
    fn new(is_xml: bool, is_php_script: bool) -> Self {
        Self {
            is_xml,
            is_php_script,
            keywords: std::array::from_fn(|_| WordList::default()),
            options: OptionsHtml::default(),
            option_set: option_set(is_php_script),
            interpolating_at_eol: std::ptr::null_mut(),
            sub_styles: SubStyles::with(STYLE_SUBABLE, SUB_STYLES_HTML, 0x40, 0),
        }
    }
}

impl Drop for LexerHtml {
    fn drop(&mut self) {
        unsafe { markup::notex_html_release(self.interpolating_at_eol) };
    }
}

impl lexer::Lexer for LexerHtml {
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
        let Some(words) = usize::try_from(n).ok().and_then(|n| self.keywords.get_mut(n)) else {
            return -1;
        };
        // HTML and VBScript keywords are case insensitive.
        let lower_case = matches!(n, 0 | 2);
        if words.set(list, lower_case) { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, initial: i32, document: *mut IDocument) {
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let size = styler.length() as usize;
        if start > size || length < 0 || length as usize > size - start {
            return;
        }
        let options = &self.options;
        let allow_asp = if self.is_xml { options.allow_asp_in_xml } else { options.allow_asp_in_html };
        let flags = u32::from(self.is_xml)
            | (u32::from(self.is_php_script) << 1)
            | (u32::from(options.case_sensitive) << 2)
            | (u32::from(options.allow_scripts) << 3)
            | (u32::from(options.is_mako) << 4)
            | (u32::from(options.is_django) << 5)
            | (u32::from(allow_asp) << 6)
            | (u32::from(options.fold_html) << 7)
            | (u32::from(options.fold) << 8)
            | (u32::from(options.fold_html_preprocessor) << 9)
            | (u32::from(options.fold_compact) << 10)
            | (u32::from(options.fold_comment) << 11)
            | (u32::from(options.fold_heredoc) << 12)
            | (u32::from(options.fold_xml_at_tag_open) << 13);
        let classifier = |base| -> *const c_void {
            let classifier: *const WordClassifier = self.sub_styles.classifier(base);
            classifier.cast()
        };
        let config = markup::Config {
            flags,
            asp: options.asp_default_language,
            php: if self.is_xml { options.allow_php_in_xml } else { options.allow_php_in_html },
            words: std::array::from_fn(|n| (&self.keywords[n] as *const WordList).cast()),
            classifiers: [
                classifier(TAG),
                classifier(ATTRIBUTE),
                classifier(JS_WORD),
                classifier(61),
                classifier(SCE_HB_WORD),
                classifier(SCE_HP_WORD),
                classifier(SCE_HPHP_WORD),
            ],
        };
        unsafe {
            markup::notex_html_lex(
                (&mut styler as *mut Accessor).cast(),
                &mut self.interpolating_at_eol,
                start as isize,
                length,
                initial,
                &config,
            )
        };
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
        let base = self.sub_styles.base_style(style);
        let lower_case = matches!(base, TAG | ATTRIBUTE | SCE_HB_WORD);
        self.sub_styles.set_identifiers(style, identifiers, lower_case);
    }
    fn distance_to_secondary_styles(&mut self) -> i32 {
        0
    }
    fn get_sub_style_bases(&mut self) -> *const c_char {
        self.sub_styles.bases()
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        if self.is_xml { &LEXICAL_CLASSES_XML } else { &LEXICAL_CLASSES_HTML }
    }
    fn get_name(&mut self) -> *const c_char {
        if self.is_xml {
            c"xml".as_ptr()
        } else if self.is_php_script {
            c"phpscript".as_ptr()
        } else {
            c"hypertext".as_ptr()
        }
    }
    fn get_identifier(&mut self) -> i32 {
        if self.is_xml {
            SCLEX_XML
        } else if self.is_php_script {
            SCLEX_PHPSCRIPT
        } else {
            SCLEX_HTML
        }
    }
}

unsafe extern "C" fn factory_html() -> *mut c_void {
    into_raw(Box::new(LexerHtml::new(false, false)))
}

unsafe extern "C" fn factory_xml() -> *mut c_void {
    into_raw(Box::new(LexerHtml::new(true, false)))
}

unsafe extern "C" fn factory_php_script() -> *mut c_void {
    into_raw(Box::new(LexerHtml::new(false, true)))
}

pub static MODULE_HTML: LexerModule = LexerModule {
    language: SCLEX_HTML,
    name: c"hypertext",
    create: Create::Factory(factory_html),
    word_list_descriptions: Some(HTML_WORD_LISTS),
};

pub static MODULE_XML: LexerModule = LexerModule {
    language: SCLEX_XML,
    name: c"xml",
    create: Create::Factory(factory_xml),
    word_list_descriptions: Some(HTML_WORD_LISTS),
};

pub static MODULE_PHPSCRIPT: LexerModule = LexerModule {
    language: SCLEX_PHPSCRIPT,
    name: c"phpscript",
    create: Create::Factory(factory_php_script),
    word_list_descriptions: Some(PHPSCRIPT_WORD_LISTS),
};
