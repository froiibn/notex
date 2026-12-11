//! TeX lexical and folding logic ported from Lexilla. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const SPECIAL: i32 = 1;
const GROUP: i32 = 2;
const SYMBOL: i32 = 3;
const COMMAND: i32 = 4;
const TEXT: i32 = 5;
const FOLD_BASE: i32 = 0x400;
const FOLD_MASK: i32 = 0xfff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

fn eol(source: Source, pos: usize) -> bool {
    let ch = source.byte(pos as isize, 0);
    ch == b'\n' || (ch == b'\r' && source.byte(pos as isize + 1, 0) != b'\n')
}
fn alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn command_character(ch: i32) -> bool {
    alpha(ch) || matches!(ch, 64 | 33 | 63)
}
fn space(ch: u8) -> bool {
    ch == b' ' || (b'\t'..=b'\r').contains(&ch)
}

fn interface(source: Source, end: usize, default: i32) -> i32 {
    if source.byte(0, 0) != b'%' {
        return default;
    }
    let mut line = Vec::with_capacity(1023);
    for pos in 0..end {
        line.push(source.byte(pos as isize, 0));
        if eol(source, pos) || line.len() == 1023 {
            let text = &line[..line.iter().position(|&ch| ch == 0).unwrap_or(line.len())];
            for (name, index) in [
                (b"all".as_slice(), 0),
                (b"tex", 1),
                (b"nl", 2),
                (b"en", 3),
                (b"de", 4),
                (b"cz", 5),
                (b"it", 6),
                (b"ro", 7),
                (b"latex", 8),
            ] {
                let mut pattern = b"interface=".to_vec();
                pattern.extend_from_slice(name);
                if text.windows(pattern.len()).any(|chunk| chunk == pattern) {
                    return index;
                }
            }
            if source.byte(1, 0) == b'D' && text.windows(10).any(|chunk| chunk == b"%D \\module") {
                return 3;
            }
            return default;
        }
    }
    default
}

unsafe fn notex_tex_lex(
    accessor: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    _: i32,
) {
    let source = Source(accessor);
    source.start_at(start);
    source.start_segment(start);
    let process_comment = source.property("lexer.tex.comment.process", 0) == 1;
    let mut use_keywords = source.property("lexer.tex.use.keywords", 1) == 1;
    let auto_if = source.property("lexer.tex.auto.if", 1) == 1;
    let mut current_interface = interface(
        source,
        start + length,
        source.property("lexer.tex.interface.default", 1),
    );
    if current_interface == 0 {
        use_keywords = false;
        current_interface = 1;
    }
    let slot = current_interface.clamp(1, 8) as usize - 1;
    let mut sc = Context::new(source, start, length, TEXT);
    let mut going = sc.more;
    let mut new_if = false;
    let mut in_comment = false;
    while going {
        if !sc.more {
            going = false;
        }
        if in_comment {
            if sc.at_line_end {
                sc.set_state(TEXT);
                new_if = false;
                in_comment = false;
            }
        } else if !command_character(sc.ch) {
            if sc.state == COMMAND {
                if sc.length_current() == 1 {
                    if sc.ch == 94 && sc.ch_next == 94 {
                        sc.forward(2);
                    }
                    sc.forward_set_state(TEXT);
                } else {
                    let current = sc.current(99, false);
                    let token = current.get(1..).unwrap_or_default();
                    if support::keyword_empty(words, slot) || !use_keywords || token.len() == 1 {
                        sc.set_state(COMMAND);
                        new_if = false;
                    } else if keyword(words, slot, token) {
                        sc.set_state(COMMAND);
                        new_if = auto_if && token == b"newif";
                    } else if auto_if
                        && !new_if
                        && token.starts_with(b"if")
                        && keyword(words, slot, b"if")
                    {
                        sc.set_state(COMMAND);
                    } else {
                        sc.change_state(TEXT);
                        sc.set_state(TEXT);
                        new_if = false;
                    }
                }
            }
            match sc.ch {
                37 => {
                    sc.set_state(SYMBOL);
                    if !eol(source, sc.current_pos + 1) {
                        sc.forward_set_state(DEFAULT);
                    }
                    in_comment = !process_comment;
                    new_if = false;
                }
                94 if sc.ch_next == 94 => {
                    sc.set_state(TEXT);
                    sc.forward_set_state(TEXT);
                }
                91 | 93 | 61 | 35 | 40 | 41 | 60 | 62 | 34 => {
                    sc.set_state(SPECIAL);
                    new_if = false;
                }
                123 | 125 | 36 => {
                    sc.set_state(GROUP);
                    new_if = false;
                }
                126 | 94 | 95 | 38 | 45 | 43 | 96 | 47 | 124 => {
                    sc.set_state(SYMBOL);
                    new_if = false;
                }
                92 => sc.set_state(COMMAND),
                32 => sc.set_state(TEXT),
                _ if sc.at_line_end => {
                    sc.set_state(TEXT);
                    new_if = false;
                    in_comment = false;
                }
                _ => sc.set_state(TEXT),
            }
        } else if sc.state != COMMAND {
            sc.set_state(TEXT);
        }
        sc.forward(1);
    }
    sc.change_state(TEXT);
    sc.complete();
}

fn parse_command(source: Source, start: usize) -> Vec<u8> {
    let first = source.byte(start as isize + 1, 0);
    if matches!(first, b',' | b':' | b';' | b'%') {
        return vec![first];
    }
    (0..99)
        .map(|offset| source.byte((start + offset + 1) as isize, 0))
        .take_while(|&ch| alpha(ch as i32))
        .collect()
}
fn paired(token: &[u8]) -> i32 {
    let mut level = 0;
    if [
        b"begin".as_slice(),
        b"FoldStart",
        b"abstract",
        b"unprotect",
        b"title",
        b"documentclass",
    ]
    .contains(&token)
        || token.starts_with(b"start")
        || token.starts_with(b"Start")
        || token.starts_with(b"if")
    {
        level = 1;
    }
    if [
        b"end".as_slice(),
        b"FoldStop",
        b"maketitle",
        b"protect",
        b"fi",
    ]
    .contains(&token)
        || token.starts_with(b"stop")
        || token.starts_with(b"Stop")
    {
        level = -1;
    }
    level
}
fn unpaired(token: &[u8]) -> i32 {
    i32::from(
        [
            b"part".as_slice(),
            b"chapter",
            b"section",
            b"subsection",
            b"subsubsection",
            b"CJKfamily",
            b"appendix",
            b"Topic",
            b"topic",
            b"subject",
            b"subsubject",
            b"def",
            b"gdef",
            b"edef",
            b"xdef",
            b"framed",
            b"frame",
            b"foilhead",
            b"overlays",
            b"slide",
        ]
        .contains(&token),
    )
}
fn comment_line(source: Source, line: isize) -> bool {
    let mut pos = source.line_start(line);
    let end = source.line_start(line + 1) - 1;
    while pos < end {
        match source.byte(pos, 0) {
            b'%' => return true,
            b' ' => {}
            _ => return false,
        }
        pos += 1;
    }
    false
}

unsafe fn notex_tex_fold(
    accessor: *mut c_void,
    _: *const c_void,
    start: usize,
    length: usize,
) {
    let source = Source(accessor);
    let compact = source.property("fold.compact", 1) != 0;
    let fold_comment = source.property("fold.comment", 0) != 0;
    let mut line = source.line(start as isize);
    let mut previous = source.level(line) & FOLD_MASK;
    let mut level = previous;
    let mut visible = 0;
    for pos in start..start + length {
        let ch = source.byte(pos as isize, 0);
        let following = source.byte(pos as isize + 1, 0);
        let at_eol = ch == b'\n' || (ch == b'\r' && following != b'\n');
        if ch == b'\\' {
            let command = parse_command(source, pos);
            level += paired(&command) + unpaired(&command);
        }
        if level > FOLD_BASE && matches!(ch, b'\r' | b'\n') && following == b'\\' {
            level -= unpaired(&parse_command(source, pos + 1));
        }
        if source.matches(pos as isize, b"%%--{{") {
            level += 1;
        }
        if source.matches(pos as isize, b"%%}}--") {
            level -= 1;
        }
        if ch == b'\\' && following == b'[' {
            level += 1;
        }
        if ch == b'\\' && following == b']' {
            level -= 1;
        }
        if fold_comment && at_eol && comment_line(source, line) {
            if (line == 0 || !comment_line(source, line - 1)) && comment_line(source, line + 1) {
                level += 1;
            } else if line != 0 && comment_line(source, line - 1) && !comment_line(source, line + 1)
            {
                level -= 1;
            }
        }
        if at_eol {
            let mut current = previous;
            if visible == 0 && compact {
                current |= FOLD_WHITE;
            }
            if level > previous && visible > 0 {
                current |= FOLD_HEADER;
            }
            if current != source.level(line) {
                source.set_level(line, current);
            }
            line += 1;
            previous = level;
            visible = 0;
        }
        if !space(ch) {
            visible += 1;
        }
    }
    source.set_level(line, previous | (source.level(line) & !FOLD_MASK));
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_tex(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_tex_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_tex(start: usize, length: isize, _: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_tex_fold(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 49, // SCLEX_TEX
    name: c"tex",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_tex, folder: Some(lexilla_fold_tex), classes: &[] },
    word_list_descriptions: Some(&[c"TeX, eTeX, pdfTeX, Omega", c"ConTeXt Dutch", c"ConTeXt English", c"ConTeXt German", c"ConTeXt Czech", c"ConTeXt Italian", c"ConTeXt Romanian"]),
};
