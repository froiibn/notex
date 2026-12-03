//! Visual Prolog lexical, nested syntax and line-state logic from LexVisualProlog.cxx.
//! Copyright Thomas Linder Puls and Neil Hodgson. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexer_support as support;
use support::{Context, Source, category, keyword, operator};
const DEFAULT: i32 = 0;
const MAJOR: i32 = 1;
const MINOR: i32 = 2;
const DIRECTIVE: i32 = 3;
const BLOCK: i32 = 4;
const LINE: i32 = 5;
const DOC: i32 = 6;
const DOC_ERROR: i32 = 7;
const ID: i32 = 8;
const VARIABLE: i32 = 9;
const ANONYMOUS: i32 = 10;
const NUMBER: i32 = 11;
const OPERATOR: i32 = 12;
const QUOTE: i32 = 16;
const ESCAPE: i32 = 17;
const ESCAPE_ERROR: i32 = 18;
const STRING: i32 = 20;
const STRING_EOL: i32 = 22;
const EMBEDDED: i32 = 23;
const PLACEHOLDER: i32 = 24;
fn lower(ch: i32) -> bool {
    category(ch) == 1
}
fn upper(ch: i32) -> bool {
    category(ch) == 0
}
fn identifier(ch: i32) -> bool {
    ch == 95 || matches!(category(ch),0..=4|8..=10)
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn hex(ch: i32) -> bool {
    digit(ch) || (65..=70).contains(&ch) || (97..=102).contains(&ch)
}
fn line_end(sc: &Context) -> bool {
    sc.current_pos as isize == sc.line_end
}
fn ascii_alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
#[derive(Default)]
struct LineState {
    verbatim: bool,
    quote: i32,
    stack: i32,
}
impl LineState {
    fn unpack(state: i32) -> Self {
        Self {
            verbatim: state >> 31 != 0,
            quote: (state >> 16) & 0x7fff,
            stack: state & 0xffff,
        }
    }
    fn pack(&self) -> i32 {
        ((self.verbatim as i32) << 31) | (self.quote << 16) | (self.stack & 0xffff)
    }
    fn open(&mut self, ch: i32) -> bool {
        if ch > 0x7fff {
            return false;
        }
        self.quote = match ch {
            60 => 62,
            62 => 60,
            40 => 41,
            41 => 40,
            91 => 93,
            93 => 91,
            123 => 125,
            125 => 123,
            95 | 46 | 44 | 59 => return false,
            other => {
                if (11..=21).contains(&category(other)) {
                    other
                } else {
                    return false;
                }
            }
        };
        true
    }
    fn enter(&mut self, kind: i32) {
        if self.stack < 1 << 28 {
            self.stack = (self.stack << 2) | kind
        }
    }
    fn leave(&mut self, kind: i32) {
        if kind == self.current() {
            self.stack >>= 2
        }
    }
    fn current(&self) -> i32 {
        self.stack & 3
    }
    fn kind(&self) -> i32 {
        let mut result = 0;
        let mut shift = 28;
        while shift >= 0 {
            let next = (self.stack >> shift) & 3;
            if result != 2 || next != 1 {
                result = next
            }
            shift -= 2
        }
        result
    }
}
fn lookahead(source: Source, mut pos: isize) -> Vec<u8> {
    while source.byte(pos, b'\n') == b' ' {
        pos += 1
    }
    let mut text = Vec::new();
    for offset in 0..100 {
        let ch = source.byte(pos + offset, b'\n');
        if !lower(ch as i8 as i32) {
            break;
        }
        text.push(ch)
    }
    text
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_visualprolog_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
    flags: u32,
) {
    let source = Source(raw);
    let mut sc = Context::new(source, start, length, initial & 0x7f);
    let mut before_doc = DEFAULT;
    let mut state = if sc.current_line >= 1 {
        LineState::unpack(source.line_state(sc.current_line - 1))
    } else {
        LineState::default()
    };
    let mut new_state = false;
    while sc.more {
        let entry_line = sc.current_line;
        if new_state {
            new_state = false;
            sc.set_state(match state.kind() {
                1 => BLOCK,
                2 => EMBEDDED,
                3 => PLACEHOLDER,
                _ => DEFAULT,
            })
        }
        match sc.state {
            OPERATOR => sc.set_state(DEFAULT),
            NUMBER => {
                if !(0..128).contains(&sc.ch)
                    || !b"0123456789abcdefABCDEFxoXO_".contains(&(sc.ch as u8))
                    || sc.ch == 46 && digit(sc.ch_next)
                {
                    sc.set_state(DEFAULT)
                }
            }
            ID => {
                if !identifier(sc.ch) {
                    let mut text = sc.current(1000, false);
                    if text == b"end" {
                        text = lookahead(source, sc.current_pos as isize)
                    }
                    if keyword(words, 0, &text) {
                        sc.change_state(MAJOR)
                    } else if keyword(words, 1, &text) {
                        sc.change_state(MINOR)
                    }
                    sc.set_state(DEFAULT)
                }
            }
            VARIABLE | ANONYMOUS => {
                if !identifier(sc.ch) {
                    sc.set_state(DEFAULT)
                }
            }
            DIRECTIVE => {
                if !lower(sc.ch) {
                    let text = sc.current(1000, false);
                    if !keyword(words, 2, text.get(1..).unwrap_or_default()) {
                        sc.change_state(ID)
                    }
                    sc.set_state(DEFAULT)
                }
            }
            LINE => {
                if line_end(&sc) {
                    sc.set_state(if state.current() == 1 { BLOCK } else { DEFAULT })
                } else if sc.ch == 64 {
                    before_doc = LINE;
                    sc.set_state(DOC_ERROR)
                }
            }
            BLOCK => {
                if sc.matches(b"*/") {
                    sc.forward(1);
                    state.leave(1);
                    new_state = true
                } else if sc.matches(b"/*") {
                    sc.forward(1);
                    state.enter(1)
                } else if sc.ch == 64 {
                    before_doc = BLOCK;
                    sc.set_state(DOC_ERROR)
                }
            }
            DOC_ERROR => {
                if !ascii_alpha(sc.ch) || line_end(&sc) {
                    let text = sc.current(1000, false);
                    if keyword(words, 3, text.get(1..).unwrap_or_default()) {
                        sc.change_state(DOC)
                    }
                    if before_doc == LINE && line_end(&sc) {
                        sc.set_state(if state.current() == 1 { BLOCK } else { DEFAULT })
                    } else {
                        sc.set_state(before_doc);
                        if before_doc == BLOCK && sc.matches(b"*/") {
                            sc.forward(1);
                            state.leave(1);
                            new_state = true
                        }
                    }
                }
            }
            ESCAPE_ERROR | ESCAPE | QUOTE | STRING_EOL | STRING => {
                if sc.state == ESCAPE_ERROR && sc.at_line_start {
                    sc.set_state(DEFAULT)
                } else {
                    if sc.state != STRING {
                        sc.set_state(STRING)
                    }
                    if line_end(&sc) || sc.at_line_end {
                        if state.verbatim {
                            sc.set_state(STRING_EOL)
                        } else {
                            state.quote = 0;
                            sc.set_state(ESCAPE_ERROR)
                        }
                    } else if sc.ch == state.quote {
                        if state.verbatim && state.quote == sc.ch_next {
                            sc.set_state(ESCAPE);
                            sc.forward(1)
                        } else {
                            state.quote = 0;
                            sc.set_state(QUOTE);
                            sc.forward_set_state(DEFAULT)
                        }
                    } else if !state.verbatim && sc.ch == 92 {
                        sc.set_state(ESCAPE_ERROR);
                        sc.forward(1);
                        if line_end(&sc) {
                            sc.forward_set_state(DEFAULT)
                        } else if matches!(sc.ch, 34 | 39 | 92 | 110 | 108 | 114 | 116) {
                            sc.change_state(ESCAPE)
                        } else if sc.ch == 117 {
                            let mut count = 0;
                            while count < 4 && hex(sc.ch_next) {
                                sc.forward(1);
                                count += 1
                            }
                            if count == 4 {
                                sc.change_state(ESCAPE)
                            }
                        }
                    }
                }
            }
            EMBEDDED => {
                if sc.matches(b"|]") {
                    sc.forward(1);
                    state.leave(2);
                    new_state = true
                } else if sc.matches(b"[|") {
                    sc.forward(1);
                    state.enter(2)
                } else if sc.matches(b"{|") && state.current() != 1 {
                    sc.set_state(DEFAULT)
                } else if sc.matches(b"/*") {
                    sc.forward(1);
                    state.enter(1)
                } else if sc.matches(b"*/") {
                    sc.forward(1);
                    state.leave(1);
                    new_state = true
                }
            }
            PLACEHOLDER => sc.set_state(if state.current() == 2 {
                EMBEDDED
            } else {
                DEFAULT
            }),
            _ => {}
        }
        if entry_line != sc.current_line {
            source.set_line_state(entry_line, state.pack())
        }
        if (line_end(&sc) || sc.at_line_end) && sc.more {
            source.set_line_state(sc.current_line, state.pack())
        }
        if sc.state == DEFAULT {
            if flags & 1 != 0 && sc.ch == 64 && state.open(sc.ch_next) {
                state.verbatim = true;
                sc.set_state(QUOTE);
                sc.forward(1)
            } else if digit(sc.ch) || sc.ch == 46 && digit(sc.ch_next) {
                sc.set_state(NUMBER)
            } else if lower(sc.ch) {
                sc.set_state(ID)
            } else if upper(sc.ch) {
                sc.set_state(VARIABLE)
            } else if sc.ch == 95 {
                sc.set_state(ANONYMOUS)
            } else if sc.matches(b"/*") {
                sc.set_state(BLOCK);
                state.enter(1);
                sc.forward(1)
            } else if sc.ch == 37 {
                sc.set_state(LINE)
            } else if sc.matches(b"[|") {
                sc.set_state(EMBEDDED);
                state.enter(2);
                sc.forward(1)
            } else if sc.matches(b"{|") {
                sc.set_state(PLACEHOLDER);
                state.enter(3);
                sc.forward(1)
            } else if sc.matches(b"|}") {
                sc.set_state(PLACEHOLDER);
                sc.forward(1);
                if sc.ch_next == 58 {
                    sc.forward(1);
                    while identifier(sc.ch_next) {
                        sc.forward(1)
                    }
                }
                state.leave(3);
                new_state = true
            } else if matches!(sc.ch, 39 | 34) || flags & 2 != 0 && sc.ch == 96 {
                state.verbatim = false;
                state.quote = sc.ch;
                sc.set_state(QUOTE)
            } else if sc.ch == 35 {
                sc.set_state(DIRECTIVE)
            } else if operator(sc.ch as u8 as i8 as i32)
                || sc.ch == 92
                || flags & 1 == 0 && sc.ch == 64
            {
                sc.set_state(OPERATOR)
            }
        }
        sc.forward(1)
    }
    sc.complete();
    source.flush();
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_visualprolog_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    _initial: i32,
) {
    let source = Source(raw);
    let end = start + length;
    let mut line = source.line(start as isize);
    let mut current = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next = current;
    for i in start..end {
        let pos = i as isize;
        let ch = source.byte(pos, b' ');
        let following = source.byte(pos + 1, b' ');
        let eol = ch == b'\n' || ch == b'\r' && following != b'\n';
        if source.style(pos) == OPERATOR {
            if ch == b'{' {
                next += 1
            } else if ch == b'}' {
                next -= 1
            }
        }
        if eol || i == end - 1 {
            let level = current | (next << 16) | if current < next { 0x2000 } else { 0 };
            if level != source.level(line) {
                source.set_level(line, level)
            }
            line += 1;
            current = next;
            if eol && i == source.length() - 1 {
                source.set_level(line, current | (current << 16) | 0x1000)
            }
        }
    }
}
