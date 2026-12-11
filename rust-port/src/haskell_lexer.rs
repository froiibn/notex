//! Haskell and literate Haskell state machines, ported from LexHaskell.cxx.
//! See lexilla/License.txt for the original license and attribution.
use crate::lexlib::support;
use std::ffi::c_void;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const IDENT: i32 = 1;
const KEYWORD: i32 = 2;
const NUMBER: i32 = 3;
const STRING: i32 = 4;
const CHAR: i32 = 5;
const MODULE: i32 = 7;
const CAPITAL: i32 = 8;
const OP: i32 = 11;
const COMMENTLINE: i32 = 13;
const BLOCK: i32 = 14;
const PRAGMA: i32 = 17;
const PP: i32 = 18;
const STRING_EOL: i32 = 19;
const RESERVED: i32 = 20;
const LIT_COMMENT: i32 = 21;
const LIT_DELIM: i32 = 22;
fn member(ch: i32, set: &[u8]) -> bool {
    (0..128).contains(&ch) && set.contains(&(ch as u8))
}
fn digit(ch: i32, base: i32) -> bool {
    ch >= 48 && ch < 48 + base.min(10)
        || base > 10 && ((ch >= 65 && ch < 65 + base - 10) || (ch >= 97 && ch < 97 + base - 10))
}
fn letter(ch: i32) -> bool {
    if ch < 128 {
        member(ch, b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ")
    } else {
        matches!(support::category(ch), 0 | 1 | 2 | 4)
    }
}
fn upper(ch: i32) -> bool {
    if ch < 128 {
        (65..=90).contains(&ch)
    } else {
        matches!(support::category(ch), 0 | 2)
    }
}
fn start_word(ch: i32) -> bool {
    ch == 95 || letter(ch)
}
fn word(ch: i32) -> bool {
    member(ch, b"_'")
        || if ch < 128 {
            letter(ch) || digit(ch, 10)
        } else {
            matches!(support::category(ch), 0 | 1 | 2 | 4 | 8 | 10)
        }
}
fn operator(ch: i32) -> bool {
    if ch < 128 {
        member(ch, b"!#$%&*+-./:<=>?@^|~\\")
    } else {
        matches!(support::category(ch), 11 | 12 | 17 | 18 | 19 | 20 | 21)
    }
}
fn block(style: i32) -> bool {
    (14..=16).contains(&style)
}
fn external(style: i32) -> bool {
    matches!(style, PP | LIT_COMMENT | LIT_DELIM)
}
fn comment(style: i32) -> bool {
    (13..=16).contains(&style) || style == LIT_COMMENT || style == LIT_DELIM
}
fn block_style(n: u32) -> i32 {
    BLOCK + (n % 3) as i32
}
#[derive(Default)]
struct LineInfo {
    nest: u32,
    nonexternal: i32,
    pragma: bool,
    lmode: i32,
    mode: i32,
}
impl LineInfo {
    fn new(state: i32) -> Self {
        Self {
            nest: (state >> 10) as u32,
            nonexternal: (state >> 5) & 31,
            pragma: state & 16 != 0,
            lmode: (state >> 3) & 1,
            mode: state & 7,
        }
    }
    fn state(&self) -> i32 {
        ((self.nest << 10) as i32)
            | (self.nonexternal << 5)
            | ((self.pragma as i32) << 4)
            | (self.lmode << 3)
            | self.mode
    }
}
fn skip_hash(sc: &mut Context, flags: u32, count: i32) {
    if flags & 1 != 0 && sc.ch == 35 {
        sc.forward(1);
        if count == 2 && sc.ch == 35 {
            sc.forward(1);
        } else if count == 3 {
            while sc.ch == 35 {
                sc.forward(1);
            }
        }
    }
}
unsafe fn notex_haskell_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    mut init: i32,
    flags: u32,
    literate: bool,
) {
    let s = Source(raw);
    let mut line = s.line(start as isize);
    let mut hs = LineInfo::new(if line != 0 { s.line_state(line - 1) } else { 0 });
    if init == STRING_EOL {
        init = DEFAULT;
    } else if init == LIT_DELIM {
        init = hs.nonexternal;
    }
    let mut sc = Context::new(s, start, length, init);
    let mut base = 10;
    let mut dot = false;
    let mut dashes = false;
    let mut middle_op = false;
    while sc.more {
        if !external(sc.state) {
            hs.nonexternal = sc.state;
        }
        if sc.at_line_end {
            s.set_line_state(line, hs.state());
            line += 1;
        }
        if sc.ch == 92 && member(sc.ch_next, b"\r\n") && matches!(sc.state, STRING | PP) {
            s.set_line_state(line, hs.state());
            line += 1;
            sc.forward(1);
            if sc.ch == 13 && sc.ch_next == 10 {
                sc.forward(1);
            }
            sc.forward(1);
            continue;
        }
        if sc.at_line_start {
            if sc.state == STRING || sc.state == CHAR {
                let state = sc.state;
                sc.set_state(state);
            }
            if literate && hs.lmode == 0 && !external(sc.state) {
                sc.set_state(LIT_COMMENT);
            }
        }
        if literate && hs.lmode == 0 && sc.at_line_start && sc.ch == 62 {
            sc.set_state(LIT_DELIM);
            sc.forward_set_state(hs.nonexternal);
        } else if literate
            && hs.lmode == 0
            && sc.at_line_start
            && (member(sc.ch, b" \t") || sc.matches(b"\\begin{code}"))
        {
            let state = sc.state;
            sc.set_state(state);
            while member(sc.ch, b" \t") && sc.more {
                sc.forward(1);
            }
            if sc.matches(b"\\begin{code}") {
                sc.forward(12);
                let mut correct = true;
                while !sc.at_line_end && sc.more {
                    if !member(sc.ch, b" \t") {
                        correct = false;
                    }
                    sc.forward(1);
                }
                if correct {
                    sc.change_state(LIT_DELIM);
                    hs.lmode = 1;
                }
            }
        } else if literate && hs.lmode == 1 && sc.at_line_start && sc.matches(b"\\end{code}") {
            sc.set_state(LIT_DELIM);
            sc.forward(10);
            while !sc.at_line_end && sc.more {
                sc.forward(1);
            }
            sc.set_state(LIT_COMMENT);
            hs.lmode = 0;
        } else if sc.at_line_start
            && sc.ch == 35
            && flags & 16 != 0
            && (flags & 32 == 0 || sc.state == DEFAULT)
        {
            sc.set_state(PP);
            sc.forward(1);
        } else if sc.state == LIT_COMMENT {
            sc.forward(1);
        } else if sc.state == LIT_DELIM {
            sc.forward_set_state(hs.nonexternal);
        } else if sc.state == PP {
            if sc.at_line_end {
                sc.set_state(if flags & 32 != 0 {
                    DEFAULT
                } else {
                    hs.nonexternal
                });
                sc.forward(1);
            } else if flags & 32 != 0 && !letter(sc.ch) {
                sc.set_state(DEFAULT);
            } else {
                sc.forward(1);
            }
        } else if sc.state == OP {
            let mut style = OP;
            if sc.ch == 58 && !middle_op && !(sc.ch_next == 58 && !operator(sc.relative(2))) {
                style = CAPITAL;
            }
            middle_op = false;
            while operator(sc.ch) {
                sc.forward(1);
            }
            if keyword(words, 2, &sc.current(100, false)) {
                style = RESERVED;
            }
            sc.change_state(style);
            sc.set_state(DEFAULT);
        } else if sc.state == STRING || sc.state == CHAR {
            let terminator = if sc.state == STRING { 34 } else { 39 };
            if sc.at_line_end {
                sc.change_state(STRING_EOL);
                sc.forward_set_state(DEFAULT);
            } else if sc.ch == terminator {
                sc.forward(1);
                skip_hash(&mut sc, flags, 1);
                sc.set_state(DEFAULT);
            } else if sc.ch == 92 {
                sc.forward(2);
            } else {
                sc.forward(1);
            }
        } else if sc.state == NUMBER {
            if sc.at_line_end {
                sc.set_state(DEFAULT);
                sc.forward(1);
            } else if digit(sc.ch, base) {
                sc.forward(1);
            } else if sc.ch == 46 && dot && digit(sc.ch_next, base) {
                sc.forward(2);
                dot = false;
            } else if base == 10
                && member(sc.ch, b"eE")
                && (digit(sc.ch_next, 10) || member(sc.ch_next, b"+-"))
            {
                sc.forward(1);
                if member(sc.ch, b"+-") {
                    sc.forward(1);
                }
            } else {
                skip_hash(&mut sc, flags, 2);
                sc.set_state(DEFAULT);
            }
        } else if sc.state == IDENT {
            let mut style = if upper(sc.ch) { CAPITAL } else { IDENT };
            sc.forward(1);
            while sc.more {
                if word(sc.ch) {
                    sc.forward(1);
                } else if sc.ch == 46 && style == CAPITAL {
                    if upper(sc.ch_next) {
                        sc.forward(1);
                        style = CAPITAL;
                    } else if start_word(sc.ch_next) {
                        sc.forward(1);
                        style = IDENT;
                    } else if operator(sc.ch_next) {
                        sc.forward(1);
                        style = if sc.ch == 58 { CAPITAL } else { OP };
                        while operator(sc.ch) {
                            sc.forward(1);
                        }
                        break;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            skip_hash(&mut sc, flags, 3);
            let token = sc.current(100, false);
            let mut new_mode = 0;
            if keyword(words, 0, &token) {
                style = KEYWORD;
            } else if style == CAPITAL {
                if hs.mode == 1 || hs.mode == 3 {
                    style = MODULE;
                    new_mode = 2;
                } else if hs.mode == 4 {
                    style = MODULE;
                }
            } else if hs.mode == 1
                && (token == b"qualified" || (flags & 8 != 0 && token == b"safe"))
            {
                style = KEYWORD;
                new_mode = 1;
            } else if hs.mode == 2 {
                if token == b"as" {
                    style = KEYWORD;
                    new_mode = 3;
                } else if token == b"hiding" {
                    style = KEYWORD;
                }
            } else if hs.mode == 6 && token == b"family" {
                style = KEYWORD;
            }
            if hs.mode == 5 && keyword(words, 1, &token) {
                style = KEYWORD;
                new_mode = 5;
            }
            sc.change_state(style);
            sc.set_state(DEFAULT);
            if token == b"import" && hs.mode != 5 {
                new_mode = 1;
            } else if token == b"module" {
                new_mode = 4;
            } else if token == b"foreign" {
                new_mode = 5;
            } else if token == b"type" || token == b"data" {
                new_mode = 6;
            }
            hs.mode = new_mode;
        } else if sc.state == COMMENTLINE {
            if sc.at_line_end {
                sc.set_state(if hs.pragma { PRAGMA } else { DEFAULT });
                sc.forward(1);
            } else if dashes && sc.ch != 45 && !hs.pragma {
                dashes = false;
                if operator(sc.ch) {
                    middle_op = true;
                    sc.change_state(OP);
                }
            } else {
                sc.forward(1);
            }
        } else if block(sc.state) {
            if sc.matches(b"{-") {
                sc.set_state(block_style(hs.nest));
                sc.forward(2);
                hs.nest = hs.nest.wrapping_add(1);
            } else if sc.matches(b"-}") {
                sc.forward(2);
                if hs.nest > 0 {
                    hs.nest -= 1;
                }
                sc.set_state(if hs.nest == 0 {
                    if hs.pragma { PRAGMA } else { DEFAULT }
                } else {
                    block_style(hs.nest - 1)
                });
            } else {
                sc.forward(1);
            }
        } else if sc.state == PRAGMA {
            if sc.matches(b"#-}") {
                hs.pragma = false;
                sc.forward(3);
                sc.set_state(DEFAULT);
            } else if sc.matches(b"--") {
                sc.set_state(COMMENTLINE);
                sc.forward(2);
                dashes = false;
            } else if sc.matches(b"{-") {
                sc.set_state(block_style(hs.nest));
                sc.forward(2);
                hs.nest = 1;
            } else {
                sc.forward(1);
            }
        } else if sc.state == DEFAULT {
            if digit(sc.ch, 10) {
                hs.mode = 0;
                sc.set_state(NUMBER);
                if sc.ch == 48 && member(sc.ch_next, b"Xx") {
                    sc.forward(2);
                    base = 16;
                    dot = false;
                } else if sc.ch == 48 && member(sc.ch_next, b"Oo") {
                    sc.forward(2);
                    base = 8;
                    dot = false;
                } else {
                    sc.forward(1);
                    base = 10;
                    dot = true;
                }
            } else if sc.matches(b"{-#") {
                hs.pragma = true;
                sc.set_state(PRAGMA);
                sc.forward(3);
            } else if sc.matches(b"--") {
                sc.set_state(COMMENTLINE);
                sc.forward(2);
                dashes = true;
            } else if sc.matches(b"{-") {
                sc.set_state(block_style(hs.nest));
                sc.forward(2);
                hs.nest = 1;
            } else if sc.ch == 34 {
                sc.set_state(STRING);
                sc.forward(1);
            } else if sc.ch == 39 {
                hs.mode = 0;
                sc.set_state(CHAR);
                sc.forward(1);
                if flags & 2 != 0 {
                    if sc.ch == 39 && start_word(sc.ch_next) {
                        sc.forward(1);
                        sc.change_state(IDENT);
                    } else if sc.ch_next != 39 {
                        if start_word(sc.ch) {
                            sc.change_state(IDENT);
                        } else if sc.ch == 58 {
                            middle_op = false;
                            sc.change_state(OP);
                        } else if member(sc.ch, b"[(") {
                            sc.change_state(OP);
                            sc.forward_set_state(DEFAULT);
                        }
                    }
                }
            } else if sc.ch == 63 {
                hs.mode = 0;
                middle_op = false;
                sc.set_state(OP);
                if flags & 4 != 0 && start_word(sc.ch_next) && !upper(sc.ch_next) {
                    sc.forward(1);
                    sc.change_state(IDENT);
                }
            } else if operator(sc.ch) {
                hs.mode = 0;
                sc.set_state(OP);
            } else if member(sc.ch, b",;()[]{}") {
                sc.set_state(OP);
                sc.forward_set_state(DEFAULT);
            } else if start_word(sc.ch) {
                sc.set_state(IDENT);
            } else {
                sc.forward(1);
            }
        } else {
            sc.forward(1);
        }
    }
    sc.complete();
}
fn indent(s: Source, line: isize) -> i32 {
    let mut pos = s.line_start(line);
    let end = s.line_start(line + 1) - 1;
    let mut ch = s.byte(pos, 0);
    let mut style = s.style(pos);
    let mut n = 0;
    while (ch == 32 || ch == 9 || block(style) || style == LIT_DELIM) && pos < end {
        if ch == 9 {
            n = (n / 8 + 1) * 8;
        } else {
            n += 1;
        }
        pos += 1;
        ch = s.byte(pos, 0);
        style = s.style(pos);
    }
    n += 0x400;
    if s.line_start(line) == s.length() as isize
        || member(ch as i32, b" \t\r\n")
        || comment(style)
        || style == PP
    {
        n | 0x1000
    } else {
        n
    }
}
fn contains_import(s: Source, line: isize, flags: u32) -> bool {
    if flags & 512 == 0 {
        return false;
    }
    let mut pos = s.line_start(line);
    let end = s.line_start(line + 1) - 1;
    let mut style = s.style(pos);
    while pos < end {
        let ch = s.byte(pos, 0);
        style = s.style(pos);
        if ch == 32 || ch == 9 || block(style) || style == LIT_DELIM {
            pos += 1;
        } else {
            break;
        }
    }
    style == KEYWORD && s.matches(pos, b"import")
}
fn indent_offset(s: Source, line: isize, offset: i32) -> i32 {
    let n = indent(s, line);
    let lev = n & 0xfff;
    if lev <= offset - 1 + 0x400 {
        n
    } else {
        (lev + offset) | (n & !0xfff)
    }
}
fn remove_offset(lev: i32, offset: i32) -> i32 {
    if lev <= offset - 1 + 0x400 {
        lev
    } else {
        lev - offset
    }
}
unsafe fn notex_haskell_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    flags: u32,
    first_line: *mut isize,
    first_indent: *mut i32,
) {
    if flags & 64 == 0 {
        return;
    }
    let s = Source(raw);
    let mut first = unsafe { *first_line };
    let mut offset = unsafe { *first_indent };
    let mut line = s.line(start as isize);
    if line <= first {
        first = -1;
        offset = 0;
    }
    let max_pos = (start + length) as isize;
    let max_line = s.line(if max_pos == s.length() as isize {
        max_pos
    } else {
        max_pos - 1
    });
    let doc_lines = s.line(s.length() as isize);
    let mut import = contains_import(s, line, flags);
    let mut current = indent_offset(s, line, offset);
    while line > 0 {
        line -= 1;
        import = contains_import(s, line, flags);
        current = indent_offset(s, line, offset);
        if current & 0x1000 == 0 {
            break;
        }
    }
    let mut level = current & 0xfff;
    if import {
        level = remove_offset(level, offset);
        if first == -1 {
            first = line;
            offset = 1 + level - 0x400;
        }
        if first != line {
            level += 1;
        }
    }
    current = level | (current & !0xfff);
    while line <= doc_lines && line <= max_line {
        let mut next_line = line + 1;
        import = false;
        let mut next = current;
        if next_line <= doc_lines {
            import = contains_import(s, next_line, flags);
            next = indent_offset(s, next_line, offset);
        }
        if next & 0x1000 != 0 {
            next = 0x1000 | level;
        }
        while next_line < doc_lines && next & 0x1000 != 0 {
            next_line += 1;
            import = contains_import(s, next_line, flags);
            next = indent_offset(s, next_line, offset);
        }
        let mut next_level = next & 0xfff;
        if import {
            next_level = remove_offset(next_level, offset);
            if first == -1 {
                first = next_line;
                offset = 1 + next_level - 0x400;
            }
            if first != next_line {
                next_level += 1;
            }
        }
        next = next_level | (next & !0xfff);
        let before = level.max(next_level);
        let mut skip = next_line - 1;
        let mut skip_level = next_level;
        while skip > line {
            let skip_indent = indent_offset(s, skip, offset);
            if flags & 256 != 0 {
                if skip_indent & 0xfff > next_level {
                    skip_level = before;
                }
                s.set_level(skip, skip_level | (skip_indent & 0x1000));
            } else {
                if skip_indent & 0xfff > next_level && skip_indent & 0x1000 == 0 {
                    skip_level = before;
                }
                s.set_level(skip, skip_level);
            }
            skip -= 1;
        }
        let mut lev = current;
        if current & 0x1000 == 0 && (current & 0xfff) < (next & 0xfff) {
            lev |= 0x2000;
        }
        s.set_level(line, if flags & 256 != 0 { lev } else { lev & !0x1000 });
        current = next;
        level = next_level;
        line = next_line;
    }
    unsafe {
        *first_line = first;
        *first_indent = offset;
    }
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

const SCLEX_HASKELL: i32 = 68;
const SCLEX_LITERATEHASKELL: i32 = 108;

const WORD_LISTS: &[&CStr] = &[
    c"Keywords",
    c"FFI",
    c"Reserved operators",
];

struct Options {
    magic_hash: bool,
    allow_quotes: bool,
    implicit_params: bool,
    highlight_safe: bool,
    cpp: bool,
    styling_within_preprocessor: bool,
    fold: bool,
    fold_comment: bool,
    fold_compact: bool,
    fold_imports: bool,
}

/// `HaskellFlags`.
fn haskell_flags(o: &Options) -> u32 {
    u32::from(o.magic_hash)
        | (u32::from(o.allow_quotes) << 1)
        | (u32::from(o.implicit_params) << 2)
        | (u32::from(o.highlight_safe) << 3)
        | (u32::from(o.cpp) << 4)
        | (u32::from(o.styling_within_preprocessor) << 5)
        | (u32::from(o.fold) << 6)
        | (u32::from(o.fold_comment) << 7)
        | (u32::from(o.fold_compact) << 8)
        | (u32::from(o.fold_imports) << 9)
}

/// Lexilla's `LexerHaskell`. The word lists are keywords, ffi and
/// reserved_operators.
struct LexerHaskell {
    literate: bool,
    first_import_line: Position,
    first_import_indent: i32,
    keywords: [WordList; 3],
    options: Options,
    option_set: OptionSet<Options>,
}

impl LexerHaskell {
    fn new(literate: bool) -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("lexer.haskell.allow.hash", |options: &mut Options| &mut options.magic_hash, "Set to 0 to disallow the '#' character at the end of identifiers and literals with the haskell lexer (GHC -XMagicHash extension)");
        option_set.define_bool("lexer.haskell.allow.quotes", |options: &mut Options| &mut options.allow_quotes, "Set to 0 to disable highlighting of Template Haskell name quotations and promoted constructors (GHC -XTemplateHaskell and -XDataKinds extensions)");
        option_set.define_bool("lexer.haskell.allow.questionmark", |options: &mut Options| &mut options.implicit_params, "Set to 1 to allow the '?' character at the start of identifiers with the haskell lexer (GHC & Hugs -XImplicitParams extension)");
        option_set.define_bool("lexer.haskell.import.safe", |options: &mut Options| &mut options.highlight_safe, "Set to 0 to disallow \"safe\" keyword in imports (GHC -XSafe, -XTrustworthy, -XUnsafe extensions)");
        option_set.define_bool("lexer.haskell.cpp", |options: &mut Options| &mut options.cpp, "Set to 0 to disable C-preprocessor highlighting (-XCPP extension)");
        option_set.define_bool("styling.within.preprocessor", |options: &mut Options| &mut options.styling_within_preprocessor, "For Haskell code, determines whether all preprocessor code is styled in the preprocessor style (0, the default) or only from the initial # to the end of the command word(1).");
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.comment", |options: &mut Options| &mut options.fold_comment, "");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_bool("fold.haskell.imports", |options: &mut Options| &mut options.fold_imports, "Set to 1 to enable folding of import declarations");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            literate,
            first_import_line: -1,
            first_import_indent: 0,
            keywords: std::array::from_fn(|_| WordList::default()),
            options: Options {
                magic_hash: true,
                allow_quotes: true,
                implicit_params: false,
                highlight_safe: true,
                cpp: true,
                styling_within_preprocessor: false,
                fold: false,
                fold_comment: false,
                fold_compact: false,
                fold_imports: false,
            },
            option_set,
        }
    }
}

impl Lexer for LexerHaskell {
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
        let Some(words) = usize::try_from(n).ok().and_then(|n| self.keywords.get_mut(n)) else {
            return -1;
        };
        let mut candidate = WordList::default();
        candidate.set(list, false);
        if *words != candidate {
            words.set(list, false);
            return 0;
        }
        -1
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let lists: [*const WordList; 3] = std::array::from_fn(|n| &self.keywords[n] as *const WordList);
        unsafe {
            notex_haskell_lex(
                Source::of(&mut source).0,
                lists.as_ptr().cast(),
                start,
                length as usize,
                init_style,
                haskell_flags(&self.options),
                self.literate,
            )
        }
    }
    fn fold(&mut self, start: usize, length: Position, _init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        unsafe {
            notex_haskell_fold(
                Source::of(&mut source).0,
                start,
                length as usize,
                haskell_flags(&self.options),
                &mut self.first_import_line,
                &mut self.first_import_indent,
            )
        }
    }
    fn get_name(&mut self) -> *const c_char {
        if self.literate { c"literatehaskell" } else { c"haskell" }.as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        if self.literate { SCLEX_LITERATEHASKELL } else { SCLEX_HASKELL }
    }
}

unsafe extern "C" fn factory_haskell() -> *mut c_void {
    into_raw(Box::new(LexerHaskell::new(false)))
}

unsafe extern "C" fn factory_literate_haskell() -> *mut c_void {
    into_raw(Box::new(LexerHaskell::new(true)))
}

pub static HASKELL_MODULE: LexerModule = LexerModule {
    language: SCLEX_HASKELL,
    name: c"haskell",
    create: Create::Factory(factory_haskell),
    word_list_descriptions: Some(WORD_LISTS),
};

pub static LITERATE_HASKELL_MODULE: LexerModule = LexerModule {
    language: SCLEX_LITERATEHASKELL,
    name: c"literatehaskell",
    create: Create::Factory(factory_literate_haskell),
    word_list_descriptions: Some(WORD_LISTS),
};
