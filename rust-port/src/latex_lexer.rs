//! LaTeX lexer with persistent modes and structural folding, ported from Lexilla.
use std::ffi::c_void;
use crate::lexer_support as support;
use support::Source;
const DEFAULT: i32 = 0;
const COMMAND: i32 = 1;
const TAG: i32 = 2;
const MATH: i32 = 3;
const COMMENT: i32 = 4;
const TAG2: i32 = 5;
const MATH2: i32 = 6;
const COMMENT2: i32 = 7;
const VERBATIM: i32 = 8;
const SHORT: i32 = 9;
const SPECIAL: i32 = 10;
const OPT: i32 = 11;
const ERROR: i32 = 12;
#[derive(Clone, Default)]
struct Save {
    begins: [i32; 8],
    structure: usize,
}
impl Save {
    fn level(&self) -> i32 {
        (self.begins[..=self.structure].iter().sum::<i32>() + self.structure as i32 + 0x400) & 0xfff
    }
}
#[derive(Default)]
struct Latex {
    modes: Vec<i32>,
    saves: Vec<Save>,
}
fn reset(mode: i32) -> i32 {
    match mode {
        1 => MATH,
        2 => MATH2,
        _ => DEFAULT,
    }
}
fn blank(ch: u8) -> bool {
    matches!(ch, b' ' | b'\t')
}
fn newline(ch: u8) -> bool {
    matches!(ch, b'\r' | b'\n')
}
fn special(ch: u8) -> bool {
    b"#$%&_{} ".contains(&ch)
}
fn last(source: Source, end: isize, text: &[u8]) -> bool {
    source.matches(end - text.len() as isize + 1, text)
}
fn tag(source: Source, i: &mut isize, end: isize) -> bool {
    while *i < end {
        let ch = source.byte(*i, b' ');
        if ch == b'{' {
            while *i < end {
                *i += 1;
                let ch = source.byte(*i, b' ');
                if ch == b'}' {
                    return true;
                }
                if !ch.is_ascii_alphabetic() && ch != b'*' {
                    return false;
                }
            }
        } else if !blank(ch) {
            return false;
        }
        *i += 1;
    }
    false
}
fn optional(source: Source, mut i: isize) -> bool {
    let mut before = true;
    while i < source.length() as isize {
        let ch = source.byte(i, b' ');
        if before {
            if ch == b'[' {
                before = false;
            } else if !blank(ch) && !newline(ch) && ch != b'*' {
                return false;
            }
        } else {
            if ch == b']' {
                return true;
            }
            if ch > b' ' && special(ch) {
                return false;
            }
        }
        i += 1;
    }
    false
}
fn math_env(source: Source, end: isize) -> bool {
    if source.byte(end, b' ') != b'}' {
        return false;
    }
    let mut i = end - 1;
    while i >= 0 {
        if source.byte(i, b' ') == b'{' {
            break;
        }
        if end - i >= 20 {
            return false;
        }
        i -= 1;
    }
    if i < 0 || i == end - 1 {
        return false;
    }
    let mut word = source.range((i + 1) as usize, end as usize, 32, false);
    if word.last() == Some(&b'*') {
        word.pop();
    }
    [
        b"align".as_slice(),
        b"alignat",
        b"flalign",
        b"gather",
        b"multiline",
        b"displaymath",
        b"eqnarray",
        b"equation",
    ]
    .contains(&word.as_slice())
}
impl Latex {
    fn mode_set(&mut self, line: isize, mode: i32) {
        if line >= 0 {
            self.modes
                .resize(self.modes.len().max(line as usize + 1), 0);
            self.modes[line as usize] = mode;
        }
    }
    fn lex(&mut self, source: Source, start: usize, length: usize, init: i32) {
        source.start_at(start);
        source.start_segment(start);
        let previous = source.line(start as isize) - 1;
        let mut mode = if previous >= 0 {
            self.modes.get(previous as usize).copied().unwrap_or(0)
        } else {
            0
        };
        let mut state = if matches!(init, ERROR | SHORT | SPECIAL) {
            reset(mode)
        } else {
            init
        };
        let mut next = source.byte(start as isize, b' ');
        let mut delimiter = 0;
        let end = (start + length) as isize;
        let mut i = start as isize;
        while i < end {
            let mut ch = next;
            next = source.byte(i + 1, b' ');
            if source.lead(ch) {
                i += 1;
                next = source.byte(i + 1, b' ');
                i += 1;
                continue;
            }
            if newline(ch) {
                self.mode_set(source.line(i), mode);
            }
            match state {
                DEFAULT | MATH | MATH2 => {
                    let entering = state == DEFAULT;
                    let double = state == MATH2;
                    match ch {
                        b'\\' => {
                            source.colour_to(i - 1, state);
                            if entering && i + 1 >= source.length() as isize {
                                i += 1;
                                continue;
                            }
                            if next.is_ascii_alphabetic() {
                                if !entering {
                                    let mut m = i + 3;
                                    if last(source, m, b"\\end") {
                                        m += 1;
                                        if tag(source, &mut m, end)
                                            && ((!double && last(source, m, b"{math}"))
                                                || (double && math_env(source, m)))
                                        {
                                            mode = 0;
                                        }
                                    }
                                }
                                state = COMMAND;
                            } else if special(next) {
                                if !entering && i + 1 >= source.length() as isize {
                                    i += 1;
                                    continue;
                                }
                                source.colour_to(i + 1, SPECIAL);
                                i += 1;
                                next = source.byte(i + 1, b' ');
                            } else if newline(next) {
                                source.colour_to(i, ERROR);
                            } else if next.is_ascii() {
                                if entering {
                                    if next == b'(' {
                                        mode = 1;
                                        state = MATH;
                                    } else if next == b'[' {
                                        mode = 2;
                                        state = MATH2;
                                    }
                                } else if next == if double { b']' } else { b')' } {
                                    mode = 0;
                                    state = DEFAULT;
                                }
                                source.colour_to(i + 1, SHORT);
                                i += 1;
                                next = source.byte(i + 1, b' ');
                            }
                        }
                        b'$' => {
                            source.colour_to(i - 1, state);
                            if entering {
                                if next == b'$' {
                                    source.colour_to(i + 1, SHORT);
                                    mode = 2;
                                    state = MATH2;
                                    i += 1;
                                    next = source.byte(i + 1, b' ');
                                } else {
                                    source.colour_to(i, SHORT);
                                    mode = 1;
                                    state = MATH;
                                }
                            } else if !double {
                                source.colour_to(i, SHORT);
                                mode = 0;
                                state = DEFAULT;
                            } else if next == b'$' {
                                source.colour_to(i + 1, SHORT);
                                i += 1;
                                next = source.byte(i + 1, b' ');
                                mode = 0;
                                state = DEFAULT;
                            } else {
                                source.colour_to(i, SHORT);
                            }
                        }
                        b'%' => {
                            source.colour_to(i - 1, state);
                            state = COMMENT;
                        }
                        _ => {}
                    }
                }
                COMMAND => {
                    if !next.is_ascii_alphabetic() {
                        source.colour_to(i, state);
                        if optional(source, i + 1) {
                            state = OPT;
                        } else if last(source, i, b"\\begin") {
                            state = TAG;
                        } else if last(source, i, b"\\end") {
                            state = TAG2;
                        } else if last(source, i, b"\\verb") && next != b'*' && next != b' ' {
                            delimiter = next;
                            state = VERBATIM;
                        } else {
                            state = reset(mode);
                        }
                    }
                }
                OPT => {
                    if ch == b']' {
                        source.colour_to(i, state);
                        state = reset(mode);
                    }
                }
                TAG | TAG2 => {
                    let opening = state == TAG;
                    if tag(source, &mut i, end) {
                        source.colour_to(i, state);
                        state = reset(mode);
                        if opening {
                            if last(source, i, b"{verbatim}") || last(source, i, b"{lstlisting}") {
                                state = VERBATIM;
                            } else if last(source, i, b"{comment}") {
                                state = COMMENT2;
                            } else if last(source, i, b"{math}") && mode == 0 {
                                mode = 1;
                                state = MATH;
                            } else if math_env(source, i) && mode == 0 {
                                mode = 2;
                                state = MATH2;
                            }
                        }
                    } else {
                        source.colour_to(i.min(source.length() as isize - 1), ERROR);
                        state = reset(mode);
                        ch = source.byte(i, b' ');
                        if newline(ch) {
                            self.mode_set(source.line(i), mode);
                        }
                    }
                    next = source.byte(i + 1, b' ');
                }
                COMMENT => {
                    if newline(ch) {
                        source.colour_to(i - 1, state);
                        state = reset(mode);
                    }
                }
                COMMENT2 | VERBATIM => {
                    if ch == b'\\' {
                        let mut m = i + 3;
                        if last(source, m, b"\\end") {
                            m += 1;
                            if tag(source, &mut m, end)
                                && if state == COMMENT2 {
                                    last(source, m, b"{comment}")
                                } else {
                                    last(source, m, b"{verbatim}")
                                        || last(source, m, b"{lstlisting}")
                                }
                            {
                                source.colour_to(i - 1, state);
                                state = COMMAND;
                            }
                        }
                    } else if state == VERBATIM && next == delimiter {
                        source.colour_to(i + 1, state);
                        state = reset(mode);
                        delimiter = 0;
                        i += 1;
                        next = source.byte(i + 1, b' ');
                    } else if state == VERBATIM && delimiter != 0 && newline(ch) {
                        source.colour_to(i - 1, ERROR);
                        state = reset(mode);
                        delimiter = 0;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        if end == source.length() as isize {
            let lines = source.line(end - 1).max(0) as usize;
            if self.modes.len() > lines * 2 + 256 {
                self.modes.truncate(lines + 128);
            }
        }
        source.colour_to(end - 1, state);
        source.flush();
    }
    fn fold(&mut self, source: Source, mut start: usize, length: usize) {
        let end = start + length;
        let mut line = source.line(start as isize);
        let mut save = if line > 0 {
            self.saves
                .get(line as usize - 1)
                .cloned()
                .unwrap_or_default()
        } else {
            Save::default()
        };
        loop {
            let mut level = -1;
            let mut header = false;
            let mut i = start;
            while i < end {
                let ch = source.byte(i as isize, b' ');
                if newline(ch) {
                    break;
                }
                if ch != b'\\' || source.style(i as isize) != COMMAND {
                    i += 1;
                    continue;
                }
                let mut word = Vec::new();
                while word.len() < 15 && i + 1 < end {
                    let ch = source.byte(i as isize + 1, b' ');
                    if !ch.is_ascii_alphabetic() {
                        break;
                    }
                    word.push(ch);
                    i += 1;
                }
                if word == b"begin" {
                    if level < 0 {
                        level = save.level();
                    }
                    save.begins[save.structure] += 1;
                    header = true;
                } else if word == b"end" {
                    while save.structure > 0 && save.begins[save.structure] == 0 {
                        save.structure -= 1;
                    }
                    if level < 0 {
                        level = save.level();
                    }
                    if save.begins[save.structure] > 0 {
                        save.begins[save.structure] -= 1;
                    }
                } else if let Some(n) = [
                    b"part".as_slice(),
                    b"chapter",
                    b"section",
                    b"subsection",
                    b"subsubsection",
                    b"paragraph",
                    b"subparagraph",
                ]
                .iter()
                .position(|&w| w == word)
                {
                    save.structure = n;
                    for k in n + 1..8 {
                        save.begins[n] += save.begins[k];
                        save.begins[k] = 0;
                    }
                    if level < 0 {
                        level = save.level();
                    }
                    save.structure += 1;
                    header = true;
                }
                i += 1;
            }
            if level < 0 {
                level = save.level();
            }
            if header {
                level |= 0x2000;
            }
            source.set_level(line, level);
            self.saves
                .resize(self.saves.len().max(line as usize + 1), Save::default());
            self.saves[line as usize] = save.clone();
            line += 1;
            start = source.line_start(line).max(0) as usize;
            if start == source.length() {
                source.set_level(line, save.level());
                self.saves
                    .resize(self.saves.len().max(line as usize + 1), Save::default());
                self.saves[line as usize] = save.clone();
                if self.saves.len() > line as usize * 2 + 256 {
                    self.saves.truncate(line as usize + 128);
                }
            }
            if start >= end {
                break;
            }
        }
        source.flush();
    }
}
#[unsafe(no_mangle)]
pub extern "C-unwind" fn notex_latex_create() -> *mut c_void {
    Box::into_raw(Box::new(Latex::default())).cast()
}
#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_latex_destroy(state: *mut c_void) {
    if !state.is_null() {
        drop(unsafe { Box::from_raw(state.cast::<Latex>()) });
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_latex_run(
    state: *mut c_void,
    accessor: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
    fold: bool,
) {
    let state = unsafe { &mut *state.cast::<Latex>() };
    let source = Source(accessor);
    if fold {
        state.fold(source, start, length);
    } else {
        state.lex(source, start, length, init);
    }
}
