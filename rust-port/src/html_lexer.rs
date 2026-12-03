//! HTML, XML and embedded-script lexing.
//! Ported from lexilla/lexers/LexHTML.cxx under lexilla/License.txt.

#[path = "html_lexer_markup.rs"]
mod markup;

use std::ffi::{c_char, c_void};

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

// The bridge provides live native WordList/WordClassifier objects. Classifier
// lookup may allocate, so let C++ failures propagate to the native lexer host.
unsafe extern "C-unwind" {
    fn notex_html_keyword(words: *const c_void, text: *const u8, length: usize) -> i32;
    fn notex_html_has_keywords(words: *const c_void) -> i32;
    fn notex_html_substyle(classifier: *const c_void, text: *const u8, length: usize) -> i32;
    fn notex_html_char_at(styler: *mut c_void, position: isize) -> i32;
    fn notex_html_match(styler: *mut c_void, position: isize, text: *const c_char) -> i32;
    fn notex_html_colour(styler: *mut c_void, end: isize, style: i32);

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
