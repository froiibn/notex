//! Txt2tags scanner ported from Lexilla. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source};
const DEFAULT: i32 = 0;
const LINE: i32 = 1;
const STRONG: i32 = 2;
const EM1: i32 = 4;
const EM2: i32 = 5;
const PRECHAR: i32 = 12;
const ULIST: i32 = 13;
const OLIST: i32 = 14;
const QUOTE: i32 = 15;
const STRIKE: i32 = 16;
const HRULE: i32 = 17;
const LINK: i32 = 18;
const CODE: i32 = 19;
const CODE2: i32 = 20;
const CODEBK: i32 = 21;
const COMMENT: i32 = 22;
const OPTION: i32 = 23;
const PREPROC: i32 = 24;
const POSTPROC: i32 = 25;
fn newline(ch: i32) -> bool {
    matches!(ch, 10 | 13)
}
fn space(ch: i32) -> bool {
    matches!(ch, 9 | 32)
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn follow(sc: &mut Context, end: usize, state: i32) {
    let mut i = 1;
    while sc.relative(i) == 37 {
        i += 1;
    }
    while space(sc.relative(i)) && (sc.current_pos as isize + i) < end as isize {
        i += 1;
    }
    if newline(sc.relative(i)) || sc.current_pos as isize + i == end as isize {
        sc.forward(i);
        sc.change_state(state);
        sc.set_state(LINE);
    }
}
fn previous_content(sc: &Context) -> bool {
    let mut i = -1;
    while sc.current_pos as isize + i != 0 && !newline(sc.relative(i)) {
        i -= 1;
    }
    i -= 1;
    while sc.current_pos as isize + i != 0 {
        if newline(sc.relative(i)) {
            break;
        }
        if !space(sc.relative(i)) {
            return true;
        }
        i -= 1;
    }
    false
}
fn hrule(sc: &mut Context, end: usize) -> bool {
    let mut count = 1;
    let mut i = 0;
    loop {
        i += 1;
        let ch = sc.relative(i);
        if ch == sc.ch {
            count += 1;
        } else if !space(ch) || sc.current_pos as isize + i == end as isize {
            if (newline(ch) || sc.current_pos as isize + i == end as isize)
                && count >= 20
                && !previous_content(sc)
            {
                sc.set_state(HRULE);
                sc.forward(i);
                sc.set_state(LINE);
                return true;
            }
            sc.set_state(DEFAULT);
            return false;
        }
    }
}
unsafe fn notex_txt2tags_lex(
    raw: *mut c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let end = start + length;
    let mut prechar = 0;
    let mut sc = Context::new(Source(raw), start, length, init);
    while sc.more {
        if sc.ch == 92 {
            sc.forward(1);
            continue;
        }
        if sc.state == QUOTE {
            sc.forward(2);
            sc.set_state(LINE);
        }
        for state in [OPTION, POSTPROC, PREPROC, COMMENT] {
            if sc.state == state {
                follow(&mut sc, end, state);
            }
        }
        match sc.state {
            CODE2 => {
                if newline(sc.ch) {
                    sc.set_state(LINE);
                }
                if sc.matches(b"``") && sc.relative(-2) != 32 {
                    sc.forward(2);
                    sc.set_state(DEFAULT);
                }
            }
            CODE => {
                if newline(sc.ch) {
                    sc.set_state(LINE);
                }
                if sc.ch == 124 && sc.ch_prev != 32 {
                    sc.forward_set_state(DEFAULT);
                }
            }
            STRONG => {
                if newline(sc.ch) {
                    sc.set_state(LINE);
                }
                if sc.matches(b"**") && sc.ch_prev != 32 {
                    sc.forward(2);
                    sc.set_state(DEFAULT);
                }
            }
            EM1 | EM2 => {
                let state = sc.state;
                if newline(sc.ch) {
                    sc.set_state(LINE);
                }
                if sc.matches(if state == EM1 { b"//" } else { b"__" }) && sc.ch_prev != 32 {
                    sc.forward(2);
                    sc.forward_set_state(DEFAULT);
                }
            }
            CODEBK => {
                if newline(sc.ch) {
                    sc.set_state(LINE);
                }
                if sc.at_line_start && sc.matches(b"```") {
                    let mut i = 1;
                    while !newline(sc.relative(i)) && sc.current_pos as isize + i < end as isize {
                        i += 1;
                    }
                    sc.forward(i);
                    sc.set_state(DEFAULT);
                }
            }
            STRIKE => {
                if newline(sc.ch) {
                    sc.set_state(LINE);
                }
                if sc.matches(b"--") && sc.ch_prev != 32 {
                    sc.forward(2);
                    sc.set_state(DEFAULT);
                }
            }
            LINE => {
                let mut header = 0;
                for marker in *b"=+" {
                    for n in (2..=6).rev() {
                        if sc.matches(&vec![marker; n]) {
                            header = n as i32 + 5;
                            break;
                        }
                    }
                    if header != 0 {
                        break;
                    }
                }
                if header != 0 {
                    sc.set_state(header);
                    sc.forward(1);
                } else if sc.ch == 61 {
                    if sc.ch_next == 46 && space(sc.relative(2)) {
                        prechar = 0;
                        sc.set_state(PRECHAR);
                    } else {
                        sc.set_state(6);
                        sc.forward(1);
                    }
                } else if sc.ch == 43 {
                    if sc.ch_next == 32 && space(sc.relative(1)) {
                        sc.set_state(OLIST);
                        sc.forward(2);
                        sc.set_state(DEFAULT);
                    } else {
                        sc.set_state(6);
                        sc.forward(1);
                    }
                } else if sc.matches(b"```") {
                    sc.set_state(if !previous_content(&sc) {
                        CODEBK
                    } else {
                        DEFAULT
                    });
                } else if sc.matches(b"%!preproc") {
                    sc.set_state(PREPROC);
                } else if sc.matches(b"%!postproc") {
                    sc.set_state(POSTPROC);
                } else if sc.matches(b"%!") {
                    sc.set_state(OPTION);
                } else if sc.ch == 37 {
                    sc.set_state(COMMENT);
                } else if sc.ch == 45 {
                    prechar = 0;
                    sc.set_state(PRECHAR);
                } else if sc.ch == 58 {
                    prechar = 0;
                    sc.set_state(OLIST);
                    sc.forward(1);
                    sc.set_state(PRECHAR);
                } else if newline(sc.ch) {
                    sc.set_state(LINE);
                } else {
                    prechar = 0;
                    sc.set_state(PRECHAR);
                }
            }
            6..=11
                if newline(sc.ch) => {
                    sc.set_state(LINE);
                }
            _ => {}
        }
        if sc.state == PRECHAR {
            if sc.matches(b"\"\"\"") && prechar < 5 {
                sc.set_state(QUOTE);
                sc.forward(1);
            } else if sc.ch == 45 && hrule(&mut sc, end) {
            } else if sc.ch == 45 && space(sc.ch_next) {
                sc.set_state(ULIST);
                sc.forward_set_state(DEFAULT);
            } else if digit(sc.ch) {
                let mut n = 1;
                while digit(sc.relative(n)) {
                    n += 1;
                }
                if sc.relative(n) == 46 && space(sc.relative(n + 1)) {
                    sc.set_state(OLIST);
                    sc.forward(n + 1);
                    sc.set_state(DEFAULT);
                }
            } else if sc.ch == 43 && sc.ch_next == 32 && space(sc.relative(2)) {
            } else if sc.ch != 32 || prechar > 2 {
                sc.set_state(DEFAULT);
            } else {
                prechar += 1;
            }
        }
        if sc.state == DEFAULT {
            if sc.matches(b"![") || sc.ch == 91 {
                let (mut i, mut j, mut k) = (0, 0, 0);
                let len = end.saturating_sub(sc.current_pos) as isize;
                while i < len {
                    i += 1;
                    if sc.relative(i) == 93 && sc.relative(i - 1) != 92 {
                        break;
                    }
                }
                if sc.relative(i) == 93 {
                    j = i;
                    i += 1;
                    if sc.relative(i) == 40 {
                        while i < len {
                            i += 1;
                            if sc.relative(i) == 40 && sc.relative(i - 1) != 92 {
                                break;
                            }
                        }
                        if sc.relative(i) == 40 {
                            k = i;
                        }
                    } else {
                        let mut bracket = sc.relative(i) == 91;
                        if !bracket {
                            i += 1;
                            bracket = sc.relative(i) == 91;
                        }
                        if bracket {
                            while i < len {
                                i += 1;
                                if sc.relative(i) == 93 && sc.relative(i - 1) != 92 {
                                    break;
                                }
                            }
                            if sc.relative(i) == 93 {
                                k = i;
                            }
                        }
                    }
                }
                if j != 0 {
                    sc.set_state(LINK);
                    sc.forward(j);
                    if k != 0 {
                        sc.forward(k - j);
                    }
                    sc.forward_set_state(DEFAULT);
                }
            }
            if sc.matches(b"``") && sc.relative(3) != 32 {
                sc.set_state(CODE2);
                sc.forward(1);
            } else if sc.ch == 124 && sc.relative(3) != 32 {
                sc.set_state(CODE);
            } else if sc.matches(b"**") && sc.relative(2) != 32 {
                sc.set_state(STRONG);
                sc.forward(1);
            } else if sc.matches(b"//") && sc.relative(2) != 32 {
                sc.set_state(EM1);
                sc.forward(1);
            } else if sc.matches(b"__") && sc.relative(2) != 32 {
                sc.set_state(EM2);
                sc.forward(1);
            } else if sc.matches(b"--") && sc.relative(2) != 32 {
                sc.set_state(STRIKE);
                sc.forward(1);
            } else if newline(sc.ch) {
                sc.set_state(LINE);
            }
        }
        sc.forward(1);
    }
    sc.complete();
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_txt2tags(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_txt2tags_lex(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 99, // SCLEX_TXT2TAGS
    name: c"txt2tags",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_txt2tags, folder: None, classes: &[] },
    word_list_descriptions: None,
};
