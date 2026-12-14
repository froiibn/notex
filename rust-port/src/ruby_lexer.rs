//! Ruby lexical/fold algorithms migrated from LexRuby.cxx.
//! Copyright Clemens Wyss and original contributors. See lexilla/License.txt.
use crate::lexlib::support;
use std::ffi::c_void;
use support::{Source, classify, keyword};
const DEFAULT: i32 = 0;
const ERROR: i32 = 1;
const COMMENT: i32 = 2;
const POD: i32 = 3;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const CLASS: i32 = 8;
const DEF: i32 = 9;
const OP: i32 = 10;
const IDENT: i32 = 11;
const REGEX: i32 = 12;
const GLOBAL: i32 = 13;
const SYMBOL: i32 = 14;
const MODULE: i32 = 15;
const INSTANCE: i32 = 16;
const CLASS_VAR: i32 = 17;
const BACKTICKS: i32 = 18;
const DATA: i32 = 19;
const HERE_DELIM: i32 = 20;
const HERE_Q: i32 = 21;
const HERE_QQ: i32 = 22;
const HERE_QX: i32 = 23;
const Q: i32 = 24;
const QQ: i32 = 25;
const QX: i32 = 26;
const QR: i32 = 27;
const QW: i32 = 28;
const DEMOTED: i32 = 29;
const STDIN: i32 = 30;
const STDOUT: i32 = 31;
const STDERR: i32 = 40;
const W: i32 = 41;
const I: i32 = 42;
const QI: i32 = 43;
const QS: i32 = 44;
const PREFER_RE: i32 = 45;
fn alpha(ch: u8) -> bool {
    ch.is_ascii_alphabetic() || ch == b'_'
}
fn alpha_high(ch: u8) -> bool {
    alpha(ch) || ch >= 128
}
fn alnum(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}
fn word(ch: u8) -> bool {
    alnum(ch) || ch >= 128
}
fn eol(ch: u8) -> bool {
    ch == 13 || ch == 10
}
fn whitespace(ch: u8) -> bool {
    b" \t\r\n".contains(&ch)
}
fn space(ch: u8) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn tab_space(ch: u8) -> bool {
    ch == 32 || ch == 9
}
fn operator_name(ch: u8) -> bool {
    b"[*!~+-/%=<> &^|".contains(&ch) && ch != 32
}
fn ident_style(style: i32) -> bool {
    style == IDENT || style >= 128
}
fn list(text: &[u8], words: &[u8]) -> bool {
    words.split(|&b| b == 32).any(|w| w == text)
}
fn opposite(ch: u8) -> u8 {
    match ch {
        b'(' => b')',
        b'[' => b']',
        b'{' => b'}',
        b'<' => b'>',
        _ => ch,
    }
}
fn percent(state: i32) -> bool {
    matches!(state, Q | QQ | W | QW | I | QI | QS | QX)
}
fn interpolable(state: i32) -> bool {
    !matches!(state, Q | W | I | QS | CHARACTER)
}
fn special(ch: u8) -> bool {
    b"~*$?!@/\\;,.=:<>\"&`'+".contains(&ch)
}
fn range(s: Source, start: isize, end: isize) -> Vec<u8> {
    if end < start {
        return Vec::new();
    }
    s.range(
        start as usize,
        end as usize,
        (end - start + 1) as usize,
        false,
    )
}
#[derive(Clone, Copy, Default)]
struct Quote {
    count: i32,
    up: u8,
    down: u8,
}
impl Quote {
    fn open(&mut self, ch: u8) {
        self.count += 1;
        self.up = ch;
        self.down = opposite(ch);
    }
}
#[derive(Default)]
struct Inner {
    stack: Vec<(i32, i32, Quote)>,
    braces: i32,
}
impl Inner {
    fn enter(&mut self, state: &mut i32, quote: Quote) {
        self.stack.push((*state, self.braces, quote));
        *state = DEFAULT;
        self.braces = 0;
    }
    fn exit(&mut self, state: &mut i32, quote: &mut Quote) {
        let (st, n, q) = self.stack.pop().unwrap();
        *state = st;
        self.braces = n;
        *quote = q;
    }
}
#[derive(Default)]
struct HereDoc {
    state: i32,
    quote: u8,
    quoted: bool,
    delimiter: Vec<u8>,
    indent: bool,
}
struct Scan {
    i: isize,
    ch: u8,
    next: u8,
    next2: u8,
}
impl Scan {
    fn advance(&mut self) {
        self.i += 1;
        self.ch = self.next;
        self.next = self.next2;
    }
    fn redo(&mut self, state: &mut i32) {
        self.i -= 1;
        self.next2 = self.next;
        self.next = self.ch;
        *state = DEFAULT;
    }
}
fn follows_dot(s: Source, mut pos: isize) -> bool {
    while pos >= 1 {
        match s.buffer_style(pos) {
            DEFAULT => {
                if !tab_space(s.byte(pos, 0)) {
                    return false;
                }
            }
            OP => return s.byte(pos, 0) == b'.',
            _ => return false,
        }
        pos -= 1;
    }
    false
}
fn prev_word(s: Source, pos: isize, style: i32) -> Vec<u8> {
    let mut i = pos - 1;
    while i > 0 {
        if s.style(i) != style {
            i += 1;
            break;
        }
        i -= 1;
    }
    range(s, i.max(0), pos + 1)
}
fn keyword_do(s: Source, mut pos: isize) -> bool {
    let start = s.line_start(s.line(pos));
    s.flush();
    loop {
        pos -= 1;
        if pos < start {
            break;
        }
        let style = s.style(pos);
        if style == DEFAULT {
            if eol(s.byte(pos, 0)) {
                return false;
            }
        } else if style == WORD {
            let mut text = Vec::new();
            let mut word_start = pos;
            while word_start >= start && s.style(word_start) == WORD {
                text.push(s.byte(word_start, 0));
                word_start -= 1;
            }
            if list(&text, b"elihw litnu rof") {
                return true;
            }
            pos = word_start;
        }
    }
    false
}
fn keyword_modifier(s: Source, text: &[u8], mut pos: isize) -> bool {
    if text == b"do" {
        return keyword_do(s, pos);
    }
    let mut start = s.line_start(s.line(pos));
    while start > 0 {
        let ch = s.byte(start - 1, 32);
        if eol(ch) {
            let prev = s.byte(start - 2, 32);
            let prev2 = s.byte(start - 3, 32);
            let line = s.line(start - 1);
            if prev == 92 || (ch == 10 && prev == 13 && prev2 == 92) {
                start = s.line_start(line);
            } else {
                break;
            }
        } else {
            break;
        }
    }
    s.flush();
    let mut style = DEFAULT;
    loop {
        pos -= 1;
        if pos < start {
            break;
        }
        style = s.style(pos);
        if style == DEFAULT {
            let ch = s.byte(pos, 0);
            if tab_space(ch) {
            } else if eol(ch) {
                let prev = s.byte(pos - 1, 32);
                let prev2 = s.byte(pos - 2, 32);
                if prev == 92 {
                    pos -= 1;
                } else if ch == 10 && prev == 13 && prev2 == 92 {
                    pos -= 2;
                } else {
                    return false;
                }
            }
        } else {
            break;
        }
    }
    if pos < start {
        return false;
    }
    match style {
        DEFAULT | COMMENT | POD | CLASS | DEF | MODULE => false,
        OP => b")] }".contains(&s.byte(pos, 0)) && s.byte(pos, 0) != 32,
        WORD => text != b"if" || prev_word(s, pos, WORD) != b"else",
        _ => true,
    }
}
fn classify_word(
    s: Source,
    words: *const c_void,
    classifier: *const c_void,
    end: isize,
    ch: u8,
    next: u8,
    prev: &mut Vec<u8>,
) -> i32 {
    let start = s.segment() as isize;
    let text = range(s, start, end);
    let mut attr = IDENT;
    let mut style = DEFAULT;
    if *prev == b"class" {
        attr = CLASS;
    } else if *prev == b"module" {
        attr = MODULE;
    } else if *prev == b"def" {
        attr = DEF;
        if ch == b'.' || (ch == b':' && next == b':') {
            if text == b"self" {
                style = DEMOTED;
            } else {
                style = IDENT;
                let sub = classify(classifier, &text);
                if sub >= 0 {
                    style = sub;
                }
            }
        }
    } else if start == 0 || !follows_dot(s, start - 1) {
        if keyword(words, 0, &text) {
            if list(&text, b"if do while unless until for") && keyword_modifier(s, &text, start) {
                attr = DEMOTED;
            } else {
                attr = WORD;
                style = WORD;
                *prev = text.clone();
            }
        } else {
            let sub = classify(classifier, &text);
            if sub >= 0 {
                style = sub;
            }
        }
    }
    if style == DEFAULT {
        style = attr;
        prev.clear();
    }
    s.colour_to(end - 1, style);
    if attr == IDENT && list(&text, b"puts print warn eval") {
        attr = PREFER_RE;
    }
    attr
}
fn is_match(s: Source, length: isize, pos: isize, text: &[u8]) -> bool {
    if pos < 0 || pos + text.len() as isize >= length {
        return false;
    }
    s.matches(pos, text)
}
fn indented_delim(s: Source, mut pos: isize, length: isize, delim: &[u8]) -> bool {
    if !is_match(s, length, pos, delim) {
        return false;
    }
    loop {
        pos -= 1;
        if pos <= 0 {
            break;
        }
        let ch = s.byte(pos, 0);
        if eol(ch) {
            return true;
        } else if !tab_space(ch) {
            return false;
        }
    }
    false
}
fn skip(s: Source, mut pos: isize, end: isize) -> isize {
    while pos < end && tab_space(s.byte(pos, 0)) {
        pos += 1;
    }
    pos
}
fn sure_heredoc(s: Source, prev_pos: isize, prev: &mut Vec<u8>) -> bool {
    let start = s.line_start(s.line(prev_pos));
    s.flush();
    let word_start = skip(s, start, prev_pos);
    if word_start >= prev_pos {
        return true;
    }
    let style = s.style(word_start);
    if !matches!(style, WORD | DEMOTED | IDENT) {
        return true;
    }
    let mut end = word_start;
    prev.clear();
    while end < prev_pos && s.style(end) == style {
        prev.push(s.byte(end, 0));
        end += 1;
    }
    !list(prev, b"undef def alias")
}
fn target_match(s: Source, pos: isize, length: isize, start: isize, end: isize) -> bool {
    if length - pos < end - start {
        return false;
    }
    for (i, j) in (start..end).zip(pos..length) {
        if s.byte(i, 0) != s.byte(j, 0) {
            return false;
        }
    }
    true
}
fn expression_start(s: Source, mut pos: isize, min: isize) -> isize {
    let mut depth = 0;
    while pos > min {
        if s.style(pos - 1) == OP {
            let ch = s.byte(pos - 1, 0);
            if b"})]".contains(&ch) {
                depth += 1;
            } else if b"{([".contains(&ch) {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            } else if ch == b';' && depth == 0 {
                break;
            }
        }
        pos -= 1;
    }
    pos
}
fn not_heredoc(s: Source, lt: isize) -> bool {
    let length = s.length() as isize;
    let line = s.line(lt);
    let line_start = s.line_start(line);
    s.flush();
    let start = expression_start(s, lt, line_start);
    let mut pos = skip(s, start, lt);
    if pos >= lt {
        return true;
    }
    let mut style = s.style(pos);
    if !ident_style(style) && !matches!(style, GLOBAL | SYMBOL | INSTANCE | CLASS_VAR) {
        return true;
    }
    pos += 1;
    while pos <= lt {
        let mut new_style = style;
        while pos <= lt {
            new_style = s.style(pos);
            if new_style != style {
                break;
            }
            pos += 1;
        }
        if pos < lt && new_style == OP {
            match s.byte(pos, 0) {
                b'.' => {}
                b':' => {
                    pos += 1;
                    if s.style(pos) != OP || s.byte(pos, 0) != b':' {
                        return true;
                    }
                }
                _ => break,
            }
        } else {
            break;
        }
        style = IDENT;
        pos += 1;
    }
    pos = skip(s, pos, lt);
    if pos < lt && s.style(pos) == SYMBOL {
        while pos <= lt && s.style(pos) == SYMBOL {
            pos += 1;
        }
        pos = skip(s, pos, lt);
    }
    if pos != lt {
        return true;
    }
    let mut j = pos + 1;
    if s.style(j) != OP || s.byte(j, 0) != b'<' {
        return true;
    }
    let next_line = s.line_start(line + 1);
    if next_line >= length {
        return true;
    }
    j = skip(s, j + 1, next_line);
    if j >= length {
        return true;
    }
    let indent = b"-~".contains(&s.byte(j, 0));
    if indent {
        j += 1;
    }
    let mut quote = 0;
    if b"'\"`".contains(&s.byte(j, 0)) {
        quote = s.byte(j, 0);
        j += 1;
    }
    if !word(s.byte(j, 0)) {
        return true;
    }
    let start_target = j;
    let mut end_target = j;
    j += 1;
    while j < length {
        if !word(s.byte(j, 0)) {
            if quote != 0 && s.byte(j, 0) != quote {
                return true;
            }
            end_target = j;
            if quote != 0 {
                j += 1;
            }
            j = skip(s, j, length);
            if j >= length {
                return true;
            }
            let ch = s.byte(j, 0);
            if ch == b'#' || eol(ch) || ch == b'.' || ch == b',' || ch.is_ascii_lowercase() {
                break;
            }
            return true;
        }
        j += 1;
    }
    let last = s.line(length - 1).min(line + 50);
    for ln in line + 1..=last {
        j = s.line_start(ln);
        if indent {
            j = skip(s, j, length);
        }
        if target_match(s, j, length, start_target, end_target) {
            return false;
        }
    }
    true
}
fn line_contains_here(s: Source, start: &mut isize) -> bool {
    if *start <= 1 {
        return false;
    }
    let mut pos = *start - 1;
    while pos > 0 {
        if eol(s.byte(pos, 32)) {
            return false;
        }
        if s.style(pos) == HERE_DELIM {
            break;
        }
        pos -= 1;
    }
    if pos == 0 {
        return false;
    }
    *start = pos;
    true
}
fn synchronize(s: Source, start: &mut isize, length: &mut isize, init: &mut i32) {
    let current = s.line(*start);
    if current > 0 {
        let end = *start + *length;
        *start = s.line_start(current - 1);
        *length = end - *start;
        *init = if *start > 0 { s.style(*start - 1) } else { 0 };
    }
    if matches!(s.style(*start), STDIN | STDOUT | STDERR) {
        return;
    }
    let mut line = s.line(*start);
    while line > 0 {
        let mut pos = s.line_start(line) - 1;
        if pos <= 10 {
            line = 0;
            break;
        }
        let ch = s.byte(pos, 32);
        let prev = s.byte(pos - 1, 32);
        if ch == 10 && prev == 13 {
            pos -= 1;
        }
        if s.byte(pos - 1, 32) == 92 || s.style(pos) != DEFAULT || line_contains_here(s, &mut pos) {
        } else {
            break;
        }
        line -= 1;
    }
    let pos = s.line_start(line);
    *length += *start - pos;
    *start = pos;
    *init = DEFAULT;
}
fn interpolate_variable(s: Source, state: i32, c: &mut Scan) {
    let mut pos = c.i;
    s.colour_to(pos - 1, state);
    s.colour_to(pos, OP);
    let mut style = GLOBAL;
    pos += 2;
    let mut len = 0;
    if c.next == b'$' {
        if c.next2 == b'-' {
            pos += 1;
            len = 2;
        } else if special(c.next2) {
            pos += 1;
            len = 1;
        }
    } else {
        style = INSTANCE;
        if c.next2 == b'@' {
            style = CLASS_VAR;
            pos += 1;
        }
    }
    let next;
    loop {
        let ch = s.byte(pos, 32);
        len -= 1;
        if len == 0 || !word(ch) {
            next = ch;
            break;
        }
        pos += 1;
    }
    pos -= 1;
    s.colour_to(pos, style);
    c.i = pos;
    c.ch = c.next;
    c.next = next;
}
fn escape_length(s: Source, mut pos: isize, next: &mut u8, next2: u8) -> isize {
    let mut width = 1;
    if *next >= 128 {
        return s.character_width(pos);
    }
    let mut digits = 3;
    let mut base = 16;
    if *next == b'u' {
        if next2 == b'{' {
            digits = 9;
            width += 1;
            pos += 1;
        } else {
            digits = 5;
        }
    } else if (b'0'..=b'7').contains(next) {
        base = 8;
    } else if *next != b'x' {
        return width;
    }
    let mut ch;
    loop {
        pos += 1;
        ch = s.byte(pos, 32);
        if !(ch as char).is_digit(base) {
            if ch == b'}' && digits == 9 {
                width += 1;
            }
            break;
        }
        width += 1;
        if width >= digits {
            break;
        }
    }
    *next = ch;
    width
}
unsafe fn notex_ruby_lex(
    raw: *mut c_void,
    words: *const c_void,
    classifier: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let s = Source(raw);
    s.start_at(start);
    let mut here = HereDoc::default();
    let mut quote = Quote::default();
    let (mut start, mut length, mut init) = (start as isize, length as isize, init);
    synchronize(s, &mut start, &mut length, &mut init);
    let mut prefer = true;
    let mut after_def = false;
    let mut state = init;
    let end = start + length;
    let mut prev_word = Vec::new();
    if length == 0 {
        return;
    }
    let mut prev = s.byte(start - 1, 32);
    let mut c = Scan {
        i: start,
        ch: 0,
        next: s.byte(start, 32),
        next2: 0,
    };
    let mut real_number = true;
    s.start_at(start as usize);
    s.start_segment(start as usize);
    let mut inner = Inner::default();
    while c.i < end {
        c.ch = c.next;
        c.next = s.byte(c.i + 1, 32);
        c.next2 = s.byte(c.i + 2, 32);
        if s.lead(c.ch) {
            c.next = c.next2;
            prev = 32;
            c.i += 2;
            continue;
        }
        if here.state == 1 && eol(c.ch) {
            here.state = 2;
            if state == WORD {
                classify_word(s, words, classifier, c.i, c.ch, c.next, &mut prev_word);
            } else {
                s.colour_to(c.i - 1, state);
            }
            state = if here.quoted && here.quote == 39 {
                HERE_Q
            } else if here.quoted && here.quote == 96 {
                HERE_QX
            } else {
                HERE_QQ
            };
        }
        if state == DEFAULT {
            if c.ch.is_ascii_digit() {
                s.colour_to(c.i - 1, state);
                state = NUMBER;
                real_number = true;
            } else if alpha_high(c.ch) {
                s.colour_to(c.i - 1, state);
                state = WORD;
            } else if c.ch == b'#' {
                s.colour_to(c.i - 1, state);
                state = COMMENT;
            } else if c.ch == b'=' {
                if (c.i == 0 || eol(prev))
                    && s.matches(c.i + 1, b"begin")
                    && !word(s.byte(c.i + 6, 32))
                {
                    s.colour_to(c.i - 1, state);
                    state = POD;
                } else {
                    s.colour_to(c.i - 1, state);
                    s.colour_to(c.i, OP);
                    prefer = true;
                }
            } else if b"\"'`".contains(&c.ch) {
                s.colour_to(c.i - 1, state);
                state = match c.ch {
                    34 => STRING,
                    39 => CHARACTER,
                    _ => BACKTICKS,
                };
                quote = Quote::default();
                quote.open(c.ch);
            } else if c.ch == b'@' {
                s.colour_to(c.i - 1, state);
                if c.next == b'@' {
                    state = CLASS_VAR;
                    c.advance();
                } else {
                    state = INSTANCE;
                }
            } else if c.ch == b'$' {
                s.colour_to(c.i - 1, state);
                state = GLOBAL;
            } else if c.ch == b'/' && prefer {
                s.colour_to(c.i - 1, state);
                state = REGEX;
                quote = Quote::default();
                quote.open(c.ch);
            } else if c.ch == b'<' && c.next == b'<' && c.next2 != b'=' {
                if after_def {
                    after_def = false;
                    if let Some(first) = prev_word.first_mut() {
                        *first = 0;
                    }
                }
                s.colour_to(c.i - 1, state);
                c.i += 1;
                c.next = c.next2;
                s.colour_to(c.i, OP);
                if b"\"'`-~".contains(&c.next2) || alpha_high(c.next2) {
                    if prefer {
                        if sure_heredoc(s, c.i - 1, &mut prev_word) {
                            state = HERE_DELIM;
                            here.state = 0;
                        }
                    } else if !not_heredoc(s, c.i - 1) {
                        state = HERE_DELIM;
                        here.state = 0;
                    }
                }
                prefer = state != HERE_DELIM;
            } else if c.ch == b':' {
                after_def = false;
                s.colour_to(c.i - 1, state);
                if c.next == b':' {
                    s.colour_to(c.i + 1, OP);
                    c.advance();
                    state = DEFAULT;
                    prefer = false;
                } else if word(c.next) {
                    state = SYMBOL;
                } else if b"@$".contains(&c.next) && word(c.next2) {
                    c.advance();
                    state = SYMBOL;
                } else if ((c.next == b'@' && c.next2 == b'@')
                    || (c.next == b'$' && c.next2 == b'-'))
                    && word(s.byte(c.i + 3, 32))
                {
                    state = SYMBOL;
                    if c.next == b'$' {
                        s.colour_to(c.i + 3, SYMBOL);
                        state = DEFAULT;
                    }
                    c.i += 3;
                    c.ch = s.byte(c.i, 32);
                    c.next = s.byte(c.i + 1, 32);
                } else if c.next == b'$' && special(c.next2) {
                    c.i += 2;
                    c.ch = c.next2;
                    c.next = s.byte(c.i + 1, 32);
                    s.colour_to(c.i, SYMBOL);
                    state = DEFAULT;
                } else if operator_name(c.next) {
                    let mut coloring = true;
                    match c.next {
                        b'[' => {
                            if c.next2 == b']' {
                                let tmp = s.byte(c.i + 3, 32);
                                if tmp == b'=' {
                                    c.i += 3;
                                    c.ch = tmp;
                                    c.next = s.byte(c.i + 1, 32);
                                } else {
                                    c.i += 2;
                                    c.ch = c.next2;
                                    c.next = tmp;
                                }
                            } else {
                                coloring = false;
                            }
                        }
                        b'*' => {
                            if c.next2 == b'*' {
                                c.i += 2;
                                c.ch = c.next2;
                                c.next = s.byte(c.i + 1, 32);
                            } else {
                                c.advance();
                            }
                        }
                        b'!' => {
                            if b"=~".contains(&c.next2) {
                                c.i += 2;
                                c.ch = c.next2;
                                c.next = s.byte(c.i + 1, 32);
                            } else {
                                c.advance();
                            }
                        }
                        b'<' => {
                            if c.next2 == b'<' {
                                c.i += 2;
                                c.ch = c.next2;
                                c.next = s.byte(c.i + 1, 32);
                            } else if c.next2 == b'=' {
                                let tmp = s.byte(c.i + 3, 32);
                                if tmp == b'>' {
                                    c.i += 3;
                                    c.ch = tmp;
                                    c.next = s.byte(c.i + 1, 32);
                                } else {
                                    c.i += 2;
                                    c.ch = c.next2;
                                    c.next = tmp;
                                }
                            } else {
                                c.advance();
                            }
                        }
                        _ => c.advance(),
                    }
                    if coloring {
                        s.colour_to(c.i, SYMBOL);
                        state = DEFAULT;
                    }
                } else if !prefer && !space(c.next) {
                    s.colour_to(c.i, SYMBOL);
                    state = DEFAULT;
                } else {
                    s.colour_to(c.i, OP);
                    state = DEFAULT;
                    prefer = true;
                }
            } else if c.ch == b'%' && !after_def {
                s.colour_to(c.i - 1, state);
                let mut found = false;
                let hit = b"qQrwWxiIs".iter().position(|&ch| ch == c.next);
                if let Some(hit) = hit.filter(|_| !word(c.next2)) {
                    quote = Quote::default();
                    state = [Q, QQ, QR, W, QW, QX, I, QI, QS][hit];
                    quote.open(c.next2);
                    c.i += 2;
                    c.ch = c.next2;
                    c.next = s.byte(c.i + 1, 32);
                    found = true;
                } else if (prefer || (!whitespace(c.next) && c.next != b'=')) && !word(c.next) {
                    quote = Quote::default();
                    state = QQ;
                    quote.open(c.next);
                    c.advance();
                    found = true;
                }
                if !found {
                    s.colour_to(c.i, OP);
                    prefer = true;
                }
            } else if c.ch == b'?' {
                after_def = false;
                s.colour_to(c.i - 1, state);
                if c.next >= 128 {
                    prefer = false;
                    let width = s.character_width(c.i + 1);
                    c.next = s.byte(c.i + 1 + width, 32);
                    if word(c.next) {
                        s.colour_to(c.i, OP);
                        c.i += width;
                        state = WORD;
                    } else {
                        c.i += width;
                        s.colour_to(c.i, NUMBER);
                    }
                } else if !(if alnum(c.next) {
                    !word(c.next2)
                } else {
                    !space(c.next)
                }) {
                    s.colour_to(c.i, OP);
                    prefer = (c.next as i8) <= 32;
                } else {
                    state = NUMBER;
                    real_number = false;
                }
            } else if support::operator(c.ch as i8 as i32) || c.ch == b'.' {
                s.colour_to(c.i - 1, state);
                if after_def && c.ch != b'.' {
                    after_def = false;
                    if let Some(first) = prev_word.first_mut() {
                        *first = 0;
                    }
                    if c.next == b'@' && b"+-!".contains(&c.ch) {
                        c.ch = c.next;
                        c.next = c.next2;
                        c.i += 1;
                    }
                }
                s.colour_to(c.i, OP);
                if c.ch == b'{' {
                    inner.braces += 1;
                    prefer = true;
                } else if c.ch == b'}' {
                    inner.braces -= 1;
                    if inner.braces < 0 && !inner.stack.is_empty() {
                        s.colour_to(c.i, OP);
                        inner.exit(&mut state, &mut quote);
                    } else {
                        prefer = false;
                    }
                } else {
                    prefer = !b")] .".contains(&c.ch);
                }
            } else if eol(c.ch) {
                after_def = false;
                if (c.ch == 13 || (c.ch == 10 && prev != 13)) && prev != 92 {
                    prefer = true;
                }
            }
            if after_def && state != DEFAULT {
                after_def = false;
            }
        } else if state == WORD {
            if c.ch == b'.' || !word(c.ch) {
                if c.ch == b'='
                    && word(prev)
                    && (c.next == b'(' || whitespace(c.next))
                    && (prev_word == b"def" || follows_dot(s, s.segment() as isize))
                {
                } else if c.ch == b':' && word(prev) && whitespace(c.next) {
                    s.colour_to(c.i, SYMBOL);
                    state = DEFAULT;
                    prefer = true;
                } else if b"?!".contains(&c.ch) && word(prev) && !word(c.next) {
                } else if eol(c.ch) && is_match(s, end, c.i - 7, b"__END__") {
                    s.colour_to(c.i, DATA);
                    state = DATA;
                    prefer = false;
                } else {
                    let style =
                        classify_word(s, words, classifier, c.i, c.ch, c.next, &mut prev_word);
                    match style {
                        WORD => {
                            after_def = prev_word == b"def";
                            prefer=list(&prev_word,b"and begin break case do else elsif if next return when unless until not or");
                        }
                        DEMOTED | DEF | PREFER_RE => prefer = true,
                        IDENT => prefer = eol(c.ch),
                        _ => prefer = false,
                    }
                    if c.ch == b'.' {
                        after_def = style == DEF;
                    }
                    c.redo(&mut state);
                }
            }
        } else if state == NUMBER {
            if !real_number {
                if c.ch != 92 || eol(c.next) {
                    s.colour_to(c.i, state);
                    state = DEFAULT;
                    prefer = false;
                } else if b"CM".contains(&c.next) && c.next2 == b'-' {
                    c.i += 2;
                    c.ch = c.next2;
                    c.next = s.byte(c.i + 1, 32);
                } else if c.next == b'c' {
                    c.advance();
                } else {
                    let width = escape_length(s, c.i + 1, &mut c.next, c.next2);
                    c.i += width;
                    s.colour_to(c.i.min(end - 1), state);
                    state = DEFAULT;
                    prefer = false;
                    c.ch = c.next;
                    c.next = s.byte(c.i + 1, 32);
                }
            } else if word(c.ch) || (c.ch == b'.' && c.next.is_ascii_digit()) {
            } else if c.ch == b'.' && c.next == b'.' {
                s.colour_to(c.i - 1, state);
                c.redo(&mut state);
            } else {
                s.colour_to(c.i - 1, state);
                c.redo(&mut state);
                prefer = false;
            }
        } else if state == COMMENT {
            if eol(c.ch) {
                s.colour_to(c.i - 1, state);
                state = DEFAULT;
            }
        } else if state == HERE_DELIM {
            if here.state == 0 {
                here.state = 1;
                here.delimiter.clear();
                if b"-~".contains(&c.ch) {
                    here.indent = true;
                    c.advance();
                } else {
                    here.indent = false;
                }
                if eol(c.ch) {
                    state = DEFAULT;
                    prefer = false;
                } else {
                    here.quote = c.ch;
                    here.quoted = b"'\"`".contains(&c.ch);
                    if !here.quoted {
                        here.delimiter.push(c.ch);
                    }
                }
            } else if here.state == 1 {
                if eol(c.ch) {
                    s.colour_to(c.i - 1, state);
                    state = DEFAULT;
                    c.i -= 1;
                    c.next = c.ch;
                    prefer = false;
                } else if here.quoted {
                    if c.ch == here.quote {
                        s.colour_to(c.i, state);
                        state = DEFAULT;
                        prefer = false;
                    } else {
                        if c.ch == 92 && !eol(c.next) {
                            c.advance();
                        }
                        here.delimiter.push(c.ch);
                    }
                } else if word(c.ch) {
                    here.delimiter.push(c.ch);
                } else {
                    s.colour_to(c.i - 1, state);
                    c.redo(&mut state);
                    prefer = false;
                }
                if here.delimiter.len() >= 255 {
                    s.colour_to(c.i - 1, state);
                    state = ERROR;
                    prefer = false;
                }
            }
        } else if matches!(state, HERE_Q | HERE_QQ | HERE_QX) {
            if c.ch == 92 && !eol(c.next) {
                c.advance();
            } else if c.ch == b'#' && state != HERE_Q && b"{@$".contains(&c.next) {
                if c.next == b'{' {
                    if inner.stack.len() < 5 {
                        s.colour_to(c.i - 1, state);
                        s.colour_to(c.i + 1, OP);
                        inner.enter(&mut state, quote);
                        prefer = true;
                        c.advance();
                    }
                } else {
                    interpolate_variable(s, state, &mut c);
                }
            } else if !here.indent {
                let delim_end = here
                    .delimiter
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(here.delimiter.len());
                if eol(prev) && is_match(s, end, c.i, &here.delimiter[..delim_end]) {
                    s.colour_to(c.i - 1, state);
                    c.i += here.delimiter.len() as isize - 1;
                    c.next = s.byte(c.i + 1, 32);
                    if eol(c.next) {
                        s.colour_to(c.i, HERE_DELIM);
                        state = DEFAULT;
                        here.state = 0;
                        prefer = false;
                    }
                }
            } else {
                let delim_end = here
                    .delimiter
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(here.delimiter.len());
                if eol(c.next)
                    && indented_delim(
                        s,
                        c.i - here.delimiter.len() as isize + 1,
                        end,
                        &here.delimiter[..delim_end],
                    )
                {
                    s.colour_to(c.i - here.delimiter.len() as isize, state);
                    s.colour_to(c.i, HERE_DELIM);
                    state = DEFAULT;
                    prefer = false;
                    here.state = 0;
                }
            }
        } else if matches!(state, CLASS_VAR | INSTANCE | SYMBOL) {
            if state == SYMBOL
                && ((b"!?".contains(&c.ch) && c.next != b'=')
                    || (c.ch == b'='
                        && c.next != b'~'
                        && c.next != b'>'
                        && (c.next != b'=' || c.next2 == b'>')))
            {
                s.colour_to(c.i, state);
                state = DEFAULT;
                prefer = false;
            } else if !word(c.ch) {
                s.colour_to(c.i - 1, state);
                c.redo(&mut state);
                prefer = false;
            }
        } else if state == GLOBAL {
            if !word(c.ch) {
                if prev == b'$' {
                    if c.ch == b'-' {
                        c.advance();
                    }
                    s.colour_to(c.i, state);
                    state = DEFAULT;
                } else {
                    s.colour_to(c.i - 1, state);
                    c.redo(&mut state);
                }
                prefer = false;
            }
        } else if state == POD {
            if whitespace(c.ch)
                && c.i > 5
                && eol(s.byte(c.i - 5, 0))
                && is_match(s, end, c.i - 4, b"=end")
            {
                s.colour_to(c.i - 1, state);
                state = DEFAULT;
                prefer = false;
            }
        } else if state == REGEX || state == QR {
            if c.ch == 92 && quote.up != 92 {
                c.advance();
            } else if c.ch == quote.down {
                quote.count -= 1;
                if quote.count == 0 {
                    while alpha(c.next) {
                        c.i += 1;
                        c.ch = c.next;
                        c.next = s.byte(c.i + 1, 32);
                    }
                    s.colour_to(c.i, state);
                    state = DEFAULT;
                    prefer = false;
                }
            } else if c.ch == quote.up {
                quote.count += 1;
            } else if c.ch == b'#' {
                if c.next == b'{' {
                    if inner.stack.len() < 5 {
                        s.colour_to(c.i - 1, state);
                        s.colour_to(c.i + 1, OP);
                        inner.enter(&mut state, quote);
                        prefer = true;
                        c.advance();
                    }
                } else if b"@$".contains(&c.next) {
                    interpolate_variable(s, state, &mut c);
                } else {
                    s.colour_to(c.i - 1, state);
                    let mut escaped = false;
                    loop {
                        c.i += 1;
                        if c.i >= end {
                            break;
                        }
                        c.ch = s.byte(c.i, 32);
                        if c.ch == 92 {
                            escaped = true;
                        } else if eol(c.ch) {
                            s.colour_to(c.i - 1, COMMENT);
                            break;
                        } else if escaped {
                            escaped = false;
                        } else if c.ch == quote.down {
                            c.i -= 1;
                            c.ch = s.byte(c.i, 0);
                            break;
                        }
                    }
                    c.next = s.byte(c.i + 1, 32);
                }
            }
        } else if percent(state) || matches!(state, STRING | CHARACTER | BACKTICKS) {
            if quote.down == 0 && !space(c.ch) {
                quote.open(c.ch);
            } else if c.ch == 92 && quote.up != 92 {
                c.advance();
            } else if c.ch == quote.down {
                quote.count -= 1;
                if quote.count == 0 {
                    s.colour_to(c.i, state);
                    state = DEFAULT;
                    prefer = false;
                }
            } else if c.ch == quote.up {
                quote.count += 1;
            } else if c.ch == b'#' && interpolable(state) {
                if c.next == b'{' {
                    if inner.stack.len() < 5 {
                        s.colour_to(c.i - 1, state);
                        s.colour_to(c.i + 1, OP);
                        inner.enter(&mut state, quote);
                        prefer = true;
                        c.advance();
                    }
                } else if b"@$".contains(&c.next) {
                    interpolate_variable(s, state, &mut c);
                }
            }
        }
        if state == ERROR {
            break;
        }
        prev = c.ch;
        c.i += 1;
    }
    if state == WORD {
        classify_word(s, words, classifier, end, 0, 0, &mut prev_word);
    } else {
        s.colour_to(end - 1, state);
    }
    s.flush();
}
fn comment_line(s: Source, line: isize) -> bool {
    for i in s.line_start(line)..s.line_start(line + 1) - 1 {
        let ch = s.byte(i, 0);
        if ch == b'#' {
            return true;
        } else if !tab_space(ch) {
            return false;
        }
    }
    false
}
unsafe fn notex_ruby_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
    flags: u32,
) {
    let s = Source(raw);
    let (mut start, mut length, mut init) = (start as isize, length as isize, init);
    synchronize(s, &mut start, &mut length, &mut init);
    let end = start + length;
    let mut visible = 0;
    let mut line = s.line(start);
    let mut previous = if start == 0 {
        0
    } else {
        s.level(line) & 0xfff & !0x400
    };
    let mut current = previous;
    let mut prev_ch = 0;
    let mut next = s.byte(start, 0);
    let mut style_next = s.style(start);
    let mut style_prev = if start <= 1 {
        DEFAULT
    } else {
        s.style(start - 1)
    };
    let mut method = 0;
    let mut parens = 0;
    let mut heredoc = false;
    for i in start..end {
        let ch = next;
        next = s.byte(i + 1, 32);
        let style = style_next;
        style_next = s.style(i + 1);
        let eol = (ch == 13 && next != 10) || ch == 10;
        if flags & 2 != 0 && eol && comment_line(s, line) {
            if !comment_line(s, line - 1) && comment_line(s, line + 1) {
                current += 1;
            } else if comment_line(s, line - 1) && !comment_line(s, line + 1) {
                current -= 1;
            }
        }
        if style == COMMENT {
            if flags & 2 != 0 && style_prev != COMMENT {
                if next == b'{' {
                    current += 1;
                } else if next == b'}' && current > 0 {
                    current -= 1;
                }
            }
        } else if style == OP {
            if b"[{(".contains(&ch) {
                current += 1;
            } else if b"]})".contains(&ch) && current > 0 {
                current -= 1;
            }
        } else if style == WORD && style_next != WORD {
            let word = prev_word(s, i, WORD);
            if word == b"end" {
                if current > 0 {
                    current -= 1;
                }
            } else if word == b"def" {
                current += 1;
                method = 1;
            } else if list(
                &word,
                b"if class module begin case do while unless until for",
            ) {
                current += 1;
            }
        } else if style == HERE_DELIM && !heredoc {
            if style_prev == OP && prev_ch == b'<' && s.byte(i - 2, 32) == b'<' {
                current += 1;
                heredoc = true;
            } else if style_next != HERE_DELIM {
                current -= 1;
            }
        } else if style == QW || style == W {
            if style_prev != style {
                current += 1;
            }
            if style_next != style {
                current -= 1;
            }
        }
        if method != 0 {
            if method == 1 {
                if style == OP {
                    method = 2;
                } else if matches!(style, DEF | DEMOTED | CLASS) || ident_style(style) {
                    method = 3;
                } else if !(style == WORD || tab_space(ch)) {
                    method = 0;
                }
            }
            if method == 2 || method == 3 {
                if eol_char(next) || next == b'#' {
                    method = 0;
                } else if next == b'(' || (next as i8) <= 32 {
                    if ch == b'=' && (method == 3 || prev_ch == b']') {
                        method = 0;
                    } else {
                        method = 4;
                        parens = 0;
                    }
                }
            } else if method == 4 {
                if style == OP {
                    if ch == b'(' {
                        parens += 1;
                    } else if ch == b')' {
                        parens -= 1;
                    } else if parens == 0 {
                        method = 0;
                        if ch == b'=' && current > 0 {
                            current -= 1;
                        }
                    }
                } else if parens == 0 && !tab_space(ch) {
                    method = 0;
                }
            }
        }
        if eol || i == end - 1 {
            let mut level = previous;
            if visible == 0 && flags & 1 != 0 {
                level |= 0x1000;
            }
            if current > previous && visible > 0 {
                level |= 0x2000;
            }
            s.set_level(line, level | 0x400);
            line += 1;
            previous = current;
            visible = 0;
            method = 0;
            parens = 0;
            heredoc = false;
        } else if !space(ch) {
            visible += 1;
        }
        prev_ch = ch;
        style_prev = style;
    }
}
fn eol_char(ch: u8) -> bool {
    eol(ch)
}

use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule},
    option_set::OptionSet,
    sub_styles::{SubStyles, WordClassifier},
    word_list::WordList,
};
use std::ffi::{CStr, c_char};

const SCLEX_RUBY: i32 = 22;

const WORD_LISTS: &[&CStr] = &[
    c"Keywords",
];

const STYLE_SUBABLE: &[u8] = &[IDENT as u8];

static LEXICAL_CLASSES: [LexicalClass; 45] = [
    LexicalClass::new(0, c"SCE_RB_DEFAULT", c"default", c"White space"),
    LexicalClass::new(1, c"SCE_RB_ERROR", c"error", c"Error"),
    LexicalClass::new(2, c"SCE_RB_COMMENTLINE", c"comment", c"Comment"),
    LexicalClass::new(3, c"SCE_RB_POD", c"data", c"POD"),
    LexicalClass::new(4, c"SCE_RB_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(5, c"SCE_RB_WORD", c"keyword", c"Keyword"),
    LexicalClass::new(6, c"SCE_RB_STRING", c"literal string", c"Quoted string"),
    LexicalClass::new(7, c"SCE_RB_CHARACTER", c"literal string character", c"Quoted string"),
    LexicalClass::new(8, c"SCE_RB_CLASSNAME", c"identifier", c"Class name definition"),
    LexicalClass::new(9, c"SCE_RB_DEFNAME", c"identifier", c"Function or method name definition"),
    LexicalClass::new(10, c"SCE_RB_OPERATOR", c"operator", c"Operator"),
    LexicalClass::new(11, c"SCE_RB_IDENTIFIER", c"identifier", c"Identifiers"),
    LexicalClass::new(12, c"SCE_RB_REGEX", c"literal regex", c"RegEx"),
    LexicalClass::new(13, c"SCE_RB_GLOBAL", c"identifier", c"Global"),
    LexicalClass::new(14, c"SCE_RB_SYMBOL", c"identifier symbol", c""),
    LexicalClass::new(15, c"SCE_RB_MODULE_NAME", c"identifier", c"Module name"),
    LexicalClass::new(16, c"SCE_RB_INSTANCE_VAR", c"identifier", c"Instance variable"),
    LexicalClass::new(17, c"SCE_RB_CLASS_VAR", c"identifier", c"Class variable"),
    LexicalClass::new(18, c"SCE_RB_BACKTICKS", c"literal string interpolated", c"Back ticks"),
    LexicalClass::new(19, c"SCE_RB_DATASECTION", c"data", c"Data section"),
    LexicalClass::new(20, c"SCE_RB_HERE_DELIM", c"here-doc literal string", c"Here-doc (delimiter)"),
    LexicalClass::new(21, c"SCE_RB_HERE_Q", c"here-doc literal string", c"Here-doc (single quoted, q)"),
    LexicalClass::new(22, c"SCE_RB_HERE_QQ", c"here-doc literal string", c"Here-doc (double quoted, qq)"),
    LexicalClass::new(23, c"SCE_RB_HERE_QX", c"here-doc literal string", c"Here-doc (back ticks, qx)"),
    LexicalClass::new(24, c"SCE_RB_STRING_Q", c"literal string", c"Single quoted string, generic"),
    LexicalClass::new(25, c"SCE_RB_STRING_QQ", c"literal string interpolated", c"qq = double quoted string"),
    LexicalClass::new(26, c"SCE_RB_STRING_QX", c"literal string interpolated", c"qx = back ticks"),
    LexicalClass::new(27, c"SCE_RB_STRING_QR", c"literal regex", c"qr = regex"),
    LexicalClass::new(28, c"SCE_RB_STRING_QW", c"literal string interpolated", c"qw = array"),
    LexicalClass::new(29, c"SCE_RB_WORD_DEMOTED", c"keyword", c"Keyword demoted"),
    LexicalClass::new(30, c"SCE_RB_STDIN", c"file", c"Standard input stream"),
    LexicalClass::new(31, c"SCE_RB_STDOUT", c"file", c"Standard output stream"),
    LexicalClass::new(32, c"", c"predefined", c""),
    LexicalClass::new(33, c"", c"predefined", c""),
    LexicalClass::new(34, c"", c"predefined", c""),
    LexicalClass::new(35, c"", c"predefined", c""),
    LexicalClass::new(36, c"", c"predefined", c""),
    LexicalClass::new(37, c"", c"predefined", c""),
    LexicalClass::new(38, c"", c"predefined", c""),
    LexicalClass::new(39, c"", c"predefined", c""),
    LexicalClass::new(40, c"SCE_RB_STDERR", c"file", c"Standard error stream"),
    LexicalClass::new(41, c"SCE_RB_STRING_W", c"literal string", c"String array"),
    LexicalClass::new(42, c"SCE_RB_STRING_I", c"literal string", c"Symbol array"),
    LexicalClass::new(43, c"SCE_RB_STRING_QI", c"literal string interpolated", c"Interpolable symbol array"),
    LexicalClass::new(44, c"SCE_RB_STRING_QS", c"identifier symbol", c"Symbol"),
];

struct Options {
    fold_compact: bool,
    fold_comment: bool,
}

/// Lexilla's `LexerRuby`.
struct LexerRuby {
    keywords: WordList,
    options: Options,
    option_set: OptionSet<Options>,
    sub_styles: SubStyles,
}

impl LexerRuby {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_bool("fold.comment", |options: &mut Options| &mut options.fold_comment, "");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: WordList::default(),
            options: Options { fold_compact: true, fold_comment: false },
            option_set,
            sub_styles: SubStyles::new(STYLE_SUBABLE),
        }
    }
}

impl Lexer for LexerRuby {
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
        if n == 0 && self.keywords.set(list, false) { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let lists: [*const WordList; 1] = [&self.keywords];
        let classifier: *const WordClassifier = self.sub_styles.classifier(IDENT);
        unsafe {
            notex_ruby_lex(
                Source::of(&mut source).0,
                lists.as_ptr().cast(),
                classifier.cast(),
                start,
                length as usize,
                init_style,
            )
        }
    }
    fn fold(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let flags = u32::from(self.options.fold_compact) | (u32::from(self.options.fold_comment) << 1);
        unsafe { notex_ruby_fold(Source::of(&mut source).0, start, length as usize, init_style, flags) }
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
        c"ruby".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_RUBY
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerRuby::new()))
}

pub static LEXER_MODULE: LexerModule = LexerModule {
    language: SCLEX_RUBY,
    name: c"ruby",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
