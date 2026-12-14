//! Rust port of LexAsciidoc.cxx, based on Jon Strait's Markdown lexer.
//! See ../../lexilla/License.txt.

use std::ffi::c_void;

use crate::lexlib::support;
use support::{Context, Source};

const DEFAULT: i32 = 0;
const STRONG1: i32 = 1;
const STRONG2: i32 = 2;
const EM1: i32 = 3;
const EM2: i32 = 4;
const HEADER1: i32 = 5;
const ULIST: i32 = 11;
const OLIST: i32 = 12;
const BLOCKQUOTE: i32 = 13;
const LINK: i32 = 14;
const CODE_BLOCK: i32 = 15;
const PASS_BLOCK: i32 = 16;
const COMMENT: i32 = 17;
const COMMENT_BLOCK: i32 = 18;
const LITERAL: i32 = 19;
const LITERAL_BLOCK: i32 = 20;
const ATTRIBUTE: i32 = 21;
const ATTRIBUTE_VALUE: i32 = 22;
const MACRO: i32 = 23;

fn newline(ch: i32) -> bool {
    matches!(ch, 0 | 10 | 13)
}

fn term_start(sc: &Context) -> bool {
    sc.current_pos == 0 || sc.ch_prev == 0 || matches!(sc.ch_prev, 9..=13 | 32)
}

fn list_prefix(sc: &Context, marker: u8) -> Option<isize> {
    (1..=6).rev().find(|&count| {
        (0..count).all(|offset| sc.relative(offset) == i32::from(marker))
            && sc.relative(count) == 32
    })
}

fn block_delimiter(sc: &Context, marker: &[u8]) -> bool {
    sc.at_line_start && sc.matches(marker) && newline(sc.relative(marker.len() as isize))
}

fn start_default(sc: &mut Context) -> bool {
    if sc.at_line_start {
        if let Some(count) = list_prefix(sc, b'=') {
            sc.set_state(HEADER1 + count as i32 - 1);
            sc.forward(count);
            return false;
        }
        for (marker, state) in [(b'*', ULIST), (b'.', OLIST)] {
            if let Some(count) = list_prefix(sc, marker) {
                sc.set_state(state);
                sc.forward(count);
                sc.set_state(DEFAULT);
                return false;
            }
        }
        if sc.matches(b"> ") {
            sc.set_state(BLOCKQUOTE);
            sc.forward(1);
            return false;
        }
    }
    if !sc.at_line_start && sc.ch == 91 && sc.ch_prev != 92 && sc.ch_next != 32 {
        sc.forward(1);
        sc.set_state(LINK);
        return true;
    }
    for (marker, state) in [
        (b"----".as_slice(), CODE_BLOCK),
        (b"++++".as_slice(), PASS_BLOCK),
        (b"////".as_slice(), COMMENT_BLOCK),
    ] {
        if block_delimiter(sc, marker) {
            sc.set_state(state);
            sc.forward(4);
            return false;
        }
    }
    if sc.at_line_start && sc.matches(b"//") {
        sc.set_state(COMMENT);
        sc.forward(1);
    } else if sc.ch == 43 && sc.ch_prev != 92 && sc.ch_next != 32 && term_start(sc) {
        sc.forward(1);
        sc.set_state(LITERAL);
        return true;
    } else if block_delimiter(sc, b"....") {
        sc.set_state(LITERAL_BLOCK);
        sc.forward(4);
    } else if sc.at_line_start && sc.ch == 58 && sc.ch_next != 32 {
        sc.set_state(ATTRIBUTE);
    } else if sc.matches(b"**") && sc.relative(2) != 32 {
        sc.set_state(STRONG2);
        sc.forward(1);
    } else if sc.ch == 42 && sc.ch_next != 32 && term_start(sc) {
        sc.set_state(STRONG1);
    } else if sc.matches(b"__") && sc.relative(2) != 32 {
        sc.set_state(EM2);
        sc.forward(1);
    } else if sc.ch == 95 && sc.ch_next != 32 && term_start(sc) {
        sc.set_state(EM1);
    } else if sc.at_line_start && sc.ch == 91 && sc.ch_next != 32 {
        sc.forward(1);
        sc.set_state(MACRO);
        return true;
    } else {
        for (start, name, colons) in [
            (true, "ifdef::", 2),
            (true, "ifeval::", 2),
            (true, "ifndef::", 2),
            (true, "endif::", 2),
            (true, "audio::", 2),
            (true, "include::", 2),
            (true, "image::", 2),
            (true, "video::", 2),
            (false, "asciimath:", 1),
            (false, "btn:", 1),
            (false, "image:", 1),
            (false, "kbd:", 1),
            (false, "latexmath:", 1),
            (false, "link:", 1),
            (false, "mailto:", 1),
            (false, "menu:", 1),
            (false, "pass:", 1),
            (false, "stem:", 1),
            (false, "xref:", 1),
            (true, "CAUTION:", 1),
            (true, "IMPORTANT:", 1),
            (true, "NOTE:", 1),
            (true, "TIP:", 1),
            (true, "WARNING:", 1),
        ] {
            if (!start || sc.at_line_start) && sc.matches(name.as_bytes()) {
                sc.set_state(MACRO);
                // Original metadata deliberately uses eight bytes for asciimath.
                sc.forward(if name == "asciimath:" {
                    8
                } else {
                    (name.len() - colons) as isize
                });
                sc.set_state(DEFAULT);
                sc.forward(colons as isize - 1);
                break;
            }
        }
    }
    false
}

unsafe fn notex_asciidoc_lex(
    source: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let mut sc = Context::new(Source(source), start, length, init);
    while sc.more {
        if sc.ch == 92 {
            sc.forward(1);
            continue;
        }
        if newline(sc.ch) {
            if !matches!(
                sc.state,
                CODE_BLOCK | PASS_BLOCK | COMMENT_BLOCK | LITERAL_BLOCK
            ) {
                sc.set_state(DEFAULT);
            }
            sc.forward(1);
            continue;
        }
        let mut freeze = false;
        match sc.state {
            STRONG1 | EM1 => {
                let marker = if sc.state == STRONG1 { 42 } else { 95 };
                if sc.ch == marker && sc.ch_prev != 32 {
                    sc.forward(1);
                    sc.set_state(DEFAULT);
                    freeze = true;
                }
            }
            STRONG2 | EM2 => {
                let marker = if sc.state == STRONG2 { b"**" } else { b"__" };
                if sc.matches(marker) && sc.ch_prev != 32 {
                    sc.forward(2);
                    sc.set_state(DEFAULT);
                    freeze = true;
                }
            }
            LINK | MACRO if sc.ch == 93 && sc.ch_prev != 92 => sc.set_state(DEFAULT),
            CODE_BLOCK | PASS_BLOCK | COMMENT_BLOCK | LITERAL_BLOCK => {
                let marker = match sc.state {
                    CODE_BLOCK => b"----",
                    PASS_BLOCK => b"++++",
                    COMMENT_BLOCK => b"////",
                    _ => b"....",
                };
                if block_delimiter(&sc, marker) {
                    sc.forward(4);
                    sc.set_state(DEFAULT);
                }
            }
            LITERAL if sc.ch == 43 && sc.ch_prev != 92 => sc.set_state(DEFAULT),
            ATTRIBUTE if sc.ch == 58 && sc.ch_prev != 32 && sc.ch_next == 32 => {
                sc.forward(1);
                sc.set_state(ATTRIBUTE_VALUE);
            }
            DEFAULT => freeze = start_default(&mut sc),
            _ => {}
        }
        if !freeze {
            sc.forward(1);
        }
    }
    sc.complete();
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_asciidoc(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_asciidoc_lex(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 134, // SCLEX_ASCIIDOC
    name: c"asciidoc",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_asciidoc, folder: None, classes: &[] },
    word_list_descriptions: None,
};
