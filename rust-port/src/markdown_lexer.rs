//! Rust Markdown lexer derived from LexMarkdown.cxx by Jon Strait.
//! See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexer_support as support;
use support::{Context, Source};

const DEFAULT: i32 = 0;
const LINE_BEGIN: i32 = 1;
const STRONG1: i32 = 2;
const STRONG2: i32 = 3;
const EM1: i32 = 4;
const EM2: i32 = 5;
const HEADER1: i32 = 6;
const HEADER6: i32 = 11;
const PRECHAR: i32 = 12;
const ULIST: i32 = 13;
const OLIST: i32 = 14;
const BLOCKQUOTE: i32 = 15;
const STRIKEOUT: i32 = 16;
const HRULE: i32 = 17;
const LINK: i32 = 18;
const CODE: i32 = 19;
const CODE2: i32 = 20;
const CODE_BLOCK: i32 = 21;
const FRONT_MARK: i32 = 22;
const FRONT: i32 = 23;
const FRONT_KEY: i32 = 24;

#[derive(Clone, Copy, Default, PartialEq)]
enum FrontMatter {
    #[default]
    None,
    Yaml,
    Toml,
    Json,
}
impl FrontMatter {
    fn detect(source: Source, start: usize) -> Self {
        if source.matches(start as isize, b"---") {
            Self::Yaml
        } else if source.matches(start as isize, b"+++") {
            Self::Toml
        } else if source.matches(start as isize, b";;;") {
            Self::Json
        } else {
            Self::None
        }
    }
}
#[derive(Default)]
struct Markdown {
    front: FrontMatter,
}
#[unsafe(no_mangle)]
extern "C-unwind" fn notex_markdown_create() -> *mut c_void {
    Box::into_raw(Box::new(Markdown::default())).cast()
}
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_markdown_destroy(state: *mut c_void) {
    drop(unsafe { Box::from_raw(state.cast::<Markdown>()) });
}
fn newline(ch: i32) -> bool {
    matches!(ch, 0 | 10 | 13)
}
fn blank(ch: i32) -> bool {
    matches!(ch, 9 | 32)
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn term_start(sc: &Context) -> bool {
    sc.current_pos == 0 || sc.ch_prev == 0 || matches!(sc.ch_prev, 9..=13 | 32)
}
fn follow_line_end(sc: &mut Context, ch: i32, state: i32, end: usize) -> bool {
    let mut offset = 1;
    while sc.relative(offset) == ch {
        offset += 1;
    }
    while blank(sc.relative(offset)) && sc.current_pos + (offset as usize) < end {
        offset += 1;
    }
    if newline(sc.relative(offset)) || sc.current_pos + offset as usize == end {
        sc.set_state(state);
        sc.forward(offset);
        true
    } else {
        false
    }
}
fn set_state_zoom(sc: &mut Context, state: i32, length: isize, token: i32) {
    sc.set_state(state);
    sc.forward(length);
    sc.set_state(DEFAULT);
    sc.forward(1);
    let mut started = false;
    while sc.more && !newline(sc.ch) {
        if sc.ch == token && !started {
            sc.set_state(state);
            started = true;
        } else if sc.ch != token {
            sc.set_state(DEFAULT);
            started = false;
        }
        sc.forward(1);
    }
    sc.set_state(LINE_BEGIN);
}
fn previous_line_content(sc: &Context) -> bool {
    let current = sc.current_pos as isize;
    let mut offset = -1;
    while current + offset >= 0 && !newline(sc.relative(offset)) {
        offset -= 1;
    }
    offset -= 1;
    while current + offset >= 0 {
        let ch = sc.relative(offset);
        if ch == 10 {
            break;
        }
        if !matches!(ch, 13 | 32 | 9) {
            return true;
        }
        offset -= 1;
    }
    false
}
fn complete_region(sc: &Context, token: &[u8]) -> bool {
    let mut offset = token.len() as isize;
    let mut found = false;
    while !newline(sc.relative(offset)) {
        if sc.relative(offset) == i32::from(token[0])
            && sc.relative(offset - 1) != i32::from(token[0])
        {
            found = token.len() <= 1 || sc.relative(offset + 1) == i32::from(token[1]);
            break;
        }
        offset += 1;
    }
    term_start(sc) && found
}
fn horizontal_rule(sc: &mut Context, end: usize) -> bool {
    let mut count = 1;
    let mut offset = 1;
    loop {
        let ch = sc.relative(offset);
        if ch == sc.ch {
            count += 1;
        } else if !blank(ch) || sc.current_pos + offset as usize == end {
            if (newline(ch) || sc.current_pos + offset as usize == end)
                && count >= 3
                && !previous_line_content(sc)
            {
                sc.set_state(HRULE);
                sc.forward(offset);
                sc.set_state(LINE_BEGIN);
                return true;
            }
            sc.set_state(DEFAULT);
            return false;
        }
        offset += 1;
    }
}
fn line_begin(sc: &mut Context, end: usize, header_fill: bool, prechar: &mut i32) {
    let heading = (1..=6)
        .rev()
        .find(|&length| (0..length).all(|offset| sc.relative(offset) == 35));
    if let Some(length) = heading {
        if length == 1 && sc.ch_next == 46 && blank(sc.relative(2)) {
            *prechar = 0;
            sc.set_state(PRECHAR);
        } else if header_fill {
            sc.set_state(HEADER1 + length as i32 - 1);
        } else {
            set_state_zoom(sc, HEADER1 + length as i32 - 1, length, 35);
        }
    } else if sc.matches(b"~~~") {
        sc.set_state(if previous_line_content(sc) {
            DEFAULT
        } else {
            CODE_BLOCK
        });
    } else if sc.ch == 61 {
        if previous_line_content(sc) && follow_line_end(sc, 61, HEADER1, end) {
            if !header_fill {
                sc.set_state(LINE_BEGIN);
            }
        } else {
            sc.set_state(DEFAULT);
        }
    } else if sc.ch == 45 {
        if previous_line_content(sc) && follow_line_end(sc, 45, HEADER1 + 1, end) {
            if !header_fill {
                sc.set_state(LINE_BEGIN);
            }
        } else {
            *prechar = 0;
            sc.set_state(PRECHAR);
        }
    } else if newline(sc.ch) {
        sc.set_state(LINE_BEGIN);
    } else {
        *prechar = 0;
        sc.set_state(PRECHAR);
    }
}
fn prechar(sc: &mut Context, end: usize, count: &mut i32) {
    if sc.ch == 62 && *count <= 4 {
        sc.set_state(BLOCKQUOTE);
    } else if matches!(sc.ch, 45 | 42 | 95) && horizontal_rule(sc, end) {
        // The rule consumes its marker and returns to line-begin state.
    } else if matches!(sc.ch, 45 | 42 | 43) && blank(sc.ch_next) {
        sc.set_state(ULIST);
        sc.forward_set_state(DEFAULT);
    } else if digit(sc.ch) {
        let mut digits = 1;
        while digit(sc.relative(digits)) {
            digits += 1;
        }
        if sc.relative(digits) == 46 && blank(sc.relative(digits + 1)) {
            sc.set_state(OLIST);
            sc.forward(digits + 1);
        }
        sc.set_state(DEFAULT);
    } else if sc.ch == 35 && sc.ch_next == 46 && blank(sc.relative(2)) {
        sc.set_state(OLIST);
        sc.forward(2);
        sc.set_state(DEFAULT);
    } else if sc.ch != 32 || *count > 2 {
        sc.set_state(DEFAULT);
    } else {
        *count += 1;
    }
}
fn default_state(sc: &mut Context) -> bool {
    let freeze = sc.at_line_start && sc.ch == 35;
    if freeze {
        sc.set_state(LINE_BEGIN);
    }
    if sc.matches(b"![") {
        sc.set_state(LINK);
        sc.forward(1);
    } else if sc.ch == 91 && sc.relative(-1) != 92 {
        sc.set_state(LINK);
    } else if sc.matches(&[96, 96]) && sc.relative(3) != 32 && term_start(sc) {
        let span = if sc.relative(2) == 96 { 2 } else { 1 };
        sc.set_state(CODE2);
        sc.forward(span);
    } else if sc.ch == 96 && sc.ch_next != 32 && complete_region(sc, &[96]) {
        sc.set_state(CODE);
    } else if sc.matches(b"**") && sc.relative(2) != 32 && complete_region(sc, b"**") {
        sc.set_state(STRONG1);
        sc.forward(1);
    } else if sc.matches(b"__") && sc.relative(2) != 32 && complete_region(sc, b"__") {
        sc.set_state(STRONG2);
        sc.forward(1);
    } else if sc.ch == 42 && sc.ch_next != 32 && complete_region(sc, b"*") {
        sc.set_state(EM1);
    } else if sc.ch == 95 && sc.ch_next != 32 && complete_region(sc, b"_") {
        sc.set_state(EM2);
    } else if sc.matches(b"~~") && !matches!(sc.relative(2), 126 | 32) && complete_region(sc, b"~~")
    {
        sc.set_state(STRIKEOUT);
        sc.forward(1);
    } else if newline(sc.ch) {
        sc.set_state(LINE_BEGIN);
    }
    freeze
}
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_markdown_lex(
    state: *mut c_void,
    source: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
    header_fill: bool,
) {
    let state = unsafe { &mut *state.cast::<Markdown>() };
    let source = Source(source);
    let end = start + length;
    let mut sc = Context::new(source, start, length, init);
    let mut prechar_count = 0;
    let mut link_name = false;
    if start == 0 {
        state.front = FrontMatter::detect(source, 0);
        if state.front != FrontMatter::None {
            sc.set_state(FRONT_MARK);
        }
    }
    while sc.more {
        if sc.ch == 92 {
            sc.forward(1);
            continue;
        }
        if sc.state == BLOCKQUOTE {
            sc.set_state(LINE_BEGIN);
        }
        let mut freeze = false;
        match sc.state {
            CODE2 if sc.matches(&[96, 96]) => {
                let span = if sc.relative(2) == 96 { 3 } else { 2 };
                sc.forward(span);
                sc.set_state(DEFAULT);
            }
            CODE if sc.ch == 96 && sc.ch_prev != 32 => sc.forward_set_state(DEFAULT),
            FRONT_MARK if sc.at_line_start && sc.current_line > 0 => {
                sc.set_state(if sc.current_line > 1 {
                    DEFAULT
                } else if sc.ch == 123 {
                    FRONT
                } else {
                    FRONT_KEY
                });
            }
            FRONT if sc.at_line_start => {
                let marker = FrontMatter::detect(source, sc.current_pos);
                sc.set_state(if marker == state.front {
                    FRONT_MARK
                } else if matches!(sc.ch, 123 | 125) {
                    FRONT
                } else {
                    FRONT_KEY
                });
            }
            FRONT_KEY => {
                let value = match state.front {
                    FrontMatter::Yaml => matches!(sc.ch, 58 | 32),
                    FrontMatter::Toml => matches!(sc.ch, 61 | 32),
                    FrontMatter::Json => matches!(sc.ch, 58 | 123),
                    FrontMatter::None => false,
                };
                if sc.at_line_end || value {
                    sc.set_state(FRONT);
                }
            }
            STRONG1 | STRONG2 | STRIKEOUT => {
                let marker = match sc.state {
                    STRONG1 => b"**",
                    STRONG2 => b"__",
                    _ => b"~~",
                };
                if (sc.matches(marker) && sc.ch_prev != 32) || newline(sc.relative(2)) {
                    sc.forward(2);
                    sc.set_state(DEFAULT);
                }
            }
            EM1 | EM2 => {
                let marker = if sc.state == EM1 { 42 } else { 95 };
                if (sc.ch == marker && sc.ch_prev != 32) || newline(sc.ch_next) {
                    sc.forward_set_state(DEFAULT);
                }
            }
            CODE_BLOCK if sc.at_line_start && sc.matches(b"~~~") => {
                let mut offset = 1;
                while !newline(sc.relative(offset)) && sc.current_pos + (offset as usize) < end {
                    offset += 1;
                }
                sc.forward(offset);
                sc.set_state(DEFAULT);
            }
            LINE_BEGIN => line_begin(&mut sc, end, header_fill, &mut prechar_count),
            HEADER1..=HEADER6 => {
                if header_fill && sc.at_line_start {
                    sc.set_state(LINE_BEGIN);
                    freeze = true;
                } else if !header_fill && newline(sc.ch) {
                    sc.set_state(LINE_BEGIN);
                }
            }
            _ => {}
        }
        if sc.state == PRECHAR {
            prechar(&mut sc, end, &mut prechar_count);
        }
        if sc.state == LINK {
            if sc.matches(b"](") && sc.relative(-1) != 92 {
                sc.forward(2);
                link_name = true;
            } else if sc.matches(b"]:") && sc.relative(-1) != 92 {
                sc.forward(2);
                sc.set_state(DEFAULT);
            } else if (!link_name && sc.ch == 93 || link_name && sc.ch == 41)
                && sc.relative(-1) != 92
            {
                sc.forward(1);
                sc.set_state(DEFAULT);
                if link_name {
                    link_name = false;
                }
            }
        }
        if sc.state == DEFAULT {
            freeze |= default_state(&mut sc);
        }
        if !freeze {
            sc.forward(1);
        }
    }
    sc.complete();
}
