//! C-family lexer parts derived from LexCPP.cxx by Neil Hodgson and Udo Lechner.
//! See lexilla/License.txt for the upstream licensing terms.

use std::collections::BTreeMap;

use crate::lexlib::{
    accessor::Accessor, document::Position, sub_styles::WordClassifier, word_list::WordList,
};

#[path = "cpp_lexer/lexical.rs"]
mod lexical;
#[path = "cpp_lexer/object.rs"]
mod object;
#[path = "cpp_lexer/state.rs"]
mod state;

use lexical::{DOLLAR_START, HASH_START, WORD_DOLLAR, WORD_HASH};
pub use object::{MODULE, MODULE_NO_CASE};

const COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const DOC_COMMENT: i32 = 3;
const PREPROCESSOR: i32 = 9;
const OPERATOR: i32 = 10;
const DOC_LINE_COMMENT: i32 = 15;
const DOC_KEYWORD: i32 = 17;
const BAD_DOC_KEYWORD: i32 = 18;
const INACTIVE: i32 = 0x40;
const FOLD_BASE: i32 = 0x400;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
const FOLD_LEVEL_SHIFT: u32 = 16;

struct FoldOptions<'a> {
    flags: u32,
    /// The custom start and end markers, present only when both are set.
    markers: Option<(&'a [u8], &'a [u8])>,
}

impl FoldOptions<'_> {
    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    fn markers(&self) -> (&[u8], &[u8]) {
        self.markers.unwrap_or((b"//{", b"//}"))
    }
}

/// The keyword lists and substyle classifiers the lexer looks words up in.
struct Words<'a> {
    lists: &'a [WordList],
    identifiers: &'a WordClassifier,
    doc_keywords: &'a WordClassifier,
}

impl Words<'_> {
    /// A keyword list membership (0 or 1), or for 6 and 7 the identifier and
    /// documentation keyword substyle (-1 when none).
    fn lookup(&self, list: i32, word: &[u8]) -> i32 {
        match list {
            6 => self.identifiers.value_for(word),
            7 => self.doc_keywords.value_for(word),
            _ => i32::from(self.lists[list as usize].in_list(word)),
        }
    }
}

/// The lexer's view of the document: Lexilla's `LexAccessor` calls the
/// original lexer makes.
#[derive(Clone, Copy)]
struct Document(*mut Accessor);

impl Document {
    fn byte(&self, pos: isize) -> u8 {
        unsafe { (*self.0).safe_get_char_at(pos, b' ') }
    }

    fn style(&self, pos: isize) -> i32 {
        primary_style(self.raw_style(pos))
    }

    fn raw_style(&self, pos: isize) -> i32 {
        unsafe { (*self.0).style_index_at(pos) }
    }

    fn line(&self, pos: isize) -> isize {
        unsafe { (*self.0).get_line(pos) }
    }

    fn line_start(&self, line: isize) -> isize {
        unsafe { (*self.0).line_start(line) }
    }

    fn line_end(&self, line: isize) -> isize {
        unsafe { (*self.0).line_end(line) }
    }

    fn length(&self) -> isize {
        unsafe { (*self.0).length() }
    }

    fn level(&self, line: isize) -> i32 {
        unsafe { (*self.0).level_at(line) }
    }

    fn set_level(&self, line: isize, level: i32) {
        unsafe { (*self.0).set_level(line, level) };
    }

    fn matches(&self, pos: isize, text: &[u8]) -> bool {
        unsafe { (*self.0).matches(pos, text) }
    }

    /// `GetCharRange` on the document behind the accessor.
    fn read_bytes(&self, pos: isize, bytes: &mut [u8]) {
        unsafe {
            (*self.0)
                .multi_byte_access()
                .get_char_range(bytes.as_mut_ptr(), pos, bytes.len() as Position)
        };
    }

    /// The character at `pos` and its width, as `StyleContext` reads it.
    fn character(&self, pos: isize) -> (i32, isize) {
        let accessor = unsafe { &mut *self.0 };
        if accessor.encoding() != crate::lexlib::accessor::Encoding::EightBit {
            let mut width = 1;
            let value = accessor
                .multi_byte_access()
                .get_character_and_width(pos, &mut width);
            return (value, width);
        }
        (i32::from(accessor.safe_get_char_at(pos, 0)), 1)
    }

    /// Styles up to `pos`, clamped to the document.
    fn colour_to(&self, pos: isize, state: i32) {
        let accessor = unsafe { &mut *self.0 };
        let end = pos.min(accessor.length()).wrapping_sub(1);
        accessor.colour_to(end as usize, state);
    }

    /// The style of `pos` after writing the pending styles.
    fn buffer_style(&self, pos: isize) -> i32 {
        let accessor = unsafe { &mut *self.0 };
        accessor.flush();
        accessor.style_index_at(pos)
    }

    fn skip_indent(&self, mut pos: isize, end: isize) -> isize {
        while pos < end && matches!(self.byte(pos), b' ' | b'\t') {
            pos += 1;
        }
        pos
    }

    fn fold(&self, start: isize, end: isize, initial: i32, options: &FoldOptions) {
        let syntax = options.has(1);
        let multiline = options.has(2);
        let explicit = options.has(4);
        let anywhere = options.has(8);
        let compact = options.has(16);
        let at_else = options.has(32);
        let preprocessor = options.has(64);
        let preprocessor_at_else = options.has(128);
        let (open_marker, close_marker) = options.markers();
        let length = self.length();
        let mut line = self.line(start);
        let mut line_next = self.line_start(line + 1);
        let mut current = if line > 0 {
            self.level(line - 1) >> FOLD_LEVEL_SHIFT
        } else {
            FOLD_BASE
        };
        let mut minimum = current;
        let mut next = current;
        let mut previous_style = primary_style(initial);
        let mut line_comment = false;
        let mut visible = false;

        for pos in start..end {
            let byte = self.byte(pos);
            let style = self.style(pos);
            let at_eol = pos == line_next - 1;
            line_comment |= matches!(style, LINE_COMMENT | DOC_LINE_COMMENT);
            if multiline && stream_comment(style) && !line_comment {
                if !stream_comment(previous_style) {
                    next += 1;
                } else if !at_eol && !stream_comment(self.style(pos + 1)) {
                    next -= 1;
                }
            }
            if explicit && (style == LINE_COMMENT || anywhere) {
                if self.matches(pos, open_marker) {
                    next += 1;
                } else if self.matches(pos, close_marker) {
                    next -= 1;
                }
            }
            if preprocessor && style == PREPROCESSOR && byte == b'#' {
                let mut name = self.skip_indent(pos + 1, end);
                if self.matches(name, b"region") || self.matches(name, b"if") {
                    next += 1;
                } else if self.matches(name, b"end") {
                    next -= 1;
                } else if self.matches(name, b"pragma") {
                    name += 6;
                    if matches!(self.byte(name), b' ' | b'\t') {
                        name = self.skip_indent(name, end);
                        if self.matches(name, b"region") {
                            next += 1;
                        } else if self.matches(name, b"endregion") {
                            next -= 1;
                        }
                    }
                }
                if preprocessor_at_else
                    && (self.matches(name, b"else") || self.matches(name, b"elif"))
                {
                    minimum -= 1;
                }
            }
            if syntax && style == OPERATOR {
                match byte {
                    b'{' | b'[' | b'(' => {
                        if at_else {
                            minimum = minimum.min(next);
                        }
                        next += 1;
                    }
                    b'}' | b']' | b')' => next -= 1,
                    _ => {}
                }
            }
            visible |= !matches!(byte, b' ' | b'\t'..=b'\r');
            if at_eol || pos == end - 1 {
                let level = if syntax && at_else || preprocessor && preprocessor_at_else {
                    minimum
                } else {
                    current
                };
                let mut packed = level | next << FOLD_LEVEL_SHIFT;
                if !visible && compact {
                    packed |= FOLD_WHITE;
                }
                if level < next {
                    packed |= FOLD_HEADER;
                }
                if packed != self.level(line) {
                    self.set_level(line, packed);
                }
                line += 1;
                line_next = self.line_start(line + 1);
                current = next;
                minimum = current;
                if at_eol && pos == length - 1 {
                    self.set_level(line, current | current << FOLD_LEVEL_SHIFT | FOLD_WHITE);
                }
                visible = false;
                line_comment = false;
            }
            previous_style = style;
        }
    }
}

fn primary_style(style: i32) -> i32 {
    style & !INACTIVE
}

fn stream_comment(style: i32) -> bool {
    matches!(style, COMMENT | DOC_COMMENT | DOC_KEYWORD | BAD_DOC_KEYWORD)
}

type Token = Vec<u8>;

#[derive(Clone)]
struct Definition {
    value: Vec<u8>,
    arguments: Vec<u8>,
}

type Symbols = BTreeMap<Vec<u8>, Definition>;

struct Evaluator<'a> {
    flags: u32,
    symbols: &'a Symbols,
}

impl Evaluator<'_> {
    fn identifier_start(&self, byte: u8) -> bool {
        byte.is_ascii_alphabetic()
            || byte >= 0x80
            || byte == b'_'
            || byte == b'$' && self.flags & DOLLAR_START != 0
            || byte == b'#' && self.flags & HASH_START != 0
    }

    fn word_byte(&self, byte: u8) -> bool {
        byte.is_ascii_alphanumeric()
            || byte >= 0x80
            || matches!(byte, b'.' | b'_')
            || byte == b'$' && self.flags & WORD_DOLLAR != 0
            || byte == b'#' && self.flags & WORD_HASH != 0
    }

    fn definition(&self, token: &[u8]) -> Option<(&[u8], &[u8])> {
        let definition = self.symbols.get(token)?;
        Some((&definition.value, &definition.arguments))
    }

    fn tokenize(&self, expr: &[u8]) -> Vec<Token> {
        let mut expr = expr.split(|&b| b == 0).next().unwrap_or_default();
        let mut tokens = Vec::new();
        while let [first, tail @ ..] = expr {
            let size = if self.word_byte(*first) {
                1 + tail.iter().take_while(|&&b| self.word_byte(b)).count()
            } else if space_or_tab(*first) {
                1 + tail.iter().take_while(|&&b| space_or_tab(b)).count()
            } else if let Some(second) = tail.first() {
                let relative = b"=!<>";
                let logical = b"|&";
                1 + usize::from(
                    relative.contains(first) && relative.contains(second)
                        || logical.contains(first) && logical.contains(second),
                )
            } else {
                1
            };
            tokens.push(expr[..size].to_vec());
            expr = &expr[size..];
        }
        tokens
    }

    fn is_true(&self, expr: &[u8]) -> bool {
        let tokens = self.evaluate(self.tokenize(expr));
        match tokens.as_slice() {
            [] => false,
            [token] => !token.is_empty() && token != b"0",
            _ => true,
        }
    }

    fn resolve_defined(&self, tokens: &mut Vec<Token>) {
        let mut index = 0;
        while index + 1 < tokens.len() {
            if tokens[index] != b"defined" {
                index += 1;
                continue;
            }
            let (value, end) = if tokens[index + 1] != b"(" {
                (self.definition(&tokens[index + 1]).is_some(), index + 2)
            } else if tokens.get(index + 2).is_some_and(|word| word == b")") {
                (false, index + 3)
            } else if tokens.get(index + 3).is_some_and(|word| word == b")") {
                (self.definition(&tokens[index + 2]).is_some(), index + 4)
            } else {
                (false, index + 2)
            };
            tokens.splice(index..end, [boolean_token(value)]);
        }
    }

    fn expand_macros(&self, tokens: &mut Vec<Token>) {
        let mut index = 0;
        // The original limits the whole substitution pass, including punctuation.
        for _ in 0..100 {
            let Some(token) = tokens.get(index) else {
                return;
            };
            if !self.identifier_start(token[0]) {
                index += 1;
                continue;
            }
            let Some((value, names)) = self.definition(token) else {
                tokens[index] = b"0".to_vec();
                continue;
            };
            if names.is_empty() {
                tokens.splice(index..index + 1, self.tokenize(value));
                continue;
            }
            if tokens.get(index + 1).is_none_or(|word| word != b"(") {
                index += 1;
                continue;
            }

            let mut arguments = std::collections::HashMap::new();
            let mut names = names.split(|&b| b == b',').peekable();
            let mut end = index + 2;
            while end < tokens.len() && names.peek().is_some() && tokens[end] != b")" {
                if tokens[end] != b"," {
                    arguments.insert(names.next().expect("peeked macro parameter"), &tokens[end]);
                }
                end += 1;
            }
            if end == tokens.len() {
                tokens.truncate(index);
                continue;
            }
            let expansion: Vec<_> = self
                .tokenize(value)
                .into_iter()
                .filter(|word| !word.iter().copied().all(space_or_tab))
                .map(|word| {
                    if self.identifier_start(word[0])
                        && let Some(replacement) = arguments.get(word.as_slice())
                    {
                        (*replacement).clone()
                    } else {
                        word
                    }
                })
                .collect();
            tokens.splice(index..=end, expansion);
        }
    }

    fn prepare(&self, tokens: &mut Vec<Token>) {
        tokens.retain(|token| !token.iter().copied().all(space_or_tab));
        self.resolve_defined(tokens);
        self.expand_macros(tokens);
    }

    fn evaluate(&self, mut tokens: Vec<Token>) -> Vec<Token> {
        // Keep pending parent expressions on the heap so parenthesis depth
        // does not depend on the native thread stack size.
        let mut parents = Vec::new();
        self.prepare(&mut tokens);
        loop {
            if let Some((open, close)) = first_pair(&tokens) {
                let inside = tokens
                    .splice(open..=close, [])
                    .skip(1)
                    .take(close - open - 1)
                    .collect();
                tokens.shrink_to_fit();
                parents.push((tokens, open));
                tokens = inside;
                self.prepare(&mut tokens);
                continue;
            }
            Self::evaluate_operators(&mut tokens);
            let Some((mut parent, open)) = parents.pop() else {
                return tokens;
            };
            parent.splice(open..open, tokens);
            tokens = parent;
        }
    }

    fn evaluate_operators(tokens: &mut Vec<Token>) {
        let mut index = 0;
        while index + 1 < tokens.len() {
            if tokens[index][0] == b'!' && tokens[index] != b"!=" {
                let value = decimal(&tokens[index + 1]) != 0;
                let result = if tokens[index] == b"!" { !value } else { value };
                tokens.splice(index..index + 2, [boolean_token(result)]);
            } else {
                index += 1;
            }
        }

        for operators in [b"*/%".as_slice(), b"+-", b"=!<>", b"|&"] {
            let mut index = 0;
            while index + 2 < tokens.len() {
                let operator = &tokens[index + 1];
                if operators.contains(&operator[0]) {
                    let left = decimal(&tokens[index]);
                    let right = decimal(&tokens[index + 2]);
                    let result = calculate(operator, left, right);
                    tokens.splice(index..index + 3, [result.to_string().into_bytes()]);
                } else {
                    index += 1;
                }
            }
        }
    }
}

fn space_or_tab(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

fn first_pair(tokens: &[Token]) -> Option<(usize, usize)> {
    let open = tokens.iter().position(|token| token == b"(")?;
    let mut nesting = 1;
    for (offset, token) in tokens[open + 1..].iter().enumerate() {
        match token.as_slice() {
            b"(" => nesting += 1,
            b")" => {
                nesting -= 1;
                if nesting == 0 {
                    return Some((open, open + 1 + offset));
                }
            }
            _ => {}
        }
    }
    None
}

fn boolean_token(value: bool) -> Token {
    vec![b'0' + u8::from(value)]
}

fn decimal(token: &[u8]) -> i32 {
    let mut bytes = token.iter().copied().skip_while(u8::is_ascii_whitespace);
    let Some(first) = bytes.next() else {
        return 0;
    };
    let (negative, start) = match first {
        b'-' => (true, 0),
        b'+' => (false, 0),
        b'0'..=b'9' => (false, i32::from(first - b'0')),
        _ => return 0,
    };
    bytes
        .take_while(u8::is_ascii_digit)
        .fold(start, |value, b| {
            let digit = i32::from(b - b'0');
            value
                .saturating_mul(10)
                .saturating_add(if negative { -digit } else { digit })
        })
}

fn calculate(operator: &[u8], left: i32, right: i32) -> i32 {
    match operator {
        b"+" => left.wrapping_add(right),
        b"-" => left.wrapping_sub(right),
        b"*" => left.wrapping_mul(right),
        b"/" => left.wrapping_div(if right == 0 { 1 } else { right }),
        b"%" => left.wrapping_rem(if right == 0 { 1 } else { right }),
        b"<" => i32::from(left < right),
        b"<=" => i32::from(left <= right),
        b">" => i32::from(left > right),
        b">=" => i32::from(left >= right),
        b"==" => i32::from(left == right),
        b"!=" => i32::from(left != right),
        b"||" => i32::from(left != 0 || right != 0),
        b"&&" => i32::from(left != 0 && right != 0),
        _ => 0,
    }
}
