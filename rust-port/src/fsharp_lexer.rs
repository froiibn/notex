//! F# lexical and folding state machine, ported from LexFSharp.cxx.
//! Original copyright Robert Di Pardo; see lexilla/License.txt.
use crate::lexlib::support;
use std::ffi::c_void;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const KEYWORD: i32 = 1;
const IDENT: i32 = 6;
const QUOT_IDENT: i32 = 7;
const COMMENT: i32 = 8;
const LINE_COMMENT: i32 = 9;
const PP: i32 = 10;
const LINENUM: i32 = 11;
const OP: i32 = 12;
const NUMBER: i32 = 13;
const CHARACTER: i32 = 14;
const STRING: i32 = 15;
const VERBATIM: i32 = 16;
const QUOTATION: i32 = 17;
const ATTRIBUTE: i32 = 18;
const FORMAT: i32 = 19;
fn member(ch: i32, s: &[u8]) -> bool {
    (0..128).contains(&ch) && s.contains(&(ch as u8))
}
fn operators(ch: i32) -> bool {
    member(ch, b"~^'-+*/%=@|&<>()[]{};,:!?")
}
fn formats(ch: i32) -> bool {
    member(ch, b".%aAbBcdeEfFgGiMoOstuxX0123456789")
}
fn format_flags(ch: i32) -> bool {
    member(ch, b".-+0 ")
}
fn digit(ch: i32, base: i32) -> bool {
    ch >= 48 && ch < 48 + base.min(10)
        || base > 10 && ((ch >= 65 && ch < 65 + base - 10) || (ch >= 97 && ch < 97 + base - 10))
}
fn word(ch: i32) -> bool {
    digit(ch, 10) || member(ch, b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_")
}
fn space(ch: i32) -> bool {
    member(ch, b" \t")
}
fn prefix(ch: i32) -> Option<i32> {
    match ch {
        98 => Some(2),
        111 => Some(8),
        120 => Some(16),
        _ => None,
    }
}
fn stream_start(sc: &Context) -> bool {
    sc.matches(b"(*") && sc.relative(2) != 41
}
fn string_end(sc: &Context, raw: &mut bool) -> bool {
    let result = match sc.state {
        STRING => {
            if *raw {
                sc.matches(b"\"\"\"") && sc.ch_prev != 36
            } else {
                let mut count = 0;
                while sc.relative(-count - 1) == 92 {
                    count += 1;
                }
                sc.ch == 34 && (sc.ch_prev != 92 || (sc.relative(-2) == 92 && count % 2 == 0))
            }
        }
        VERBATIM => {
            sc.ch == 34
                && sc.ch_next != 34
                && (sc.ch_prev != 34
                    || member(sc.relative(-2), b"@$")
                    || (sc.relative(-2) == 34 && !member(sc.relative(-3), b"@$")))
        }
        _ => false,
    };
    if *raw && result {
        *raw = false;
    }
    result
}
#[derive(Default)]
struct UnicodeChar {
    kind: i32,
    first: i32,
    second: i32,
    to_end: i32,
    invalid: bool,
}
impl UnicodeChar {
    fn new(ch: i32) -> Self {
        let mut v = Self::default();
        if (48..=50).contains(&ch) {
            v.kind = 1;
            v.first = ch;
            v.to_end = 2;
        } else {
            match ch {
                120 => {
                    v.kind = 2;
                    v.to_end = 2
                }
                117 => {
                    v.kind = 3;
                    v.to_end = 4
                }
                85 => {
                    v.kind = 4;
                    v.to_end = 8
                }
                _ => {}
            }
        }
        v
    }
    fn parse(&mut self, ch: i32) {
        self.invalid = false;
        match self.kind {
            1 => {
                let max = if self.first < 50 || self.second <= 52 {
                    57
                } else {
                    53
                };
                if digit(ch, 10) && self.second <= max && ch <= max {
                    self.second = ch;
                    self.to_end -= 1;
                } else {
                    self.invalid = true;
                }
            }
            2 | 3 => {
                if digit(ch, 16) {
                    self.to_end -= 1
                } else {
                    self.invalid = true
                }
            }
            4 => {
                if (self.to_end > 6 && ch == 48) || (self.to_end <= 6 && digit(ch, 16)) {
                    self.to_end -= 1
                } else {
                    self.invalid = true
                }
            }
            _ => {}
        }
    }
    fn at_end(&self) -> bool {
        self.invalid || self.kind == 0 || self.to_end < 0
    }
}
unsafe fn notex_fsharp_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(raw);
    let mut sc = Context::new(source, start, length, init);
    let mut line = source.line(start as isize);
    let mut cursor = 0usize;
    let mut uni = UnicodeChar::default();
    let mut base = 10;
    let mut resume = STRING;
    let prev = if line >= 1 {
        source.line_state(line - 1)
    } else {
        0
    };
    let mut nesting = prev & 255;
    let mut raw_string = prev & 0x10000 != 0;
    let mut interpolate = prev & 0x20000 != 0;
    let mut interpolated = false;
    while sc.more {
        let mut span = sc.current_pos.wrapping_sub(1);
        let mut state = -1;
        let mut advance = true;
        match sc.state & 255 {
            DEFAULT => {
                cursor = sc.current_pos;
                if sc.at_line_start
                    && (sc.matches_ignore_case(b"#line")
                        || (sc.ch == 35 && (digit(sc.ch_next, 10) || digit(sc.relative(2), 10))))
                {
                    state = LINENUM;
                } else if sc.at_line_start && sc.ch == 35 && word(sc.ch_next) {
                    state = PP;
                } else if sc.matches(b"//") || sc.matches(b"#!") {
                    state = LINE_COMMENT;
                    sc.forward(1);
                    sc.override_current(32);
                } else if stream_start(&sc) {
                    state = COMMENT;
                    sc.forward(1);
                    sc.override_current(32);
                } else if sc.matches(b"[<") {
                    state = ATTRIBUTE;
                    sc.forward(1);
                } else if sc.matches(b"<@") {
                    state = QUOTATION;
                    sc.forward(1);
                } else if sc.ch == 39 && sc.ch_prev != 58 && sc.relative(-2) != 58 {
                    state = CHARACTER;
                } else if sc.ch == 34
                    || (sc.ch_next == 34 && member(sc.ch, b"@$"))
                    || (source.byte(sc.current_pos as isize + 2, 34) != 0
                        && (sc.matches(b"@$") || sc.matches(b"$@")))
                {
                    let verbatim = sc.ch == 64 || sc.matches(b"$@");
                    interpolate = sc.ch == 36 || sc.matches(b"@$");
                    raw_string = sc.matches(b"$\"\"\"")
                        || sc.matches(b"\"\"\"")
                        || sc.matches(b"@$\"\"\"")
                        || sc.matches(b"$@\"\"\"");
                    state = if verbatim { VERBATIM } else { STRING };
                } else if digit(sc.ch, base) || (member(sc.ch, b"+-") && digit(sc.ch_next, 10)) {
                    state = NUMBER;
                } else if operators(sc.ch)
                    && !(sc.ch == 33 && word(sc.ch_prev))
                    && !(sc.ch == 46
                        && (sc.ch_prev == 34 || word(sc.ch_prev))
                        && (word(sc.ch_next) || sc.ch_next == 91))
                {
                    state = OP;
                } else if sc.matches(b"``") {
                    sc.forward(1);
                    state = QUOT_IDENT;
                } else if word(sc.ch) {
                    state = IDENT;
                } else {
                    state = DEFAULT;
                }
            }
            LINENUM | PP => {
                if sc.current_pos as isize == sc.line_end {
                    state = DEFAULT;
                }
            }
            LINE_COMMENT => {
                if sc.at_line_start {
                    state = DEFAULT;
                    advance = false;
                }
            }
            COMMENT => {
                if stream_start(&sc) {
                    sc.forward(1);
                    sc.override_current(32);
                    nesting += 1;
                } else if sc.ch == 41 && sc.ch_prev == 42 {
                    if nesting > 0 {
                        nesting -= 1;
                    } else {
                        state = DEFAULT;
                        span = span.wrapping_add(1);
                    }
                }
            }
            ATTRIBUTE | QUOTATION => {
                if (sc.ch == 93 && sc.ch_prev == 62) || (sc.ch == 62 && sc.ch_prev == 64) {
                    state = DEFAULT;
                    span = span.wrapping_add(1);
                }
            }
            CHARACTER => {
                if sc.ch_prev == 92 && sc.relative(-2) != 92 {
                    uni = UnicodeChar::new(sc.ch);
                } else if sc.ch == 39
                    && ((sc.ch_prev == 32 && sc.relative(-2) == 39)
                        || sc.ch_prev != 92
                        || sc.relative(-2) == 92)
                {
                    if sc.matches(b"'B") {
                        sc.forward(1);
                        span = span.wrapping_add(1);
                    }
                    if !sc.at_line_end {
                        span = span.wrapping_add(1);
                    } else {
                        sc.change_state(IDENT);
                    }
                    state = DEFAULT;
                } else {
                    uni.parse(sc.ch);
                    if uni.at_end() && sc.current_pos.wrapping_sub(cursor) >= 2 {
                        sc.change_state(IDENT);
                        advance = false;
                    }
                }
            }
            STRING | VERBATIM => {
                if string_end(&sc, &mut raw_string) {
                    for offset in -(sc.current_pos.wrapping_sub(cursor) as isize)..0 {
                        if sc.relative(offset) == 34 {
                            if sc.matches(b"\"B") {
                                sc.forward(1);
                                span = span.wrapping_add(1);
                            }
                            if !sc.at_line_end {
                                span = span.wrapping_add(1);
                            } else {
                                sc.change_state(IDENT);
                            }
                            state = DEFAULT;
                            interpolate = false;
                            break;
                        }
                    }
                } else if sc.ch == 37
                    && !sc.matches(b"%  ")
                    && !sc.matches(b"% \"")
                    && (formats(sc.ch_next) || format_flags(sc.ch_next))
                {
                    if interpolate && sc.ch_next != 37 {
                        let mut offset = 2;
                        while offset < (length as isize)
                            && !member(
                                source.byte(sc.current_pos as isize + offset, 10) as i32,
                                b"\r\n",
                            )
                        {
                            if sc.relative(offset) == 123 {
                                if formats(sc.relative(offset - 1)) {
                                    state = FORMAT;
                                }
                                break;
                            }
                            offset += 1;
                        }
                    } else {
                        state = FORMAT;
                    }
                } else if interpolated {
                    if (sc.ch == 44 && (member(sc.ch_next, b"+-") || digit(sc.ch_next, 10)))
                        || (sc.ch == 58 && member(sc.ch_next, b"cCdDeEfFgGnNpPxX")) {
                        state = FORMAT;
                    } else if sc.ch != 44 && sc.ch != 58 && sc.ch_next == 125 {
                        interpolated = false;
                        sc.forward(1);
                    }
                } else if interpolate && sc.ch == 123 {
                    interpolated = true;
                }
            }
            QUOT_IDENT => {
                if sc.ch == 96 && sc.ch_prev == 96 {
                    span = span.wrapping_add(1);
                    state = DEFAULT;
                }
            }
            IDENT => {
                if !(word(sc.ch) || member(sc.ch, b"'!")) {
                    let n = sc.current_pos.wrapping_sub(cursor);
                    if n < 64 {
                        let token = source.range(cursor, sc.current_pos, n + 1, false);
                        if !token.contains(&95) {
                            for slot in 0..5 {
                                if keyword(words, slot, &token) {
                                    sc.change_state(slot as i32 + 1);
                                    break;
                                }
                            }
                        } else if [
                            b"__LINE__".as_slice(),
                            b"__SOURCE_DIRECTORY__",
                            b"__SOURCE_FILE__",
                        ]
                        .contains(&token.as_slice())
                        {
                            sc.change_state(KEYWORD);
                        }
                    }
                    state = DEFAULT;
                    advance = false;
                }
            }
            OP => {
                if (sc.ch == 41 && sc.ch_prev == 40) || (sc.ch == 93 && sc.ch_prev == 91) {
                    sc.change_state(KEYWORD);
                    span = span.wrapping_add(1);
                } else {
                    advance = false;
                }
                state = DEFAULT;
            }
            NUMBER => {
                if (operators(sc.ch_prev) || space(sc.ch_prev)) && sc.ch == 48 {
                    if let Some(p) = prefix(sc.ch_next) {
                        base = p;
                        sc.forward(2);
                    }
                } else if (operators(sc.relative(-2)) || space(sc.relative(-2))) && sc.ch_prev == 48
                    && let Some(p) = prefix(sc.ch) {
                        base = p;
                        sc.forward(1);
                    }
                let number = digit(sc.ch, base)
                    || (digit(sc.ch_prev, base) && member(sc.ch, b"_uU"))
                    || (digit(sc.relative(-2), base) && member(sc.ch, b"fFIlLmMnsy"));
                let float = if number {
                    false
                } else if sc.matches_ignore_case(b"e+") || sc.matches_ignore_case(b"e-") {
                    sc.forward(1);
                    true
                } else {
                    (sc.ch_prev == 46 && digit(sc.ch, 10))
                        || (digit(sc.ch_prev, 10) && (sc.ch == 46 || member(sc.ch, b"fFIlLmMnsy")))
                };
                state = if number || float {
                    NUMBER
                } else if operators(sc.ch) {
                    OP
                } else {
                    DEFAULT
                };
                if state != NUMBER {
                    base = 10;
                }
            }
            FORMAT
                if !(interpolated && digit(sc.ch_next, 10))
                    && (!formats(sc.ch_next)
                        || !(format_flags(sc.ch) || digit(sc.ch, 10))
                        || (format_flags(sc.ch) && sc.ch == sc.ch_next))
                => {
                    span = span.wrapping_add(1);
                    state = resume;
                }
            _ => {}
        }
        if sc.current_pos as isize == sc.line_end {
            let mut ls = if sc.state == COMMENT { nesting } else { 0 };
            if sc.state == STRING || sc.state == VERBATIM {
                ls |= sc.state << 8;
            }
            if raw_string {
                ls |= 0x10000;
            }
            if interpolate {
                ls |= 0x20000;
            }
            source.set_line_state(line, ls);
            line += 1;
            advance = true;
        }
        if state >= 0 {
            if state == FORMAT {
                resume = sc.state;
            }
            source.colour_to(span as isize, sc.state);
            sc.change_state(state);
        }
        if advance {
            sc.forward(1);
        }
    }
    sc.complete();
}
fn line_contains(s: Source, word: &[u8], start: isize, style: i32) -> bool {
    for pos in start..s.line_start(s.line(start) + 1) - 1 {
        if s.matches(pos, word) {
            return style <= 0 || s.style(pos) == style;
        }
    }
    false
}
fn fold_group(s: Source, next: &mut i32, line: isize, word: &[u8], style: i32) {
    let follows = line > 0 && line_contains(s, word, s.line_start(line - 1), style);
    let followed = line_contains(s, word, s.line_start(line + 1), style);
    if followed && !follows {
        *next += 1;
    } else if !followed && follows && *next > 0x400 {
        *next -= 1;
    }
}
unsafe fn notex_fsharp_fold(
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
    let end = start + length;
    let mut line = s.line(pos);
    if line > 0 {
        line -= 1;
        pos = s.line_start(line);
        init = if pos > 0 { s.style(pos - 1) } else { 0 };
    }
    let mut line_start_next = s.line_start(line + 1);
    let mut style = init;
    let mut style_next = s.style(pos);
    let mut ch_next = s.byte(pos, 0);
    let mut level = s.level(line) & 0xfff;
    let mut next = level;
    let mut visible = 0;
    for i in pos..end as isize {
        let eol = i == line_start_next - 1;
        let emit = eol || i == end as isize - 1;
        let prev = style;
        let ch = ch_next as i8 as i32;
        let in_line = prev == LINE_COMMENT;
        style = style_next;
        style_next = s.style(i + 1);
        ch_next = s.byte(i + 1, 32);
        if flags & 4 != 0 {
            if flags & 16 != 0 && in_line && eol {
                fold_group(s, &mut next, line, b"//", LINE_COMMENT);
            }
            if flags & 8 != 0 && style == COMMENT && !in_line {
                if prev != COMMENT
                    || (s.matches(i, b"(*") && !line_contains(s, b"*)", i + 2, COMMENT))
                {
                    next += 1;
                } else if (style_next != COMMENT
                    || (s.matches(i, b"*)")
                        && !line_contains(s, b"(*", s.line_start(line), COMMENT)
                        && s.line_state(line - 1) > 0))
                    && !eol
                {
                    next -= 1;
                }
            }
        }
        if flags & 64 != 0 && eol {
            let ls = (s.line_state(if line > 0 { line - 1 } else { line }) >> 8) & 255;
            let quoted = ls == STRING || ls == VERBATIM;
            let string = style == STRING || style == VERBATIM;
            if string && (!quoted || line == 0) {
                next += 1;
            } else if !string && quoted {
                next -= 1;
            }
        }
        if flags & 32 != 0 && style == PP {
            if s.matches(i, b"#if") {
                next += 1;
            } else if s.matches(i, b"#endif") {
                next -= 1;
            }
        }
        if flags & 128 != 0 && s.matches(i, b"open ") && style_next == KEYWORD {
            fold_group(s, &mut next, line, b"open ", KEYWORD);
        }
        if emit {
            let mut lev = level | (next << 16);
            if visible == 0 && flags & 2 != 0 {
                lev |= 0x1000;
            }
            if level < next && visible > 0 {
                lev |= 0x2000;
            }
            if lev != s.level(line) {
                s.set_level(line, lev);
            }
            visible = 0;
            line += 1;
            line_start_next = s.line_start(line + 1);
            level = next;
        }
        if !(ch == 32 || (9..=13).contains(&ch)) {
            visible += 1;
        }
    }
    s.set_level(line, level | (s.level(line) & !0xfff));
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

const SCLEX_FSHARP: i32 = 132;
const WORDLIST_SIZE: usize = 5;

const WORD_LISTS: &[&CStr] = &[
    c"standard language keywords",
    c"core functions, including those in the FSharp.Collections namespace",
    c"built-in types, core namespaces, modules",
    c"optional",
    c"optional",
];

struct Options {
    fold: bool,
    fold_compact: bool,
    fold_comment: bool,
    fold_comment_stream: bool,
    fold_comment_multi_line: bool,
    fold_preprocessor: bool,
    fold_quotes: bool,
    fold_imports: bool,
}

/// Lexilla's `LexerFSharp`.
struct LexerFSharp {
    keywords: [WordList; WORDLIST_SIZE],
    options: Options,
    option_set: OptionSet<Options>,
}

impl LexerFSharp {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_bool("fold.comment", |options: &mut Options| &mut options.fold_comment, "Setting this option to 0 disables comment folding in F# files.");
        option_set.define_bool("fold.fsharp.comment.stream", |options: &mut Options| &mut options.fold_comment_stream, "Setting this option to 0 disables folding of ML-style comments in F# files when fold.comment=1.");
        option_set.define_bool("fold.fsharp.comment.multiline", |options: &mut Options| &mut options.fold_comment_multi_line, "Setting this option to 0 disables folding of grouped line comments in F# files when fold.comment=1.");
        option_set.define_bool("fold.fsharp.preprocessor", |options: &mut Options| &mut options.fold_preprocessor, "Setting this option to 1 enables folding of F# compiler directives.");
        option_set.define_bool("fold.fsharp.quotes", |options: &mut Options| &mut options.fold_quotes, "Setting this option to 1 enables folding of multi-line strings in F# files.");
        option_set.define_bool("fold.fsharp.imports", |options: &mut Options| &mut options.fold_imports, "Setting this option to 0 disables folding of F# import declarations.");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: std::array::from_fn(|_| WordList::default()),
            options: Options {
                fold: true,
                fold_compact: true,
                fold_comment: true,
                fold_comment_stream: true,
                fold_comment_multi_line: true,
                fold_preprocessor: false,
                fold_quotes: false,
                fold_imports: true,
            },
            option_set,
        }
    }
}

impl Lexer for LexerFSharp {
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
        let lists: [*const WordList; WORDLIST_SIZE] = std::array::from_fn(|n| &self.keywords[n] as *const WordList);
        unsafe {
            notex_fsharp_lex(
                support::Source::of(&mut source).0,
                lists.as_ptr().cast(),
                start,
                length as usize,
                init_style,
            )
        }
    }
    fn fold(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let options = &self.options;
        let flags = u32::from(options.fold)
            | (u32::from(options.fold_compact) << 1)
            | (u32::from(options.fold_comment) << 2)
            | (u32::from(options.fold_comment_stream) << 3)
            | (u32::from(options.fold_comment_multi_line) << 4)
            | (u32::from(options.fold_preprocessor) << 5)
            | (u32::from(options.fold_quotes) << 6)
            | (u32::from(options.fold_imports) << 7);
        unsafe {
            notex_fsharp_fold(support::Source::of(&mut source).0, start, length as usize, init_style, flags)
        }
    }
    fn get_name(&mut self) -> *const c_char {
        c"fsharp".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_FSHARP
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerFSharp::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_FSHARP,
    name: c"fsharp",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
