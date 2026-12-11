//! Troff requests, escapes, continuations and folding ported from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Source, keyword};
fn white(ch: u8) -> bool {
    ch == b' ' || (b'\t'..=b'\r').contains(&ch)
}
#[derive(Clone, Copy)]
struct Troff {
    source: Source,
    words: *const c_void,
}
impl Troff {
    fn ch(self, p: usize) -> u8 {
        self.source.byte(p as isize, b'\0')
    }
    fn colour(self, p: usize, style: i32) {
        self.source.colour_to(p.wrapping_sub(1) as isize, style);
    }
    fn word(self, a: usize, b: usize) -> Vec<u8> {
        (a..b).map(|i| self.ch(i)).collect()
    }
    fn in_list(self, n: usize, text: &[u8]) -> bool {
        keyword(self.words, n, text)
    }
    fn bracket(self, start: usize, end: usize) -> usize {
        if start > end {
            return 0;
        }
        if self.ch(start) == b'(' {
            return 3.min(end - start + 1);
        }
        if self.ch(start) != b'[' {
            return 1;
        }
        self.delimited(start, end, b']')
    }
    fn quote(self, start: usize, end: usize) -> usize {
        if start > end {
            0
        } else {
            self.delimited(start, end, self.ch(start))
        }
    }
    fn delimited(self, start: usize, end: usize, delimiter: u8) -> usize {
        let mut i = start + 1;
        while i <= end {
            if self.ch(i) == delimiter {
                return i - start + 1;
            }
            if self.ch(i) != b'\\' {
                i += 1;
                continue;
            }
            i += 1;
            if i > end {
                break;
            }
            match self.ch(i) {
                b'*' | b'$' | b'V' | b'n' => {
                    i += 1;
                    i += self.bracket(i, end);
                }
                b'A' | b'B' | b'R' => {
                    i += 1;
                    i += self.quote(i, end);
                }
                _ => i += self.bracket(i, end),
            }
        }
        end - start + 1
    }
    fn escape(self, start: usize, end: usize, state: i32) -> usize {
        let mut i = start;
        let line = self.source.line(start as isize);
        if self.ch(i) != b'\\' {
            return 1;
        }
        self.colour(i, 0);
        i += 1;
        if i > end {
            return i - start;
        }
        match self.ch(i) {
            b'"' | b'#' => {
                self.colour(end + 1, 6);
                if self.ch(i) == b'#' {
                    self.source.set_line_state(line, state);
                }
                return end - start + 1;
            }
            b'*' | b'$' | b'V' | b'f' | b'F' | b'g' | b'k' | b'm' | b'M' | b'O' | b'Y' => {
                let style = match self.ch(i) {
                    b'*' => 8,
                    b'$' => 9,
                    b'V' => 14,
                    b'f' | b'F' => 10,
                    b'g' | b'k' => 11,
                    b'm' | b'M' => 12,
                    b'O' => 15,
                    _ => 26,
                };
                i += 1;
                i += self.bracket(i, end);
                self.colour(i, style);
            }
            b'n' => {
                i += 1;
                if matches!(self.ch(i), b'+' | b'-') {
                    i += 1;
                }
                if i <= end {
                    i += self.bracket(i, end);
                    self.colour(i, 11);
                }
            }
            b's' => {
                i += 1;
                if i > end {
                    return i - start;
                }
                if matches!(self.ch(i), b'+' | b'-') {
                    i += 1;
                }
                if self.ch(i) == b'\'' {
                    i += self.quote(i, end);
                } else if self.ch(i) == b'(' {
                    i += 1;
                    if i > end {
                        return i - start;
                    }
                    if matches!(self.ch(i), b'+' | b'-') {
                        i += 1;
                    }
                    i += 2.min(end.saturating_sub(i));
                } else {
                    i += self.bracket(i, end);
                }
                self.colour(i, 16);
            }
            b'{' => {
                i += 1;
                self.colour(i, 4);
                self.line(i, end, state);
                return end - start + 1;
            }
            b'}' => {
                i += 1;
                self.colour(i, 4);
            }
            b'\r' | b'\n' => {
                self.colour(end + 1, 13);
                i += 1;
                self.source.set_line_state(line, state);
            }
            b'!' => {
                self.colour(end + 1, 17);
                return end - start + 1;
            }
            b'?' => {
                i += 1;
                while i <= end {
                    if self.source.matches(i as isize, b"\\?") {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                self.colour(i, 17);
            }
            b'R' | b'b' | b'A' | b'B' | b'C' | b'N' | b'D' | b'l' | b'L' | b'h' | b'v' | b'H'
            | b'o' | b'S' | b'w' | b'x' | b'X' | b'Z' => {
                let style = match self.ch(i) {
                    b'R' => 11,
                    b'b' | b'C' | b'N' => 13,
                    b'A' | b'B' => 18,
                    b'D' | b'l' | b'L' => 19,
                    b'h' | b'v' => 20,
                    b'H' => 21,
                    b'o' => 22,
                    b'S' => 23,
                    b'w' => 24,
                    b'x' => 25,
                    b'X' => 26,
                    _ => 27,
                };
                i += 1;
                i += self.quote(i, end);
                self.colour(i, style);
            }
            b'z' => {
                i += 2.min(end - i);
                self.colour(i, 27);
            }
            _ => {
                i += self.bracket(i, end);
                self.colour(i, 13);
            }
        }
        i - start
    }
    fn number(self, start: usize, end: usize) -> usize {
        if !self.ch(start).is_ascii_digit() {
            return 0;
        }
        self.colour(start, 0);
        let mut i = start + 1;
        while i <= end && self.ch(i).is_ascii_digit() {
            i += 1;
        }
        if i <= end {
            if self.ch(i) == b'.' {
                i += 1;
                while i <= end && self.ch(i).is_ascii_digit() {
                    i += 1;
                }
            }
            if i <= end && (self.ch(i) == 0 || b"ciPpmMnuvsf".contains(&self.ch(i))) {
                i += 1;
            }
        }
        self.colour(i, 3);
        i - start
    }
    fn line(self, start: usize, end: usize, mut state: i32) {
        if start > end {
            return;
        }
        let line = self.source.line(start as isize);
        self.source.set_line_state(line, 0);
        let mut i = start;
        if state == 4 {
            if self.ch(i) == b'.' {
                i += 1;
                let command = i;
                while i <= end && !white(self.ch(i)) {
                    i += 1;
                }
                if i > command {
                    let mut endmac = self.word(command, i);
                    if endmac == b"." {
                        endmac.clear();
                    }
                    let mut a = start;
                    while a > 0 && !matches!(self.source.buffer_style(a as isize - 1), 1 | 2) {
                        a -= 1;
                    }
                    let mut b = a;
                    while b < self.source.length() && !white(self.ch(b)) {
                        b += 1;
                    }
                    if self.word(a, b) == endmac {
                        self.line(start, end, 0);
                        return;
                    }
                }
            }
            self.colour(end + 1, 7);
            self.source.set_line_state(line, 4);
            return;
        }
        if state == 3 {
            while i <= end && white(self.ch(i)) {
                i += 1;
            }
        }
        if matches!(state, 0 | 3) && matches!(self.ch(i), b'.' | b'\'') {
            i += 1;
            while i <= end && white(self.ch(i)) {
                i += 1;
            }
            let command = i;
            while i <= end && !white(self.ch(i)) {
                i += 1;
            }
            if command == i {
                self.colour(end + 1, 1);
                return;
            }
            let word = self.word(command, i);
            if word == b"\\\"" {
                self.colour(end + 1, 6);
                return;
            }
            if word == b"\\}" {
                self.colour(end + 1, 4);
                return;
            }
            let request = if self.in_list(0, &word) { 1 } else { 2 };
            if self.in_list(3, &word) {
                while i <= end && white(self.ch(i)) && !matches!(self.ch(i), b'\r' | b'\n') {
                    i += 1;
                }
                self.colour(i, request);
                self.colour(end + 1, 0);
                self.source.set_line_state(line, 4);
                return;
            }
            if self.in_list(2, &word) {
                self.colour(i, request);
                self.colour(i, 0);
                self.line(i, end, 3);
                return;
            }
            if self.in_list(1, &word) {
                self.colour(i, request);
                while i <= end && white(self.ch(i)) {
                    i += 1;
                }
                if i > end {
                    return;
                }
                if self.ch(i) == b'!' {
                    i += 1;
                    self.colour(i, 4);
                }
                if i > end {
                    return;
                }
                if self.ch(i) == b'\'' {
                    i += 1;
                    while i <= end && self.ch(i) != b'\'' {
                        i += self.escape(i, end, state);
                    }
                    if i > end {
                        return;
                    }
                    i += 1;
                    while i <= end && self.ch(i) != b'\'' {
                        i += self.escape(i, end, state);
                    }
                    if i > end {
                        return;
                    }
                    i += 1;
                } else {
                    let mut braces = 0;
                    while i <= end && (braces > 0 || !white(self.ch(i))) {
                        match self.ch(i) {
                            b'(' => {
                                braces += 1;
                                i += 1;
                            }
                            b')' => {
                                braces -= 1;
                                i += 1;
                            }
                            _ => {
                                let n = self.number(i, end);
                                i += n;
                                if n == 0 {
                                    i += self.escape(i, end, state);
                                }
                            }
                        }
                    }
                }
                self.colour(i, 0);
                self.line(i, end, 3);
                return;
            }
            state = request;
            self.colour(i, request);
        }
        while i <= end {
            if state == 2 && self.ch(i) == b'"' {
                self.colour(i, 0);
                i += 1;
                while i <= end && self.ch(i) != b'"' {
                    self.colour(i, 5);
                    i += self.escape(i, end, state);
                }
                if self.ch(i) == b'"' {
                    i += 1;
                }
                self.colour(i, 5);
                continue;
            }
            if matches!(state, 1 | 2) {
                let n = self.number(i, end);
                i += n;
                if n > 0 {
                    continue;
                }
            }
            i += self.escape(i, end, state);
        }
        self.colour(end + 1, 0);
    }
    fn fold(self, start: usize, length: usize) {
        let source = self.source;
        let mut line = source.line(start as isize);
        let mut previous = source.level(line) & 0xfff;
        let mut current = previous;
        let mut next = self.ch(start);
        let compact = source.property("fold.compact", 1) != 0;
        let mut style_next = source.style(start as isize);
        let mut request = Vec::new();
        for i in start..start + length {
            let ch = next;
            next = self.ch(i + 1);
            let style = style_next;
            style_next = source.style(i as isize + 1);
            let eol = (ch == b'\r' && next != b'\n') || ch == b'\n';
            if style == 4 && ch == b'\\' {
                if next == b'{' {
                    current += 1;
                } else if next == b'}' {
                    current -= 1;
                }
            } else if style != 7 && style_next == 7 {
                current += 1;
            } else if style == 7 && style_next != 7 {
                current -= 1;
            } else if matches!(style, 1 | 2) && !white(ch) {
                request.push(ch);
            }
            if !eol {
                continue;
            }
            let mut level = previous;
            if request.len() > 1 {
                if self.in_list(4, &request[1..]) {
                    current += 1;
                } else {
                    let mut endmac = &request[1..];
                    if endmac == b"." {
                        endmac = &[];
                    }
                    let mut first = line;
                    while first > 0 && source.level(first - 1) >= current {
                        first -= 1;
                    }
                    if first > 0 {
                        let mut a = source.line_start(first).max(0) as usize;
                        while a < source.length() && matches!(source.style(a as isize), 1 | 2) {
                            a += 1;
                        }
                        while a < source.length() && white(self.ch(a)) {
                            a += 1;
                        }
                        while a < source.length() && !white(self.ch(a)) {
                            a += 1;
                        }
                        while a < source.length()
                            && white(self.ch(a))
                            && !matches!(self.ch(a), b'\r' | b'\n')
                        {
                            a += 1;
                        }
                        let mut b = a;
                        while b < source.length() && !white(self.ch(b)) {
                            b += 1;
                        }
                        if self.word(a, b) == endmac {
                            current -= 1;
                        }
                    }
                }
            } else if compact && request == b"." {
                level |= 0x1000;
            }
            if current > previous {
                level |= 0x2000;
            }
            if level != source.level(line) {
                source.set_level(line, level);
            }
            line += 1;
            previous = current;
            request.clear();
        }
        source.set_level(line, previous | (source.level(line) & !0xfff));
    }
}
unsafe fn notex_troff_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
) {
    let source = Source(accessor);
    let troff = Troff { source, words };
    source.start_at(start);
    source.start_segment(start);
    let mut first = start;
    let mut line = source.line(start as isize);
    for i in start..start + length {
        if (troff.ch(i) == b'\r' && troff.ch(i + 1) != b'\n')
            || troff.ch(i) == b'\n'
            || i == start + length - 1
        {
            let state = if line > 0 {
                source.line_state(line - 1)
            } else {
                0
            };
            troff.line(first, i, state);
            first = i + 1;
            line += 1;
        }
    }
}
unsafe fn notex_troff_fold(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
) {
    Troff {
        source: Source(accessor),
        words,
    }
    .fold(start, length);
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_troff(start: usize, length: isize, _: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_troff_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize) }
    }
}

fn lexilla_fold_troff(start: usize, length: isize, _: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_troff_fold(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 137, // SCLEX_TROFF
    name: c"troff",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_troff, folder: Some(lexilla_fold_troff), classes: &[] },
    word_list_descriptions: Some(&[c"Predefined requests", c"Flow control requests/commands with conditionals", c"Flow control requests/commands without conditionals", c"Requests and commands, initiating ignore blocks", c"Requests and commands with end-macros"]),
};
