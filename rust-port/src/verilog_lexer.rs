//! Verilog/SystemVerilog lexical, preprocessor and folding logic from LexVerilog.cxx.
//! Copyright Avi Yegudin and Neil Hodgson. See ../../lexilla/License.txt.
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{CStr, c_char, c_void},
};
use crate::lexer_support as support;
use support::{Context, Source, keyword, operator};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE: i32 = 2;
const BANG: i32 = 3;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const WORD2: i32 = 7;
const WORD3: i32 = 8;
const PREPROC: i32 = 9;
const OPERATOR: i32 = 10;
const ID: i32 = 11;
const STRING_EOL: i32 = 12;
const USER: i32 = 19;
const COMMENT_WORD: i32 = 20;
const INPUT: i32 = 21;
const OUTPUT: i32 = 22;
const INOUT: i32 = 23;
const PORT: i32 = 24;
const ACTIVE: i32 = 0x40;
#[derive(Clone, Copy)]
struct Pp {
    inactive: u32,
    taken: u32,
    level: i32,
}
impl Default for Pp {
    fn default() -> Self {
        Self {
            inactive: 0,
            taken: 0,
            level: -1,
        }
    }
}
impl Pp {
    fn valid(&self) -> bool {
        (0..32).contains(&self.level)
    }
    fn mask(&self) -> u32 {
        1u32.wrapping_shl(self.level.max(0) as u32)
    }
    fn is_inactive(&self) -> bool {
        self.inactive != 0
    }
    fn current_taken(&self) -> bool {
        self.taken & self.mask() != 0
    }
    fn start(&mut self, on: bool) {
        self.level += 1;
        if self.valid() {
            let mask = self.mask();
            if on {
                self.inactive &= !mask;
                self.taken |= mask
            } else {
                self.inactive |= mask;
                self.taken &= !mask
            }
        }
    }
    fn end(&mut self) {
        if self.valid() {
            let mask = self.mask();
            self.inactive &= !mask;
            self.taken &= !mask
        }
        self.level -= 1
    }
    fn invert(&mut self) {
        if self.valid() {
            let mask = self.mask();
            self.inactive ^= mask;
            self.taken |= mask
        }
    }
}
struct Definition {
    line: isize,
    key: Vec<u8>,
    undef: bool,
}
#[derive(Default)]
struct State {
    pp: Vec<Pp>,
    history: Vec<Definition>,
    definitions: BTreeSet<Vec<u8>>,
    fold: BTreeMap<isize, i32>,
}
#[unsafe(no_mangle)]
pub extern "C" fn notex_verilog_new() -> *mut c_void {
    Box::into_raw(Box::new(State::default())).cast()
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_verilog_drop(raw: *mut c_void) {
    if !raw.is_null() {
        drop(unsafe { Box::from_raw(raw.cast::<State>()) })
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_verilog_definitions(raw: *mut c_void, text: *const c_char) {
    let memory = unsafe { &mut *raw.cast::<State>() };
    memory.definitions.clear();
    let bytes = unsafe { CStr::from_ptr(text) }.to_bytes();
    for token in bytes.split(|ch| ch.is_ascii_whitespace()) {
        if token.is_empty() {
            continue;
        }
        let name = if let Some(equal) = token.iter().position(|&ch| ch == b'=') {
            let name = &token[..equal];
            if let (Some(bracket), Some(_)) = (
                name.iter().position(|&ch| ch == b'('),
                name.iter().position(|&ch| ch == b')'),
            ) {
                &name[..bracket]
            } else {
                name
            }
        } else {
            token
        };
        memory.definitions.insert(name.to_vec());
    }
}
fn alnum(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphanumeric()
}
fn word(ch: i32) -> bool {
    alnum(ch) || matches!(ch, 95 | 39 | 36)
}
fn start_word(ch: i32) -> bool {
    alnum(ch) || matches!(ch, 95 | 36)
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn set_word(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'_') || ch >= 128
}
fn line_end(sc: &Context) -> bool {
    sc.current_pos as isize == sc.line_end
}
fn rest(source: Source, start: isize, allow_space: bool) -> Vec<u8> {
    let end = source.line_end(source.line(start));
    let mut text = Vec::new();
    for pos in start..end {
        let ch = source.byte(pos, b'\n');
        let next = source.byte(pos + 1, b'\n');
        if ch == b'\r' || ch == b'/' && matches!(next, b'/' | b'*') {
            break;
        }
        if allow_space || ch != b' ' {
            text.push(ch)
        }
    }
    text
}
fn add_pp(memory: &mut State, line: isize, pp: Pp) {
    if line >= 0 {
        memory.pp.resize(line as usize + 1, Pp::default());
        memory.pp[line as usize] = pp
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_verilog_lex(
    raw: *mut c_void,
    state: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    mut initial: i32,
    flags: u32,
) {
    let source = Source(raw);
    let memory = unsafe { &mut *state.cast::<State>() };
    let mut line = source.line(start as isize);
    let mut line_state = if line > 0 {
        source.line_state(line - 1)
    } else {
        0
    };
    let mut continuation = false;
    if initial == STRING_EOL {
        initial = DEFAULT
    }
    if matches!(initial & !ACTIVE, PREPROC | LINE | BANG) && line > 0 {
        let end = source.line_end(line - 1);
        if end > 0 {
            continuation = source.byte(end - 1, b' ') == b'\\'
        }
    }
    let mut sc = Context::new(source, start, length, initial);
    let mut pp = if line > 0 {
        memory.pp.get(line as usize).copied().unwrap_or_default()
    } else {
        Pp::default()
    };
    let mut changed = false;
    if flags & 2 == 0 {
        memory.history.clear()
    }
    if let Some(index) = memory
        .history
        .iter()
        .position(|entry| entry.line > line - 1)
    {
        memory.history.truncate(index);
        changed = true
    }
    let mut definitions = memory.definitions.clone();
    for entry in &memory.history {
        if entry.undef {
            definitions.remove(&entry.key);
        } else {
            definitions.insert(entry.key.clone());
        }
    }
    let mut activity = if pp.is_inactive() { ACTIVE } else { 0 };
    let mut end_next = source.line_end(line);
    let mut escaped = false;
    let mut protected = line_state & 0x800 != 0;
    while sc.more {
        if sc.at_line_start {
            if sc.state == STRING {
                sc.set_state(STRING)
            }
            if sc.state & !ACTIVE == PREPROC && !continuation {
                sc.set_state(DEFAULT | activity)
            }
            if pp.is_inactive() {
                activity = ACTIVE;
                sc.set_state(sc.state | activity)
            }
        }
        if line_end(&sc) {
            line += 1;
            end_next = source.line_end(line);
            add_pp(memory, line, pp);
            source.set_line_state(line, line_state);
            escaped = false
        }
        if sc.ch == 92 && (sc.current_pos as isize + 1) >= end_next {
            line += 1;
            end_next = source.line_end(line);
            add_pp(memory, line, pp);
            source.set_line_state(line, line_state);
            sc.forward(1);
            if sc.ch == 13 && sc.ch_next == 10 {
                sc.forward(1)
            }
            continuation = true;
            // The native for-loop increments once more after this continue.
            sc.forward(2);
            continue;
        }
        if sc.state & !ACTIVE == COMMENT_WORD && !word(sc.ch) {
            let text = sc.current(100, false);
            let old = line_state & 0xff;
            sc.change_state(if keyword(words, 4, &text) {
                COMMENT_WORD | activity
            } else {
                old | activity
            });
            sc.set_state(old | activity)
        }
        let was_end = line_end(&sc);
        match sc.state & !ACTIVE {
            OPERATOR => sc.set_state(DEFAULT | activity),
            NUMBER => {
                if !word(sc.ch) && sc.ch != 63 {
                    sc.set_state(DEFAULT | activity)
                }
            }
            ID => {
                if !escaped && (!word(sc.ch) || sc.ch == 46) {
                    let text = sc.current(100, false);
                    line_state &= 0xff00;
                    let mut style = None;
                    if flags & 4 != 0 && text == b"input" {
                        line_state = 0x200;
                        style = Some(INPUT)
                    } else if flags & 4 != 0 && text == b"output" {
                        line_state = 0x300;
                        style = Some(OUTPUT)
                    } else if flags & 4 != 0 && text == b"inout" {
                        line_state = 0x400;
                        style = Some(INOUT)
                    } else if line_state == 0x200 {
                        style = Some(INPUT)
                    } else if line_state == 0x300 {
                        style = Some(OUTPUT)
                    } else if line_state == 0x400 {
                        style = Some(INOUT)
                    } else if line_state == 0x100 {
                        line_state = 0;
                        if flags & 4 != 0 {
                            style = Some(PORT)
                        }
                    } else {
                        for (slot, value) in [(0, WORD), (1, WORD2), (2, WORD3), (3, USER)] {
                            if keyword(words, slot, &text) {
                                style = Some(value);
                                break;
                            }
                        }
                        if style.is_none()
                            && flags & 8 != 0
                            && !text.iter().any(u8::is_ascii_lowercase)
                        {
                            style = Some(USER)
                        }
                    }
                    if let Some(value) = style {
                        sc.change_state(value | activity)
                    }
                    sc.set_state(DEFAULT | activity)
                }
            }
            PREPROC => {
                if !word(sc.ch) || line_end(&sc) {
                    sc.set_state(DEFAULT | activity)
                }
            }
            COMMENT => {
                if sc.matches(b"*/") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT | activity)
                } else if start_word(sc.ch) {
                    line_state = sc.state | (line_state & 0xff00);
                    sc.set_state(COMMENT_WORD | activity)
                }
            }
            LINE | BANG => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT | activity)
                } else if start_word(sc.ch) {
                    line_state = sc.state | (line_state & 0xff00);
                    sc.set_state(COMMENT_WORD | activity)
                }
            }
            STRING => {
                if sc.ch == 92 {
                    if matches!(sc.ch_next, 34 | 39 | 92) {
                        sc.forward(1)
                    }
                } else if sc.ch == 34 {
                    sc.forward_set_state(DEFAULT | activity)
                } else if line_end(&sc) {
                    sc.change_state(STRING_EOL | activity);
                    if sc.ch == 13 && sc.ch_next == 10 {
                        sc.forward(1)
                    }
                    sc.forward_set_state(DEFAULT | activity)
                }
            }
            _ => {}
        }
        if line_end(&sc) && !was_end {
            line += 1;
            end_next = source.line_end(line);
            add_pp(memory, line, pp);
            source.set_line_state(line, line_state);
            escaped = false
        }
        if sc.state & !ACTIVE == DEFAULT {
            if sc.ch == 96 {
                sc.set_state(PREPROC | activity);
                loop {
                    sc.forward(1);
                    if !matches!(sc.ch, 32 | 9) || !sc.more {
                        break;
                    }
                }
                if line_end(&sc) {
                    sc.set_state(DEFAULT | activity);
                    source.set_line_state(line, line_state)
                } else if sc.matches(b"protected") {
                    protected = true;
                    line_state |= 0x800;
                    source.set_line_state(line, line_state)
                } else if sc.matches(b"endprotected") {
                    protected = false;
                    line_state &= !0x800;
                    source.set_line_state(line, line_state)
                } else if !protected && flags & 1 != 0 {
                    if sc.matches(b"ifdef") || sc.matches(b"ifndef") {
                        let is_if = sc.matches(b"ifdef");
                        let offset = if is_if { 6 } else { 7 };
                        let name = rest(source, sc.current_pos as isize + offset, false);
                        pp.start(is_if == definitions.contains(&name))
                    } else if sc.matches(b"else") {
                        if !pp.current_taken() || !pp.is_inactive() {
                            pp.invert();
                            activity = if pp.is_inactive() { ACTIVE } else { 0 };
                            if activity == 0 {
                                sc.change_state(PREPROC | activity)
                            }
                        }
                    } else if sc.matches(b"elsif") {
                        if !pp.current_taken() {
                            let name = rest(source, sc.current_pos as isize + 6, true);
                            if definitions.contains(&name) {
                                pp.invert();
                                activity = if pp.is_inactive() { ACTIVE } else { 0 };
                                if activity == 0 {
                                    sc.change_state(PREPROC | activity)
                                }
                            }
                        } else if !pp.is_inactive() {
                            pp.invert();
                            activity = if pp.is_inactive() { ACTIVE } else { 0 };
                            if activity == 0 {
                                sc.change_state(PREPROC | activity)
                            }
                        }
                    } else if sc.matches(b"endif") {
                        pp.end();
                        activity = if pp.is_inactive() { ACTIVE } else { 0 };
                        sc.change_state(PREPROC | activity)
                    } else if sc.matches(b"define") {
                        if flags & 2 != 0 && !pp.is_inactive() {
                            let text = rest(source, sc.current_pos as isize + 6, true);
                            let begin = text
                                .iter()
                                .position(|&ch| !matches!(ch, b' ' | b'\t'))
                                .unwrap_or(text.len());
                            let mut end = begin;
                            while end < text.len() && set_word(text[end]) {
                                end += 1
                            }
                            let key = text[begin..end].to_vec();
                            definitions.insert(key.clone());
                            memory.history.push(Definition {
                                line,
                                key,
                                undef: false,
                            });
                            changed = true
                        }
                    } else if sc.matches(b"undefineall") {
                        if flags & 2 != 0 && !pp.is_inactive() {
                            for key in &definitions {
                                memory.history.push(Definition {
                                    line,
                                    key: key.clone(),
                                    undef: true,
                                })
                            }
                            definitions.clear();
                            changed = true
                        }
                    } else if sc.matches(b"undef") && flags & 2 != 0 && !pp.is_inactive() {
                        let text = rest(source, sc.current_pos as isize + 5, true);
                        let begin = text
                            .iter()
                            .position(|&ch| !matches!(ch, b' ' | b'\t'))
                            .unwrap_or(text.len());
                        if begin < text.len() && text[begin] != 0 {
                            let mut end = begin + 1;
                            if set_word(text[begin]) {
                                while end < text.len() && set_word(text[end]) {
                                    end += 1
                                }
                            }
                            let key = text[begin..end].to_vec();
                            definitions.remove(&key);
                            memory.history.push(Definition {
                                line,
                                key,
                                undef: true,
                            });
                            changed = true
                        }
                    }
                }
            } else if !protected {
                if digit(sc.ch) || sc.ch == 39 || sc.ch == 46 && digit(sc.ch_next) {
                    sc.set_state(NUMBER | activity)
                } else if start_word(sc.ch) {
                    sc.set_state(ID | activity)
                } else if sc.matches(b"/*") {
                    sc.set_state(COMMENT | activity);
                    sc.forward(1)
                } else if sc.matches(b"//") {
                    sc.set_state(if sc.matches(b"//!") {
                        BANG | activity
                    } else {
                        LINE | activity
                    })
                } else if sc.ch == 34 {
                    sc.set_state(STRING | activity)
                } else if sc.ch == 92 {
                    escaped = true;
                    sc.set_state(ID | activity)
                } else if operator(sc.ch as u8 as i8 as i32) || matches!(sc.ch, 64 | 35) {
                    sc.set_state(OPERATOR | activity);
                    if sc.ch == 46 {
                        line_state = 0x100
                    }
                    if sc.ch == 59 {
                        line_state = 0
                    }
                }
            }
        }
        if escaped && space(sc.ch) {
            escaped = false
        }
        sc.forward(1)
    }
    if changed {
        source.invalidate(start as isize, (start + length) as isize)
    }
    sc.complete();
}
fn comment_line(source: Source, line: isize) -> bool {
    for pos in source.line_start(line)..source.line_start(line + 1) - 1 {
        let ch = source.byte(pos, b' ');
        if ch == b'/'
            && source.byte(pos + 1, b' ') == b'/'
            && matches!(source.style(pos), LINE | BANG)
        {
            return true;
        } else if !matches!(ch, b' ' | b'\t') {
            return false;
        }
    }
    false
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_verilog_fold(
    raw: *mut c_void,
    state: *mut c_void,
    mut start: usize,
    length: usize,
    mut initial: i32,
    flags: u32,
) {
    let source = Source(raw);
    let memory = unsafe { &mut *state.cast::<State>() };
    let end = start + length;
    let mut line = source.line(start as isize);
    if line > 0 {
        line -= 1;
        start = source.line_start(line) as usize;
        initial = if start > 0 {
            source.style(start as isize - 1)
        } else {
            0
        }
    }
    let mut current = if line > 0 {
        source.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut minimum = current;
    let mut next = current;
    let mut style = initial & !ACTIVE;
    let mut fold_state = memory.fold.get(&(line - 1)).copied().unwrap_or(0);
    memory.fold.retain(|&key, _| key < line);
    let mut visible = 0;
    for i in start..end {
        let pos = i as isize;
        let ch = source.byte(pos, b' ');
        let following = source.byte(pos + 1, b' ');
        let old = style;
        style = source.style(pos) & !ACTIVE;
        let next_style = source.style(pos + 1) & !ACTIVE;
        let eol = ch == b'\n' || ch == b'\r' && following != b'\n';
        if fold_state & 8 == 0 {
            if flags & 1 != 0 && style == COMMENT {
                if old != COMMENT {
                    next += 1
                } else if next_style != COMMENT && !eol {
                    next -= 1
                }
            }
            if flags & 1 != 0 && eol && comment_line(source, line) {
                if !comment_line(source, line - 1) && comment_line(source, line + 1) {
                    next += 1
                } else if comment_line(source, line - 1) && !comment_line(source, line + 1) {
                    next -= 1
                }
            }
            if flags & 1 != 0 && style == LINE && ch == b'/' && following == b'/' {
                if source.byte(pos + 2, b' ') == b'{' {
                    next += 1
                } else if source.byte(pos + 2, b' ') == b'}' {
                    next -= 1
                }
            }
        }
        if ch == b'`' {
            let mut token = pos + 1;
            while token < end as isize && matches!(source.byte(token, b' '), b' ' | b'\t') {
                token += 1
            }
            if source.matches(token, b"protected") {
                fold_state |= 8;
                next += 1
            } else if source.matches(token, b"endprotected") {
                fold_state &= !8;
                next -= 1
            } else if fold_state & 8 == 0 && flags & 2 != 0 && style == PREPROC {
                if source.matches(token, b"if") {
                    if flags & 4 != 0 {
                        minimum = minimum.min(next)
                    }
                    next += 1
                } else if flags & 4 != 0
                    && (source.matches(token, b"else") || source.matches(token, b"elsif"))
                {
                    next -= 1;
                    minimum = minimum.min(next);
                    next += 1
                } else if source.matches(token, b"endif") {
                    next -= 1
                }
            }
        }
        if style == OPERATOR {
            if ch == b'(' {
                next += 1;
                fold_state &= !2
            } else if ch == b')' {
                next -= 1
            }
            if ch == b';' {
                if fold_state & 1 != 0 {
                    next -= 1;
                    fold_state &= !1
                }
                fold_state &= !(2 | 4)
            }
            if ch == b'{' {
                next += 1
            } else if ch == b'}' {
                next -= 1
            }
        }
        if style == WORD && old != WORD {
            let starts = |token: &[u8]| source.matches(pos, token);
            if [
                b"case".as_slice(),
                b"casex",
                b"casez",
                b"covergroup",
                b"function",
                b"generate",
                b"interface",
                b"package",
                b"primitive",
                b"program",
                b"sequence",
                b"specify",
                b"table",
                b"task",
            ]
            .iter()
            .any(|text| starts(text))
                || flags & 32 != 0 && starts(b"module")
            {
                next += 1
            } else if starts(b"begin") {
                minimum = minimum.min(next);
                next += 1
            } else if starts(b"class") {
                if fold_state & 4 == 0 {
                    next += 1
                }
            } else if starts(b"fork") {
                if fold_state & 2 != 0 {
                    fold_state &= !2
                } else {
                    next += 1
                }
            } else if [
                b"endcase".as_slice(),
                b"endclass",
                b"endfunction",
                b"endgenerate",
                b"endgroup",
                b"endinterface",
                b"endpackage",
                b"endprimitive",
                b"endprogram",
                b"endsequence",
                b"endspecify",
                b"endtable",
                b"endtask",
                b"join",
                b"join_any",
                b"join_none",
            ]
            .iter()
            .any(|text| starts(text))
                || flags & 32 != 0 && starts(b"endmodule")
                || starts(b"end") && !word(i32::from(source.byte(pos + 3, b' ')))
            {
                next -= 1
            } else if starts(b"extern") || starts(b"pure") {
                fold_state |= 1
            } else if starts(b"disable") || starts(b"wait") {
                fold_state |= 2
            } else if starts(b"typedef") {
                fold_state |= 4
            }
        }
        if eol {
            let use_level = if flags & (16 | 4) != 0 {
                minimum
            } else {
                current
            };
            let level = use_level
                | (next << 16)
                | if visible == 0 && flags & 8 != 0 {
                    0x1000
                } else {
                    0
                }
                | if use_level < next { 0x2000 } else { 0 };
            if fold_state != 0 {
                memory.fold.insert(line, fold_state);
            }
            if level != source.level(line) {
                source.set_level(line, level)
            }
            line += 1;
            current = next;
            minimum = current;
            visible = 0
        }
        if !space(i32::from(ch)) {
            visible += 1
        }
    }
}
