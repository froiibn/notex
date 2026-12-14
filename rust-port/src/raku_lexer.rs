//! Raku lexer and folding algorithms migrated from LexRaku.cxx.
//! Copyright Mark Reay and Neil Hodgson. See lexilla/License.txt.
use crate::lexlib::support;
use std::ffi::c_void;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 2;
const EMBED: i32 = 3;
const POD: i32 = 4;
const HERE_Q: i32 = 6;
const HERE_QQ: i32 = 7;
const STRING: i32 = 8;
const Q: i32 = 9;
const QQ: i32 = 10;
const QLANG: i32 = 11;
const STRING_VAR: i32 = 12;
const REGEX: i32 = 13;
const REGEX_VAR: i32 = 14;
const ADVERB: i32 = 15;
const NUMBER: i32 = 16;
const OP: i32 = 18;
const WORD: i32 = 19;
const FUNCTION: i32 = 20;
const IDENT: i32 = 21;
const TYPEDEF: i32 = 22;
const MU: i32 = 23;
const POSITIONAL: i32 = 24;
const ASSOCIATIVE: i32 = 25;
const CALLABLE: i32 = 26;
const GRAMMAR: i32 = 27;
const CLASS: i32 = 28;
fn member(ch: i32, s: &[u8]) -> bool {
    (0..128).contains(&ch) && s.contains(&(ch as u8))
}
fn digit(ch: i32, base: i32) -> bool {
    ch >= 48 && ch < 48 + base.min(10)
        || base > 10 && ((ch >= 65 && ch < 65 + base - 10) || (ch >= 97 && ch < 97 + base - 10))
}
fn alpha(ch: i32) -> bool {
    member(ch, b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ")
}
fn alnum(ch: i32) -> bool {
    alpha(ch) || digit(ch, 10)
}
fn newline(ch: i32) -> bool {
    ch == 10 || ch == 13
}
fn whitespace(ch: i32) -> bool {
    member(ch, b" \t\r\n")
}
fn ascii_word(ch: i32) -> bool {
    alnum(ch) || member(ch, b"-_")
}
fn word(ch: i32) -> bool {
    if ch > 127 {
        matches!(support::category(ch), 0..=4)
    } else {
        ascii_word(ch)
    }
}
fn word_start(ch: i32) -> bool {
    ch != 45 && word(ch)
}
fn number(ch: i32, base: i32) -> bool {
    if ch > 127 {
        matches!(support::category(ch), 8..=10)
    } else {
        digit(ch, base)
    }
}
fn op_ascii(ch: i32) -> bool {
    member(ch, b"^&\\()-+=|{}[]:;<>,?!.~")
}
fn operator(ch: i32) -> bool {
    op_ascii(ch)
        || matches!(
            ch,
            0x2208
                | 0x2209
                | 0x220B
                | 0x220C
                | 0x2216
                | 0x2229
                | 0x222A
                | 0x2282
                | 0x2283
                | 0x2284
                | 0x2285
                | 0x2286
                | 0x2287
                | 0x2288
                | 0x2289
                | 0x228D
                | 0x228E
                | 0x2296
        )
}
fn bracket_close(ch: i32) -> i32 {
    match support::category(ch) {
        18 => match ch {
            0x3c => 0x3e,
            0x2208 => 0x220b,
            0x2209 => 0x220c,
            0x220a => 0x220d,
            0x2215 => 0x29f5,
            0x2243 => 0x22cd,
            0x2298 => 0x29b8,
            0x22a6 => 0x2ade,
            0x22a8 => 0x2ae4,
            0x22a9 => 0x2ae3,
            0x22ab => 0x2ae5,
            0x22f2 => 0x22fa,
            0x22f3 => 0x22fb,
            0x22f4 => 0x22fc,
            0x22f6 => 0x22fd,
            0x22f7 => 0x22fe,
            0xff1c => 0xff1e,
            _ => ch + 1,
        },
        13 => match ch {
            0x5b => 0x5d,
            0x7b => 0x7d,
            0x298d => 0x2990,
            0x298f => 0x298e,
            0xff3b => 0xff3d,
            0xff5b => 0xff5d,
            _ => ch + 1,
        },
        15 => ch + 1,
        _ => 0,
    }
}
#[derive(Default)]
struct Delim {
    open: i32,
    close: [i32; 2],
    interpolate: bool,
    count: i16,
}
impl Delim {
    fn closer(&self, ch: i32) -> bool {
        self.close.contains(&ch)
    }
    fn quote(&mut self, ch: i32) -> bool {
        self.close = [0, 0];
        self.interpolate = true;
        self.close[0] = match ch {
            39 => {
                self.interpolate = false;
                39
            }
            34 => 34,
            0x2018 => {
                self.interpolate = false;
                0x2019
            }
            0x201c => 0x201d,
            0x201d => 0x201c,
            0x201e => {
                self.close[1] = 0x201d;
                0x201c
            }
            0xff62 => {
                self.interpolate = false;
                0xff63
            }
            _ => return false,
        };
        self.open = ch;
        self.count = 1;
        true
    }
}
fn adjacent(ch: i32) -> bool {
    !alnum(ch) && !member(ch, b"_()'")
}
fn precede(ch: i32) -> bool {
    !alnum(ch) && ch != 95
}
fn ident_precede(ch: i32) -> bool {
    !alnum(ch) && !member(ch, b"_@$%")
}
fn valid_delim(ch: i32) -> bool {
    !alnum(ch) && ch != 58
}
fn delim_close(ch: i32) -> i32 {
    let close = bracket_close(ch);
    if close == 0 && valid_delim(ch) {
        ch
    } else {
        close
    }
}
fn match_range(sc: &Context, length: isize, ch: i32) -> bool {
    (1..length).any(|pos| sc.relative_character(pos) == ch && sc.ch_prev != 92)
}
fn previous(sc: &Context) -> i32 {
    for pos in (-(sc.current_pos as isize) + 1..=-1).rev() {
        let ch = sc.relative_character(pos);
        if !whitespace(ch) {
            return ch;
        }
    }
    0
}
fn qlang(sc: &Context, length: isize) -> i32 {
    if !precede(sc.ch_prev) {
        return -1;
    }
    if sc.ch == 81 && adjacent(sc.ch_next) {
        7
    } else if sc.ch == 113 {
        match sc.ch_next {
            120 => 10,
            119 => 11,
            113 => match sc.relative_character(2) {
                120 => 13,
                119 => {
                    if sc.relative_character(3) == 119 {
                        15
                    } else {
                        14
                    }
                }
                _ => 12,
            },
            _ => 9,
        }
    } else if sc.ch == 60 && match_range(sc, length, 62) {
        8
    } else {
        -1
    }
}
fn regex(sc: &Context) -> i32 {
    if !precede(sc.ch_prev) {
        return -1;
    }
    match sc.ch {
        114 if sc.ch_next == 120 => 5,
        116 | 84 if member(sc.ch_next, b"rR") => 6,
        109 if adjacent(sc.ch_next) => 2,
        115 | 83 if adjacent(sc.ch_next) => 1,
        121 if adjacent(sc.ch_next) => 3,
        47 if op_ascii(previous(sc)) => 0,
        _ => -1,
    }
}
fn repeat(sc: &Context, ch: i32, length: isize) -> isize {
    let mut n = 0;
    while n < length && sc.relative_character(n) == ch {
        n += 1;
    }
    n
}
fn length_to_delim(sc: &Context, dp: &Delim, length: isize) -> isize {
    let (mut open, mut close) = (0i16, 0i16);
    let mut escaped = false;
    let opener = if dp.open == dp.close[0] { 0 } else { dp.open };
    for pos in 0..length {
        let prev = sc.relative_character(pos - 1);
        let ch = sc.relative_character(pos);
        if open == 0 && close == dp.count {
            return pos;
        } else if escaped {
            escaped = false;
        } else if ch == 92 {
            escaped = true;
        } else if ch == opener {
            open = open.wrapping_add(1);
        } else if dp.closer(ch) {
            if open > 0 {
                open -= 1;
            } else if dp.count > 1 && close < dp.count - 1 {
                if close > 1 {
                    if dp.closer(prev) {
                        close = close.wrapping_add(1);
                    } else {
                        close = 0;
                    }
                } else {
                    close = close.wrapping_add(1);
                }
            } else {
                close = close.wrapping_add(1);
                if close > 1 && !dp.closer(prev) {
                    close = 0;
                }
            }
        } else if newline(ch) {
            open = 0;
            close = 0;
        }
    }
    -1
}
fn end_heredoc(sc: &Context, s: Source, length: isize, delim: &[u8]) -> isize {
    let mut new_line = false;
    let mut idx = 0usize;
    for n in 0..length {
        let ch = s.byte(sc.current_pos as isize + n, 0);
        if new_line {
            if idx >= delim.len() || delim[idx] == 0 {
                return n;
            }
            if ch != delim[idx] {
                idx = 0;
            } else {
                idx += 1;
            }
        }
        if idx == 0 {
            new_line = newline(ch as i8 as i32);
        }
    }
    -1
}
fn next_char(sc: &Context, length: isize) -> isize {
    let mut n = 1;
    while n < length && whitespace(sc.relative_character(n)) {
        n += 1;
    }
    n
}
fn token(sc: &Context, length: isize, offset: isize) -> (isize, Vec<u8>) {
    let mut out = Vec::new();
    let limit = 99.min(length);
    let mut n = 0;
    while n < limit {
        let ch = sc.relative_character(n + offset);
        if !word(ch) {
            break;
        }
        out.push(ch as u8);
        n += 1;
    }
    if let Some(z) = out.iter().position(|&c| c == 0) {
        out.truncate(z);
    }
    (n, out)
}
fn string_vars(sc: &mut Context, length: isize, var: i32) {
    let state = sc.state;
    for _ in 0..length {
        if sc.state == var && !word(sc.ch) {
            sc.set_state(state);
        } else if sc.ch_prev != 92 && member(sc.ch, b"$@") && word_start(sc.ch_next) {
            sc.set_state(var);
        }
        sc.forward(1);
    }
}
fn twin(sc: &mut Context, length: isize, kind: &mut i32, dp: &Delim) -> bool {
    if matches!(*kind, 1 | 3 | 6) {
        *kind = -1;
        if dp.closer(sc.ch_prev) {
            sc.forward(1);
        }
        if dp.closer(dp.open) {
            return true;
        }
        let len = next_char(sc, length);
        if sc.relative_character(len) == dp.open {
            sc.forward(len);
            return true;
        }
    }
    false
}
fn reg_start(
    sc: &mut Context,
    mut length: isize,
    kind: i32,
    adverbs: &mut Vec<u8>,
    dp: &mut Delim,
) -> bool {
    let start = sc.current_pos;
    let original = length;
    let target = sc.state;
    let mut state = DEFAULT;
    let mut text = Vec::new();
    dp.open = 0;
    let mut got_adverbs = false;
    let mut got_ident = false;
    sc.set_state(state);
    while (dp.open == 0 || !got_adverbs) && sc.more {
        let was_space = whitespace(sc.ch);
        if !got_adverbs && was_space {
            sc.forward(next_char(sc, length));
        }
        length = original - (sc.current_pos - start) as isize;
        if dp.open == 0 && !got_ident && kind == 4 && alpha(sc.ch) {
            let mut sym = false;
            while sc.more {
                sc.set_state(IDENT);
                while sc.more && (alnum(sc.ch_next) || member(sc.ch_next, b"_-")) {
                    sc.forward(1);
                }
                sc.forward(1);
                if sym && sc.ch == 62 {
                    sc.set_state(OP);
                    sc.forward(1);
                    break;
                } else if kind == 4 && sc.matches(b":sym<") {
                    sc.set_state(ADVERB);
                    sc.forward(4);
                    sc.set_state(OP);
                    sc.forward(1);
                    sym = true;
                } else {
                    break;
                }
            }
            sc.set_state(state);
            got_ident = true;
        } else if !got_adverbs
            && sc.ch == 58
            && !(dp.open == 0 && got_ident)
            && !(dp.open > 0 && kind >= 7)
        {
            sc.set_state(ADVERB);
            while alnum(sc.ch_next) && sc.more {
                sc.forward(1);
                text.push(sc.ch as u8);
            }
            text.push(32);
            sc.forward(1);
            sc.set_state(state);
        } else if dp.open == 0 && (was_space || adjacent(sc.ch)) && valid_delim(sc.ch) {
            state = target;
            sc.set_state(state);
            dp.open = sc.ch;
            dp.count = if kind < 7 {
                1
            } else {
                repeat(sc, dp.open, length) as i16
            };
            sc.forward(dp.count as isize);
        } else {
            if got_adverbs {
                break;
            }
            got_adverbs = true;
        }
    }
    *adverbs = text;
    dp.close = [delim_close(dp.open), 0];
    dp.close[0] > 0
}
fn has_adverb(adverbs: &[u8], word: &[u8]) -> bool {
    adverbs.split(|&b| b == 32).any(|w| w == word)
}
fn contains_qto(s: Source, start: isize, end: isize) -> bool {
    let mut buf = Vec::new();
    for i in start..end {
        if s.style(i) == ADVERB {
            buf.push(s.byte(i, 0));
        }
    }
    buf.windows(3).any(|w| w == b":to")
}
unsafe fn notex_raku_lex(
    raw: *mut c_void,
    words: *const c_void,
    mut start: usize,
    mut length: usize,
    mut init: i32,
) {
    let s = Source(raw);
    let mut embedded = Delim::default();
    let mut string = Delim::default();
    let mut reg = Delim::default();
    let mut here_delim = Vec::new();
    let mut here_state = 0;
    let mut num_state = 0;
    let mut decimals = 0i16;
    let mut last_word = Vec::new();
    let mut last_adverb = Vec::new();
    let mut adverbs = Vec::new();
    let mut detect = -1;
    let mut new_start = start;
    if init != DEFAULT {
        while new_start > 0 {
            new_start -= 1;
            if s.style(new_start as isize) == DEFAULT {
                break;
            }
        }
        if (init == HERE_Q || init == HERE_QQ) && new_start > 0 {
            new_start = s.line_start(s.line(new_start as isize)) as usize;
        }
    } else {
        let line = s.line(new_start as isize);
        if line > 0 {
            let previous = s.line_start(line - 1);
            if contains_qto(s, previous, new_start as isize) {
                new_start = previous as usize;
            }
        }
    }
    if new_start < start {
        init = DEFAULT;
        length += start - new_start;
        start = new_start;
    }
    let mut sc = Context::new(s, start, length, init);
    while sc.more {
        let remaining = (length as isize).wrapping_sub((sc.current_pos - start) as isize);
        match sc.state {
            OP => sc.set_state(DEFAULT),
            COMMENT => {
                if newline(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            EMBED => {
                let n = length_to_delim(&sc, &embedded, remaining);
                if n >= 0 {
                    sc.forward(n);
                    sc.set_state(DEFAULT);
                } else {
                    sc.forward(remaining);
                }
            }
            POD => {
                if sc.at_line_start && sc.matches(b"=end pod") {
                    sc.forward(8);
                    sc.set_state(DEFAULT);
                }
            }
            STRING => {
                let n = length_to_delim(&sc, &string, remaining);
                if n >= 0 {
                    if string.interpolate {
                        string_vars(&mut sc, n, STRING_VAR);
                    } else {
                        sc.forward(n);
                    }
                    sc.set_state(DEFAULT);
                } else {
                    sc.forward(remaining);
                }
            }
            Q | QQ | QLANG => {
                if reg.count == 1 && reg.closer(sc.ch_prev) {
                    sc.set_state(DEFAULT);
                } else {
                    let n = length_to_delim(&sc, &reg, remaining);
                    if n >= 0 {
                        if has_adverb(&adverbs, b"to") {
                            here_delim = (-1..n - reg.count as isize)
                                .map(|i| sc.relative_character(i) as u8)
                                .collect();
                            here_state = HERE_Q;
                        }
                        if sc.state == QQ || has_adverb(&adverbs, b"qq") {
                            string_vars(&mut sc, n, STRING_VAR);
                            here_state = HERE_QQ;
                        } else {
                            sc.forward(n);
                        }
                        sc.set_state(DEFAULT);
                    } else {
                        sc.forward(remaining);
                    }
                }
            }
            HERE_Q | HERE_QQ => {
                let n = end_heredoc(&sc, s, remaining, &here_delim);
                if n >= 0 {
                    if sc.state == HERE_QQ {
                        string_vars(&mut sc, n, STRING_VAR);
                    } else {
                        sc.forward(n);
                    }
                    sc.set_state(DEFAULT);
                } else {
                    sc.forward(remaining);
                }
                here_delim.clear();
            }
            REGEX => {
                while sc.state == REGEX {
                    if reg.count == 1 && reg.closer(sc.ch_prev) {
                        if twin(&mut sc, remaining, &mut detect, &reg) {
                            continue;
                        }
                        sc.set_state(DEFAULT);
                        break;
                    } else {
                        let n = length_to_delim(&sc, &reg, remaining);
                        if n >= 0 {
                            string_vars(&mut sc, n, REGEX_VAR);
                            if twin(&mut sc, remaining, &mut detect, &reg) {
                                continue;
                            }
                            sc.set_state(DEFAULT);
                            break;
                        } else {
                            sc.forward(remaining);
                            break;
                        }
                    }
                }
            }
            NUMBER => 'number: {
                if sc.ch == 46 {
                    if sc.ch_next == 46 {
                        sc.set_state(OP);
                        sc.forward(1);
                        if sc.ch_next == 46 {
                            sc.forward(1);
                        }
                        break 'number;
                    } else if num_state > 3 && (decimals < 1 || num_state == 8) {
                        decimals = decimals.wrapping_add(1);
                        sc.forward(1);
                    } else {
                        sc.set_state(DEFAULT);
                        break 'number;
                    }
                }
                let base = match num_state {
                    1 => 2,
                    2 => 8,
                    4 => 16,
                    5 | 8 => 10,
                    _ => 0,
                };
                if base != 0 && !number(sc.ch, base) {
                    sc.set_state(DEFAULT);
                }
            }
            WORD | FUNCTION | TYPEDEF | ADVERB | MU | POSITIONAL | ASSOCIATIVE | CALLABLE
            | IDENT | GRAMMAR | CLASS => sc.set_state(DEFAULT),
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.ch == 35 {
                sc.set_state(COMMENT);
            } else if sc.at_line_start && sc.matches(b"=begin pod") {
                sc.set_state(POD);
                sc.forward(10);
            } else if sc.ch_prev != 92 && string.quote(sc.ch) {
                sc.set_state(STRING);
            } else {
                detect = qlang(&sc, remaining);
                if detect >= 0 {
                    let mut state = QLANG;
                    let mut forward = 1;
                    if detect > 7 {
                        state = Q;
                        if detect == 8 {
                            forward = 0;
                        }
                    }
                    if detect > 9 {
                        if detect == 12 {
                            state = QQ;
                        }
                        forward += 1;
                    }
                    if detect > 12 {
                        forward += 1;
                    }
                    if detect == 15 {
                        forward += 1;
                    }
                    if adjacent(sc.relative(forward)) || detect == 7 {
                        sc.set_state(state);
                        sc.forward(forward);
                        adverbs.clear();
                        if reg_start(&mut sc, remaining, detect, &mut adverbs, &mut reg) {
                            sc.set_state(state);
                        }
                    }
                } else {
                    detect = regex(&sc);
                    if detect >= 0
                        || [b"regex".as_slice(), b"rule", b"token"].contains(&last_word.as_slice())
                    {
                        if detect == -1 {
                            last_word.clear();
                            detect = 4;
                        }
                        let mut forward = 0;
                        if detect > 0 && detect != 4 {
                            forward += 1;
                        }
                        if detect > 4 {
                            forward += 1;
                        }
                        if adjacent(sc.relative(forward)) || detect == 0 {
                            sc.set_state(REGEX);
                            sc.forward(forward);
                            adverbs.clear();
                            if reg_start(&mut sc, remaining, detect, &mut adverbs, &mut reg) {
                                sc.set_state(REGEX);
                            }
                        }
                    } else if ident_precede(sc.ch_prev)
                        && (number(sc.ch, 10)
                            || (sc.ch == 118 && number(sc.ch_next, 10) && last_word == b"use"))
                    {
                        num_state = 5;
                        decimals = 0;
                        sc.set_state(NUMBER);
                        if sc.ch == 118 {
                            sc.forward(1);
                        }
                        if last_word == b"use" {
                            num_state = 8;
                        } else if sc.ch == 48 {
                            num_state = match sc.ch_next {
                                98 => 1,
                                111 => 2,
                                120 => 4,
                                _ => 5,
                            };
                            if num_state != 5 {
                                sc.forward(1);
                            }
                        }
                    } else if (sc.current_pos == 0 || sc.at_line_start || ident_precede(sc.ch_prev))
                        && word_start(sc.ch)
                    {
                        let (n, text) = token(&sc, remaining, 0);
                        let style = if keyword(words, 0, &text) {
                            WORD
                        } else if keyword(words, 1, &text) {
                            FUNCTION
                        } else if (2..=5).any(|slot| keyword(words, slot, &text)) {
                            TYPEDEF
                        } else if last_word == b"class" {
                            CLASS
                        } else if last_word == b"grammar" {
                            GRAMMAR
                        } else {
                            IDENT
                        };
                        sc.set_state(style);
                        if last_adverb == b"sym" {
                            sc.set_state(IDENT);
                        }
                        if sc.state != IDENT {
                            last_word = text;
                        }
                        sc.forward(n - 1);
                    } else if sc.ch == 58 && word_start(sc.ch_next) {
                        let (n, text) = token(&sc, remaining, 1);
                        if keyword(words, 6, &text) {
                            sc.set_state(ADVERB);
                            last_adverb = text;
                            sc.forward(n);
                        }
                    } else if member(sc.ch, b"$&%@")
                        && (member(sc.ch_next, b"!*.:<=?^~_/!") || word_start(sc.ch_next))
                    {
                        let state = match sc.ch {
                            36 => MU,
                            64 => POSITIONAL,
                            37 => ASSOCIATIVE,
                            _ => CALLABLE,
                        };
                        sc.set_state(state);
                        sc.forward(1);
                        let mut delimiter = 0;
                        if member(sc.ch, b"_/!") && !ascii_word(sc.ch_next) {
                            delimiter = -1;
                        } else if member(sc.ch, b"!*.:<=?^~") {
                            sc.set_state(OP);
                            if sc.ch == 60 && ascii_word(sc.ch_next) {
                                delimiter = 62;
                            }
                            sc.forward(1);
                            sc.set_state(state);
                        }
                        if delimiter >= 0 {
                            let (n, _) = token(&sc, remaining, 0);
                            sc.forward(n - 1);
                            if delimiter > 0 && sc.ch_next == delimiter {
                                sc.forward(1);
                                sc.set_state(OP);
                            }
                        }
                    } else if operator(sc.ch) {
                        sc.set_state(OP);
                    } else if !here_delim.is_empty() && sc.at_line_end {
                        if newline(sc.ch) {
                            sc.forward(1);
                        }
                        sc.set_state(here_state);
                    }
                }
            }
            if sc.state == OP && member(sc.ch, b";}") {
                last_word.clear();
                last_adverb.clear();
            }
        } else if sc.state == COMMENT
            && sc.ch_prev == 35
            && sc.ch == 96
            && bracket_close(sc.ch_next) > 0
        {
            sc.forward(1);
            embedded.open = sc.ch;
            embedded.close[0] = bracket_close(embedded.open);
            if embedded.close[0] > 0 {
                embedded.count = repeat(&sc, embedded.open, remaining) as i16;
                sc.set_state(EMBED);
                sc.forward(embedded.count as isize - 1);
            }
        }
        sc.forward(1);
    }
    sc.complete();
}
fn comment_line(s: Source, line: isize) -> bool {
    for i in s.line_start(line)..s.line_start(line + 1) - 1 {
        let ch = s.byte(i, 0);
        if ch == 35 && s.style(i) == COMMENT && s.byte(i + 1, 0) != 96 {
            return true;
        } else if ch != 32 && ch != 9 {
            return false;
        }
    }
    false
}
unsafe fn notex_raku_fold(
    raw: *mut c_void,
    mut start: usize,
    length: usize,
    flags: u32,
) {
    if flags & 1 == 0 {
        return;
    }
    let s = Source(raw);
    let end = start + length;
    let mut line = s.line(start as isize);
    if start > 0 && line > 0 {
        while line > 0 && s.style(start as isize) != DEFAULT {
            line -= 1;
            start = s.line_start(line) as usize;
        }
        line = s.line(start as isize);
    }
    let mut line_start = start;
    let mut next_line = s.line_start(line + 1) as usize;
    let mut previous = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut current = previous;
    let mut ch_next = s.byte(start as isize, 0);
    let mut style_previous = if start > 0 {
        s.style(start as isize - 1)
    } else {
        0
    };
    let mut style_next = s.style(start as isize);
    let mut next_start_style = s.style(next_line as isize);
    let mut visible = 0;
    let mut was_multi = false;
    for i in start..end {
        let ch = ch_next as i8 as i32;
        ch_next = s.byte(i as isize + 1, 32);
        let style = style_next;
        style_next = s.style(i as isize + 1);
        let eol = i == next_line.wrapping_sub(1);
        let at_start = i == line_start;
        if flags & 2 != 0 {
            if flags & 8 != 0 {
                if style == COMMENT
                    && at_start
                    && ch == 35
                    && ch_next == 96
                    && next_start_style == EMBED
                {
                    current += 1;
                    was_multi = true;
                } else if style == EMBED && at_start && next_start_style != EMBED {
                    current -= 1;
                }
            }
            if !was_multi && eol && style_previous == COMMENT && comment_line(s, line) {
                if !comment_line(s, line - 1) && comment_line(s, line + 1) {
                    current += 1;
                } else if comment_line(s, line - 1) && !comment_line(s, line + 1) {
                    current -= 1;
                }
            }
            if flags & 16 != 0 && at_start && style == POD {
                if s.matches(i as isize, b"=begin") {
                    current += 1;
                } else if s.matches(i as isize, b"=end") {
                    current -= 1;
                }
            }
        }
        if style == OP {
            if ch == 123 {
                if current < previous {
                    previous -= 1;
                }
                current += 1;
            } else if ch == 125 {
                current -= 1;
            }
        }
        if eol {
            let mut level = previous | (current << 16);
            if visible == 0 && flags & 4 != 0 {
                level |= 0x1000;
            }
            if current > previous && visible > 0 {
                level |= 0x2000;
            }
            if level != s.level(line) {
                s.set_level(line, level);
            }
            line += 1;
            line_start = next_line;
            next_line = s.line_start(line + 1) as usize;
            next_start_style = s.style(next_line as isize);
            previous = current;
            visible = 0;
            was_multi = false;
        }
        if !(ch == 32 || (9..=13).contains(&ch)) {
            visible += 1;
        }
        style_previous = style;
    }
    s.set_level(line, previous | (s.level(line) & !0xfff));
}

use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, into_raw},
    module::{Create, LexerModule},
    option_set::OptionSet,
    word_list::WordList,
};
use std::ffi::{CStr, c_char};

const SCLEX_RAKU: i32 = 131;

const WORD_LISTS: &[&CStr] = &[
    c"Keywords and identifiers",
    c"Functions",
    c"Types basic",
    c"Types composite",
    c"Types domain-specific",
    c"Types exception",
    c"Adverbs",
];

struct Options {
    fold: bool,
    fold_compact: bool,
    fold_comment: bool,
    fold_comment_multiline: bool,
    fold_comment_pod: bool,
}

/// Lexilla's `LexerRaku`. The word lists are keywords, functions, typesBasic,
/// typesComposite, typesDomainSpecific, typesExceptions and adverbs.
struct LexerRaku {
    options: Options,
    option_set: OptionSet<Options>,
    keywords: [WordList; 7],
}

impl LexerRaku {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.comment", |options: &mut Options| &mut options.fold_comment, "");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_bool("fold.raku.comment.multiline", |options: &mut Options| &mut options.fold_comment_multiline, "Set this property to 0 to disable folding multi-line comments when fold.comment=1.");
        option_set.define_bool("fold.raku.comment.pod", |options: &mut Options| &mut options.fold_comment_pod, "Set this property to 0 to disable folding POD comments when fold.comment=1.");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            options: Options {
                fold: true,
                fold_compact: false,
                fold_comment: true,
                fold_comment_multiline: true,
                fold_comment_pod: true,
            },
            option_set,
            keywords: std::array::from_fn(|_| WordList::default()),
        }
    }
}

impl Lexer for LexerRaku {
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
        let changed = usize::try_from(n)
            .ok()
            .and_then(|n| self.keywords.get_mut(n))
            .is_some_and(|words| words.set(list, false));
        if changed { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let lists: [*const WordList; 7] = std::array::from_fn(|n| &self.keywords[n] as *const WordList);
        unsafe { notex_raku_lex(Source::of(&mut source).0, lists.as_ptr().cast(), start, length as usize, init_style) }
    }
    fn fold(&mut self, start: usize, length: Position, _init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let options = &self.options;
        let flags = u32::from(options.fold)
            | (u32::from(options.fold_comment) << 1)
            | (u32::from(options.fold_compact) << 2)
            | (u32::from(options.fold_comment_multiline) << 3)
            | (u32::from(options.fold_comment_pod) << 4);
        unsafe { notex_raku_fold(Source::of(&mut source).0, start, length as usize, flags) }
    }
    fn get_name(&mut self) -> *const c_char {
        c"raku".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_RAKU
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerRaku::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_RAKU,
    name: c"raku",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
