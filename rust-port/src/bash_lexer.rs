//! Bash lexical state machine, migrated from LexBash.cxx.
//! Copyright Neil Hodgson / Kein-Hong Man. See lexilla/License.txt.
use crate::lexlib::support;
use std::ffi::c_void;
use support::{Context, Source, classify, keyword};
const DEFAULT: i32 = 0;
const ERROR: i32 = 1;
const COMMENT: i32 = 2;
const NUMBER: i32 = 3;
const WORD: i32 = 4;
const STRING: i32 = 5;
const CHARACTER: i32 = 6;
const OP: i32 = 7;
const IDENT: i32 = 8;
const SCALAR: i32 = 9;
const PARAM: i32 = 10;
const BACKTICKS: i32 = 11;
const HERE_DELIM: i32 = 12;
const HERE: i32 = 13;
const BODY: i32 = 0;
const START: i32 = 1;
const CMD_WORD: i32 = 2;
const TEST: i32 = 3;
const SINGLE: i32 = 4;
const DOUBLE: i32 = 5;
const ARITH: i32 = 6;
const DELIMITER: i32 = 7;
const LITERAL: i32 = 0;
const CSTRING: i32 = 1;
const QSTRING: i32 = 2;
const LSTRING: i32 = 3;
const HEREDOC: i32 = 4;
const BACKTICK: i32 = 5;
const PARAMETER: i32 = 6;
const COMMAND: i32 = 7;
const INSIDE: i32 = 8;
const ARITHMETIC: i32 = 9;
fn mask(s: i32) -> i32 {
    s & !0x40
}
fn member(ch: i32, s: &[u8]) -> bool {
    (0..128).contains(&ch) && s.contains(&(ch as u8))
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn word_start(ch: i32) -> bool {
    alpha(ch) || ch == 95
}
fn word(ch: i32) -> bool {
    alpha(ch) || digit(ch) || member(ch, b"._+-")
}
fn param(ch: i32) -> bool {
    alpha(ch) || digit(ch) || ch == 95
}
fn meta(ch: i32) -> bool {
    member(ch, b"|&;()<> \t\r\n\0")
}
fn operator(ch: i32) -> bool {
    member(ch, b"^&%()-+=|{}[]:;>,*/<?!.~@")
}
fn heredoc(ch: i32) -> bool {
    alpha(ch) || member(ch, b"_\\-+!%*,./:?@[]^`{}~")
}
fn heredoc2(ch: i32) -> bool {
    alpha(ch) || digit(ch) || member(ch, b"_-+!%*,./:=?@[]^`{}~")
}
fn bash_digit(ch: i32) -> i32 {
    match ch {
        48..=57 => ch - 48,
        97..=122 => ch - 97 + 10,
        65..=90 => ch - 65 + 36,
        64 => 62,
        95 => 63,
        _ => 65,
    }
}
fn opposite(ch: i32) -> i32 {
    match ch {
        40 => 41,
        91 => 93,
        123 => 125,
        60 => 62,
        _ => ch,
    }
}
fn in_list(token: &[u8], list: &[u8]) -> bool {
    list.split(|&c| c == 32).any(|w| w == token)
}
fn cmd_delim(token: &[u8]) -> bool {
    in_list(token, b"| || |& & && ; ;; ( ) { }")
}
fn glob(sc: &Context) -> isize {
    let (mut len, mut count, mut hash) = (0, 0, 0);
    loop {
        len += 1;
        let ch = sc.relative_character(len);
        if ch == 0 {
            return 0;
        }
        if space(ch) {
            return 0;
        } else if member(ch, b"'\"") {
            if hash != 2 {
                return 0;
            }
        } else if ch == 35 && hash == 0 {
            hash = if len == 1 { 2 } else { 1 };
        } else if ch == 40 {
            count += 1;
        } else if ch == 41 {
            if count == 0 {
                return if hash != 0 { len } else { 0 };
            }
            count -= 1;
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Quote {
    count: i32,
    up: i32,
    down: i32,
    style: i32,
    outer: i32,
    state: i32,
}
impl Quote {
    fn new(up: i32, style: i32, outer: i32, state: i32) -> Self {
        Self {
            count: 1,
            up,
            down: opposite(up),
            style,
            outer,
            state,
        }
    }
}
#[derive(Default)]
struct Quotes {
    current: Quote,
    stack: Vec<Quote>,
    state: i32,
    continuation: bool,
    nested: bool,
    substitution: i32,
    inside: i32,
    backtick: u32,
    special: Vec<u8>,
}
impl Quotes {
    fn empty(&self) -> bool {
        self.current.up == 0
    }
    fn start(&mut self, up: i32, style: i32, outer: i32, state: i32) {
        if self.empty() {
            self.current = Quote::new(up, style, outer, state);
            if style == BACKTICK {
                self.backtick += 1;
            }
        } else {
            self.push(up, style, outer, state);
        }
    }
    fn push(&mut self, up: i32, style: i32, outer: i32, state: i32) {
        if self.stack.len() >= 7 {
            return;
        }
        self.stack.push(self.current);
        self.current = Quote::new(up, style, outer, state);
        if style == BACKTICK {
            self.backtick += 1;
        }
    }
    fn pop(&mut self) {
        if self.stack.is_empty() {
            self.state = 0;
            self.inside = 0;
            self.backtick = 0;
            self.current = Quote::default();
            return;
        }
        if self.backtick != 0 && self.current.style == BACKTICK {
            self.backtick -= 1;
        }
        if self.inside != 0 && self.current.style == INSIDE {
            self.inside = if self.stack.iter().any(|q| q.style == INSIDE) {
                0x40
            } else {
                0
            };
        }
        self.current = self.stack.pop().unwrap();
    }
    fn countdown(&mut self, sc: &mut Context, cmd: &mut i32) -> bool {
        self.current.count -= 1;
        while self.current.count > 0 && sc.ch_next == self.current.down {
            self.current.count -= 1;
            sc.forward(1);
        }
        if self.current.count == 0 {
            *cmd = self.current.state;
            let outer = self.current.outer;
            self.pop();
            sc.forward_set_state(outer | self.inside);
            true
        } else {
            false
        }
    }
    fn expand(&mut self, sc: &mut Context, cmd: &mut i32, mut styling: bool) {
        let old_cmd = *cmd;
        let state = sc.state;
        let mut style = LITERAL;
        self.state = state;
        sc.set_state(SCALAR);
        sc.forward(1);
        match sc.ch {
            123 => {
                style = PARAMETER;
                sc.change_state(PARAM);
            }
            39 => {
                style = CSTRING;
                sc.change_state(STRING);
            }
            34 => {
                style = LSTRING;
                sc.change_state(STRING);
            }
            40 | 91 => {
                if sc.ch == 91 || sc.ch_next == 40 {
                    style = ARITHMETIC;
                    *cmd = ARITH;
                    sc.change_state(OP);
                } else if styling && self.substitution >= 1 {
                    style = INSIDE;
                    *cmd = DELIMITER;
                    sc.change_state(OP);
                    if self.substitution == 2 {
                        self.inside = 0x40;
                    }
                } else {
                    style = COMMAND;
                    sc.change_state(BACKTICKS);
                }
            }
            _ => {
                if !param(sc.ch) && !member(sc.ch, &self.special) {
                    styling = false;
                }
            }
        }
        if !styling {
            sc.change_state(state);
        } else {
            let st = sc.state;
            sc.change_state(st | self.inside);
        }
        if style != LITERAL {
            self.start(sc.ch, style, state, old_cmd);
            sc.forward(1);
        }
    }
    fn escape(&mut self, sc: &mut Context) {
        let mut count = 1u32;
        while sc.ch_next == 92 {
            count += 1;
            sc.forward(1);
        }
        let mut escaped = count & 1 != 0;
        if escaped && member(sc.ch_next, b"\r\n") {
            self.continuation = true;
            if sc.state == IDENT {
                sc.set_state(OP | self.inside);
            }
            return;
        }
        if self.backtick > 0 && self.nested {
            if sc.ch_next == 36 {
                escaped = count.wrapping_shr(self.backtick) & 1 != 0;
            } else if member(sc.ch_next, b"\"'") {
                escaped = (count - 1).wrapping_shr(self.backtick) & 1 == 0;
            } else if sc.ch_next == 96 && escaped {
                let mut m = 1u32.wrapping_shl(self.backtick + 1);
                count += 1;
                escaped = count & (m - 1) == 0;
                if !escaped {
                    let mut remain = count.wrapping_sub(m >> 1);
                    if remain as i32 >= 0 && remain & (m - 1) == 0 {
                        escaped = true;
                        self.backtick += 1;
                    } else if self.backtick > 1 {
                        m >>= 1;
                        remain = count.wrapping_sub(m >> 1);
                        if remain as i32 >= 0 && remain & (m - 1) == 0 {
                            escaped = true;
                            self.backtick -= 1;
                        }
                    }
                }
            }
        }
        if escaped {
            sc.forward(1);
        }
    }
}
#[derive(Default)]
struct HereDoc {
    state: i32,
    quote: i32,
    quoted: bool,
    escaped: bool,
    indent: bool,
    backslashes: i32,
    delimiter: Vec<u8>,
}
fn styling(flags: u32, state: i32) -> bool {
    let bit = match mask(state) {
        STRING => 8,
        BACKTICKS => 16,
        PARAM => 32,
        HERE => 64,
        _ => 0,
    };
    flags & bit != 0
}
#[expect(clippy::too_many_arguments, reason = "The lexer class passes its options and word lists as the original adapter call did")]
unsafe fn notex_bash_lex(
    raw: *mut c_void,
    words: *const c_void,
    identifiers: *const c_void,
    scalars: *const c_void,
    mut start: usize,
    length: usize,
    flags: u32,
    substitution: i32,
    special: *const u8,
    special_len: usize,
) {
    let s = Source(raw);
    let mut here = HereDoc::default();
    let mut quotes = Quotes {
        nested: flags & 128 != 0,
        substitution,
        special: unsafe { std::slice::from_raw_parts(special, special_len) }.to_vec(),
        ..Quotes::default()
    };
    let mut num_base = 0;
    let end = start + length;
    let mut cmd = START;
    let mut ln = s.line(start as isize);
    if ln > 0 && start as isize == s.line_start(ln) {
        ln -= 1;
    }
    loop {
        start = s.line_start(ln) as usize;
        if ln == 0 || s.line_state(ln) == START {
            break;
        }
        ln -= 1;
    }
    let mut sc = Context::new(s, start, end - start, DEFAULT);
    while sc.more {
        if sc.at_line_start {
            let mut state = BODY;
            if !matches!(
                mask(sc.state),
                CHARACTER | STRING | BACKTICKS | HERE | PARAM
            ) {
                if !quotes.continuation && !matches!(cmd, DOUBLE | ARITH) {
                    cmd = START;
                }
                if quotes.empty() {
                    state = cmd;
                }
            }
            quotes.continuation = false;
            s.set_line_state(sc.current_line, state);
        }
        let mut cmd_new = if (CMD_WORD..=ARITH).contains(&cmd) {
            cmd
        } else {
            BODY
        };
        let style_prev = mask(sc.state);
        let inside = quotes.inside;
        match mask(sc.state) {
            OP => {
                sc.set_state(DEFAULT | inside);
                if cmd == DELIMITER {
                    cmd_new = START;
                } else if sc.ch_prev == 92 {
                    cmd_new = cmd;
                }
            }
            WORD => {
                if !word(sc.ch) || sc.matches(b"+=") || sc.matches(b"..") {
                    let token = sc.current(500, false);
                    let sub = classify(identifiers, &token);
                    let id = if sub >= 0 {
                        sub | inside
                    } else {
                        IDENT | inside
                    };
                    let end = space(sc.ch) || meta(sc.ch) || cmd_delim(&[sc.ch as u8]);
                    if cmd == CMD_WORD {
                        if token == b"in" && end {
                            cmd_new = BODY;
                        } else if token == b"do" && end {
                            cmd_new = START;
                        } else {
                            sc.change_state(id);
                        }
                    } else if token == b"test" {
                        if cmd == START && end {
                            cmd_new = TEST;
                        } else {
                            sc.change_state(id);
                        }
                    } else if in_list(
                        &token,
                        b"if elif fi while until else then do done esac eval",
                    ) {
                        if cmd == START && end {
                            cmd_new = START;
                        } else {
                            sc.change_state(id);
                        }
                    } else if in_list(&token, b"for case select") {
                        if cmd == START && end {
                            cmd_new = CMD_WORD;
                        } else {
                            sc.change_state(id);
                        }
                    } else if token.first() == Some(&45) {
                        let test = (token.len() == 2
                            && member(token[1] as i32, b"rwxoRWXOezsfdlpSbctugkTBMACahGLNn"))
                            || in_list(
                                token.get(1..).unwrap_or_default(),
                                b"eq ge gt le lt ne ef nt ot",
                            );
                        if !matches!(cmd, TEST | SINGLE | DOUBLE) || !end || !test {
                            sc.change_state(id);
                        }
                    } else if cmd != START || !(keyword(words, 0, &token) && end) {
                        sc.change_state(id);
                    }
                    sc.set_state(DEFAULT | inside);
                }
            }
            IDENT => {
                if !word(sc.ch) || (cmd == ARITH && !word_start(sc.ch)) {
                    let sub = classify(identifiers, &sc.current(500, false));
                    if sub >= 0 {
                        sc.change_state(sub | inside);
                    }
                    sc.set_state(DEFAULT | inside);
                }
            }
            NUMBER => 'number: {
                let mut d = bash_digit(sc.ch);
                if num_base == 66 {
                    if sc.ch == 35 {
                        let token = sc.current(10, false);
                        let base = token.iter().fold(0, |n, &b| n * 10 + b as i32 - 48);
                        num_base = if base > 64 || token.len() > 2 {
                            65
                        } else {
                            base
                        };
                        if num_base != 65 {
                            break 'number;
                        }
                    } else if digit(sc.ch) {
                        break 'number;
                    }
                } else if num_base == 67 {
                    if digit(sc.ch) || member(sc.ch, b"abcdefABCDEF") {
                        break 'number;
                    }
                } else if num_base == 65 {
                    if d <= 9 {
                        break 'number;
                    }
                } else if d != 65 {
                    if num_base <= 36 && d >= 36 {
                        d -= 26;
                    }
                    if d < num_base {
                        break 'number;
                    }
                    if d <= 9 {
                        num_base = 65;
                        break 'number;
                    }
                }
                if num_base == 65 {
                    sc.change_state(ERROR | inside);
                } else if d < 62
                    || d == 63
                    || (cmd != ARITH && (sc.ch == 45 || (sc.ch == 46 && sc.ch_next != 46)))
                {
                    sc.change_state(IDENT | inside);
                    break 'number;
                }
                sc.set_state(DEFAULT | inside);
            }
            COMMENT => {
                if sc.current_pos as isize == sc.line_end {
                    sc.set_state(DEFAULT | inside);
                }
            }
            HERE_DELIM => {
                if here.state == 0 {
                    here.quote = sc.ch_next;
                    here.quoted = false;
                    here.escaped = false;
                    here.backslashes = 0;
                    here.delimiter.clear();
                    if member(sc.ch_next, b"'\"") {
                        sc.forward(1);
                        here.quoted = true;
                        here.state = 1;
                    } else if heredoc(sc.ch_next) || (sc.ch_next == 61 && cmd != ARITH) {
                        here.state = 1;
                    } else if sc.ch_next == 60 {
                        sc.forward(1);
                        sc.forward_set_state(DEFAULT | inside);
                    } else if space(sc.ch_next) {
                    } else if digit(sc.ch_next)
                        || sc.ch_next == 36
                        || (sc.ch_next == 61 && cmd == ARITH)
                    {
                        sc.change_state(OP | inside);
                        sc.forward_set_state(DEFAULT | inside);
                    } else {
                        here.state = 1;
                    }
                } else if here.state == 1 {
                    if here.quoted && sc.ch == here.quote && here.backslashes & 1 == 0 {
                        sc.forward_set_state(DEFAULT | inside);
                    } else if sc.ch == 92 && here.quote != 39 {
                        here.escaped = true;
                        here.backslashes += 1;
                        if here.backslashes & 1 == 0
                            || (here.quoted && !member(sc.ch_next, b"\"\\"))
                        {
                            here.delimiter.push(sc.ch as u8);
                        }
                    } else if here.quoted
                        || heredoc2(sc.ch)
                        || ((33..=126).contains(&sc.ch) && here.backslashes & 1 != 0)
                    {
                        here.backslashes = 0;
                        here.delimiter.push(sc.ch as u8);
                    } else {
                        sc.set_state(DEFAULT | inside);
                    }
                    if here.delimiter.len() >= 255 {
                        sc.set_state(ERROR | inside);
                        here.state = 0;
                    }
                }
            }
            SCALAR => {
                if !param(sc.ch) {
                    let token = sc.current(500, false);
                    let sub = classify(scalars, token.get(1..).unwrap_or_default());
                    if sub >= 0 {
                        sc.change_state(sub | inside);
                    }
                    if sc.length_current() == 1 {
                        sc.forward(1);
                    }
                    sc.set_state(quotes.state | inside);
                    continue;
                }
            }
            HERE | STRING | PARAM | BACKTICKS => {
                let mut process = true;
                if mask(sc.state) == HERE {
                    if sc.at_line_start && quotes.current.style == HEREDOC {
                        sc.set_state(HERE | inside);
                        if here.indent {
                            while sc.ch == 9 {
                                sc.forward(1);
                            }
                        }
                        if (sc.current_pos + here.delimiter.len()) as isize == sc.line_end
                            && (here.delimiter.is_empty() || sc.matches(&here.delimiter))
                        {
                            if !here.delimiter.is_empty() {
                                sc.set_state(HERE_DELIM | inside);
                                while sc.current_pos as isize != sc.line_end {
                                    sc.forward(1);
                                }
                            }
                            quotes.pop();
                            sc.set_state(DEFAULT | quotes.inside);
                            process = false;
                        }
                    }
                    if here.quoted || here.escaped {
                        process = false;
                    }
                }
                if process {
                    if sc.ch == 92 {
                        if quotes.current.style != LITERAL {
                            quotes.escape(&mut sc);
                        }
                    } else if sc.ch == quotes.current.down {
                        if quotes.countdown(&mut sc, &mut cmd) {
                            continue;
                        }
                    } else if sc.ch == quotes.current.up {
                        if quotes.current.style != PARAMETER {
                            quotes.current.count += 1;
                        }
                    } else if matches!(quotes.current.style, QSTRING | HEREDOC | LSTRING) {
                        let styling = styling(flags, sc.state);
                        if sc.ch == 96 {
                            quotes.push(sc.ch, BACKTICK, sc.state, cmd);
                            if styling {
                                sc.set_state(BACKTICKS | inside);
                            }
                        } else if sc.ch == 36 && !member(sc.ch_next, b"\"'") {
                            quotes.expand(&mut sc, &mut cmd, styling);
                            continue;
                        }
                    } else if matches!(quotes.current.style, COMMAND | PARAMETER | BACKTICK) {
                        let styling = styling(flags, sc.state);
                        if sc.ch == 39 {
                            if styling {
                                quotes.state = sc.state;
                                sc.set_state(CHARACTER | inside);
                            } else {
                                quotes.push(sc.ch, LITERAL, sc.state, cmd);
                            }
                        } else if sc.ch == 34 {
                            quotes.push(sc.ch, QSTRING, sc.state, cmd);
                            if styling {
                                sc.set_state(STRING | inside);
                            }
                        } else if sc.ch == 96 {
                            quotes.push(sc.ch, BACKTICK, sc.state, cmd);
                            if styling {
                                sc.set_state(BACKTICKS | inside);
                            }
                        } else if sc.ch == 36 {
                            quotes.expand(&mut sc, &mut cmd, styling);
                            continue;
                        }
                    }
                }
            }
            CHARACTER
                if sc.ch == 39 => {
                    sc.forward_set_state(quotes.state | inside);
                    continue;
                }
            _ => {}
        }
        if here.state == 1 && sc.current_pos as isize == sc.line_end {
            here.state = 2;
            if here.quoted {
                if mask(sc.state) == HERE_DELIM {
                    sc.change_state(ERROR | inside);
                    sc.set_state(DEFAULT | inside);
                } else {
                    sc.set_state(HERE | inside);
                    quotes.start(-1, HEREDOC, DEFAULT, cmd);
                }
            } else if here.delimiter.is_empty() {
                sc.change_state(ERROR | inside);
                sc.set_state(DEFAULT | inside);
            } else {
                sc.set_state(HERE | inside);
                quotes.start(-1, HEREDOC, DEFAULT, cmd);
            }
        }
        if style_prev != DEFAULT && mask(sc.state) == DEFAULT {
            cmd = cmd_new;
        }
        if mask(sc.state) == DEFAULT {
            if sc.ch == 92 {
                sc.set_state(IDENT | inside);
                quotes.escape(&mut sc);
            } else if digit(sc.ch) {
                sc.set_state(NUMBER | inside);
                num_base = 66;
                if sc.ch == 48 && member(sc.ch_next, b"xX") {
                    num_base = 67;
                    sc.forward(1);
                }
            } else if word_start(sc.ch) {
                sc.set_state((if cmd == ARITH { IDENT } else { WORD }) | inside);
            } else if sc.ch == 35 {
                sc.set_state(
                    (if style_prev != WORD
                        && style_prev != IDENT
                        && (sc.current_pos == 0 || meta(sc.ch_prev))
                    {
                        COMMENT
                    } else {
                        WORD
                    }) | inside,
                );
                if cmd == ARITH {
                    if sc.ch_prev == 91 {
                        sc.set_state(WORD | inside);
                        if sc.ch_next == 35 {
                            sc.forward(1);
                        }
                    } else if sc.matches(b"##^") && (65..=90).contains(&sc.relative(3)) {
                        sc.set_state(IDENT | inside);
                        sc.forward(3);
                    } else if sc.ch_next == 35 && !space(sc.relative(2)) {
                        sc.set_state(IDENT | inside);
                        sc.forward(2);
                    } else if word_start(sc.ch_next) {
                        sc.set_state(IDENT | inside);
                    }
                }
            } else if sc.ch == 34 {
                sc.set_state(STRING | inside);
                quotes.start(sc.ch, QSTRING, DEFAULT, cmd);
            } else if sc.ch == 39 {
                quotes.state = DEFAULT;
                sc.set_state(CHARACTER | inside);
            } else if sc.ch == 96 {
                sc.set_state(BACKTICKS | inside);
                quotes.start(sc.ch, BACKTICK, DEFAULT, cmd);
            } else if sc.ch == 36 {
                quotes.expand(&mut sc, &mut cmd, true);
                continue;
            } else if cmd != ARITH && sc.matches(b"<<") {
                sc.set_state(HERE_DELIM | inside);
                here.state = 0;
                if sc.relative(2) == 45 {
                    here.indent = true;
                    sc.forward(1);
                } else {
                    here.indent = false;
                }
            } else if sc.ch == 45 && cmd != ARITH && sc.ch_prev != 126 && !digit(sc.ch_next) {
                sc.set_state(
                    (if space(sc.ch_prev) || meta(sc.ch_prev) {
                        WORD
                    } else {
                        IDENT
                    }) | inside,
                );
            } else if operator(sc.ch) {
                sc.set_state(OP | inside);
                if matches!(quotes.current.style, ARITHMETIC | INSIDE) {
                    if sc.ch == quotes.current.down {
                        if quotes.countdown(&mut sc, &mut cmd) {
                            continue;
                        }
                    } else if sc.ch == quotes.current.up {
                        quotes.current.count += 1;
                    }
                }
                if cmd != ARITH && sc.ch == 40 && sc.ch_next != 40 {
                    let len = glob(&sc);
                    if len > 1 {
                        sc.set_state(IDENT | inside);
                        sc.forward(len + 1);
                        continue;
                    }
                }
                if cmd == START || cmd == BODY {
                    if sc.matches(b"((") {
                        cmd = ARITH;
                        sc.forward(1);
                    } else if sc.matches(b"[[") && space(sc.relative(2)) {
                        cmd = DOUBLE;
                        sc.forward(1);
                    } else if sc.ch == 91 && space(sc.ch_next) {
                        cmd = SINGLE;
                    }
                }
                if cmd == CMD_WORD && sc.matches(b"((") {
                    cmd = ARITH;
                    sc.forward(2);
                    continue;
                }
                if cmd < DOUBLE {
                    let mut delim = false;
                    if operator(sc.ch_next) && cmd_delim(&[sc.ch as u8, sc.ch_next as u8]) {
                        delim = true;
                        sc.forward(1);
                    }
                    if !delim {
                        delim = cmd_delim(&[sc.ch as u8]);
                    }
                    if delim {
                        cmd = DELIMITER;
                        sc.forward(1);
                        continue;
                    }
                }
                if cmd == ARITH && sc.matches(b"))") {
                    cmd = BODY;
                    sc.forward(1);
                } else if sc.ch == 93 && space(sc.ch_prev) {
                    if cmd == SINGLE {
                        cmd = BODY;
                    } else if cmd == DOUBLE && sc.ch_next == 93 {
                        cmd = BODY;
                        sc.forward(1);
                    }
                }
            }
        }
        sc.forward(1);
    }
    sc.complete();
    if mask(sc.state) == HERE {
        s.invalidate(sc.current_pos as isize, s.length() as isize);
    }
    sc.complete();
}
fn comment_line(s: Source, line: isize) -> bool {
    for pos in s.line_start(line)..s.line_start(line + 1) - 1 {
        let ch = s.byte(pos, 0);
        if ch == 35 {
            return true;
        }
        if ch != 32 && ch != 9 {
            return false;
        }
    }
    false
}
unsafe fn notex_bash_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    mut init: i32,
    flags: u32,
) {
    if flags & 1 == 0 {
        return;
    }
    let s = Source(raw);
    let mut pos = start as isize;
    let end = (start + length) as isize;
    let mut visible = 0;
    let mut line = s.line(pos);
    if line > 0 {
        line -= 1;
        pos = s.line_start(line);
        init = if pos > 0 { s.style(pos - 1) } else { 0 };
    }
    let mut prev_level = s.level(line) & 0xfff;
    let mut current = prev_level;
    let mut ch_next = s.byte(pos, 0);
    let mut style_next = mask(s.style(pos));
    let mut style = mask(init);
    let mut token = Vec::new();
    for i in pos..end {
        let ch = ch_next as i8 as i32;
        ch_next = s.byte(i + 1, 32);
        let prev = style;
        style = style_next;
        style_next = mask(s.style(i + 1));
        let eol = (ch == 13 && ch_next != 10) || ch == 10;
        if flags & 2 != 0 && eol && comment_line(s, line) {
            if !comment_line(s, line - 1) && comment_line(s, line + 1) {
                current += 1;
            } else if comment_line(s, line - 1) && !comment_line(s, line + 1) {
                current -= 1;
            }
        }
        match style {
            WORD => {
                if token.len() < 7 {
                    token.push(ch as u8);
                }
                if style_next != style {
                    if in_list(&token, b"if case do") {
                        current += 1;
                    } else if in_list(&token, b"fi esac done") {
                        current -= 1;
                    }
                    token.clear();
                }
            }
            OP => {
                if ch == 123 {
                    current += 1;
                } else if ch == 125 {
                    current -= 1;
                }
            }
            HERE_DELIM => {
                if prev == HERE {
                    current -= 1;
                } else if prev != HERE_DELIM && ch == 60 && ch_next == 60 && s.byte(i + 2, 32) != 60
                {
                    current += 1;
                }
            }
            HERE
                if style_next == DEFAULT => {
                    current -= 1;
                }
            _ => {}
        }
        if eol {
            let mut lev = prev_level;
            if visible == 0 && flags & 4 != 0 {
                lev |= 0x1000;
            }
            if prev_level < current && visible > 0 {
                lev |= 0x2000;
            }
            if s.level(line) != lev {
                s.set_level(line, lev);
            }
            line += 1;
            prev_level = current;
            visible = 0;
        }
        if !space(ch) {
            visible += 1;
        }
    }
    s.set_level(line, prev_level | (s.level(line) & !0xfff));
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

const SCLEX_BASH: i32 = 62;
const BASH_SPECIAL_PARAMETER: &[u8] = b"*@#?-$!";
/// `CommandSubstitution::Backtick`.
const COMMAND_SUBSTITUTION_BACKTICK: i32 = 0;

const WORD_LISTS: &[&CStr] = &[
    c"Keywords",
];

const STYLE_SUBABLE: &[u8] = &[IDENT as u8, SCALAR as u8];

static LEXICAL_CLASSES: [LexicalClass; 14] = [
    LexicalClass::new(0, c"SCE_SH_DEFAULT", c"default", c"White space"),
    LexicalClass::new(1, c"SCE_SH_ERROR", c"error", c"Error"),
    LexicalClass::new(2, c"SCE_SH_COMMENTLINE", c"comment line", c"Line comment: #"),
    LexicalClass::new(3, c"SCE_SH_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(4, c"SCE_SH_WORD", c"keyword", c"Keyword"),
    LexicalClass::new(5, c"SCE_SH_STRING", c"literal string", c"String"),
    LexicalClass::new(6, c"SCE_SH_CHARACTER", c"literal string", c"Single quoted string"),
    LexicalClass::new(7, c"SCE_SH_OPERATOR", c"operator", c"Operators"),
    LexicalClass::new(8, c"SCE_SH_IDENTIFIER", c"identifier", c"Identifiers"),
    LexicalClass::new(9, c"SCE_SH_SCALAR", c"identifier", c"Scalar variable"),
    LexicalClass::new(10, c"SCE_SH_PARAM", c"identifier", c"Parameter"),
    LexicalClass::new(11, c"SCE_SH_BACKTICKS", c"literal string", c"Backtick quoted command"),
    LexicalClass::new(12, c"SCE_SH_HERE_DELIM", c"operator", c"Heredoc delimiter"),
    LexicalClass::new(13, c"SCE_SH_HERE_Q", c"here-doc literal string", c"Heredoc quoted string"),
];

struct Options {
    fold: bool,
    fold_comment: bool,
    fold_compact: bool,
    styling_inside_string: bool,
    styling_inside_backticks: bool,
    styling_inside_parameter: bool,
    styling_inside_heredoc: bool,
    nested_backticks: bool,
    command_substitution: i32,
    special_parameter: Vec<u8>,
}

/// Lexilla's `LexerBash`.
struct LexerBash {
    keywords: WordList,
    options: Options,
    option_set: OptionSet<Options>,
    sub_styles: SubStyles,
}

impl LexerBash {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.comment", |options: &mut Options| &mut options.fold_comment, "");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_bool("lexer.bash.styling.inside.string", |options: &mut Options| &mut options.styling_inside_string, "Set this property to 1 to highlight shell expansions inside string.");
        option_set.define_bool("lexer.bash.styling.inside.backticks", |options: &mut Options| &mut options.styling_inside_backticks, "Set this property to 1 to highlight shell expansions inside backticks.");
        option_set.define_bool("lexer.bash.styling.inside.parameter", |options: &mut Options| &mut options.styling_inside_parameter, "Set this property to 1 to highlight shell expansions inside ${} parameter expansion.");
        option_set.define_bool("lexer.bash.styling.inside.heredoc", |options: &mut Options| &mut options.styling_inside_heredoc, "Set this property to 1 to highlight shell expansions inside here document.");
        option_set.define_int("lexer.bash.command.substitution", |options: &mut Options| &mut options.command_substitution, "Set how to highlight $() command substitution. 0 (the default) highlighted as backticks. 1 highlighted inside. 2 highlighted inside with extra scope tracking.");
        option_set.define_bool("lexer.bash.nested.backticks", |options: &mut Options| &mut options.nested_backticks, "Set this property to 0 to disable nested backquoted command substitution.");
        option_set.define_str("lexer.bash.special.parameter", |options: &mut Options| &mut options.special_parameter, "Set shell (default is Bash) special parameters.");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: WordList::default(),
            options: Options {
                fold: false,
                fold_comment: false,
                fold_compact: true,
                styling_inside_string: false,
                styling_inside_backticks: false,
                styling_inside_parameter: false,
                styling_inside_heredoc: false,
                nested_backticks: true,
                command_substitution: COMMAND_SUBSTITUTION_BACKTICK,
                special_parameter: BASH_SPECIAL_PARAMETER.to_vec(),
            },
            option_set,
            sub_styles: SubStyles::new(STYLE_SUBABLE),
        }
    }
}

impl Lexer for LexerBash {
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
    fn lex(&mut self, start: usize, length: Position, _init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let lists: [*const WordList; 1] = [&self.keywords];
        let identifiers: *const WordClassifier = self.sub_styles.classifier(IDENT);
        let scalars: *const WordClassifier = self.sub_styles.classifier(SCALAR);
        let options = &self.options;
        let flags = u32::from(options.fold)
            | (u32::from(options.fold_comment) << 1)
            | (u32::from(options.fold_compact) << 2)
            | (u32::from(options.styling_inside_string) << 3)
            | (u32::from(options.styling_inside_backticks) << 4)
            | (u32::from(options.styling_inside_parameter) << 5)
            | (u32::from(options.styling_inside_heredoc) << 6)
            | (u32::from(options.nested_backticks) << 7);
        let special = if options.special_parameter.is_empty() {
            BASH_SPECIAL_PARAMETER
        } else {
            &options.special_parameter[..]
        };
        unsafe {
            notex_bash_lex(
                Source::of(&mut source).0,
                lists.as_ptr().cast(),
                identifiers.cast(),
                scalars.cast(),
                start,
                length as usize,
                flags,
                options.command_substitution,
                special.as_ptr(),
                special.len(),
            )
        }
    }
    fn fold(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let options = &self.options;
        let flags = u32::from(options.fold) | (u32::from(options.fold_comment) << 1) | (u32::from(options.fold_compact) << 2);
        unsafe { notex_bash_fold(Source::of(&mut source).0, start, length as usize, init_style, flags) }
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
        c"bash".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_BASH
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerBash::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_BASH,
    name: c"bash",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
