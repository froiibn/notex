//! Diagnostic and ANSI sequence recognition ported from Lexilla's LexErrorList.
use std::ffi::c_void;
use crate::lexlib::support;
use support::Source;

fn find(text: &[u8], token: &[u8]) -> Option<usize> {
    text.windows(token.len()).position(|part| part == token)
}
fn contains(text: &[u8], token: &[u8]) -> bool {
    find(text, token).is_some()
}
fn ordered(text: &[u8], a: &[u8], b: &[u8]) -> bool {
    find(text, a).is_some_and(|i| contains(&text[i + a.len()..], b))
}
fn gcc_excerpt(mut text: &[u8]) -> bool {
    while !text.is_empty() {
        if text.len() >= 3 && text[0] == b' ' && text[1] == b'|' && matches!(text[2], b' ' | b'+') {
            return true;
        }
        if !matches!(text[0], b' ' | b'+') && !text[0].is_ascii_digit() {
            return false;
        }
        text = &text[1..];
    }
    true
}
fn bash(text: &[u8]) -> bool {
    let Some(i) = find(text, b": line ") else {
        return false;
    };
    let rest = &text[i + 7..];
    let count = rest.iter().take_while(|ch| ch.is_ascii_digit()).count();
    count > 0 && rest.get(count) == Some(&b':')
}
fn recognise(text: &[u8], value: &mut isize) -> i32 {
    if text.is_empty() {
        return 0;
    }
    match text[0] {
        b'>' => return 4,
        b'<' => return 12,
        b'!' => return 10,
        b'+' => return if text.starts_with(b"+++ ") { 13 } else { 11 },
        b'-' => return if text.starts_with(b"--- ") { 13 } else { 12 },
        _ => {}
    }
    if text.starts_with(b"cf90-") {
        return 18;
    }
    if text.starts_with(b"fortcom:") {
        return 17;
    }
    if contains(text, b"File \"") && contains(text, b", line ") {
        return 1;
    }
    if contains(text, b" in ") && contains(text, b" on line ") {
        return 14;
    }
    if (text.starts_with(b"Error ") || text.starts_with(b"Warning "))
        && ordered(text, b" at (", b") : ")
    {
        return 16;
    }
    if text.starts_with(b"Error ") || text.starts_with(b"Warning ") {
        return 5;
    }
    if contains(text, b"at line ") && contains(text, b"file ") {
        return 8;
    }
    if ordered(text, b" at ", b" line ") {
        return 6;
    }
    if text.starts_with(b"   at ") && contains(text, b":line ") {
        return 7;
    }
    if text.starts_with(b"Line ") && contains(text, b", file ") {
        return 15;
    }
    if text.starts_with(b"line ") && contains(text, b" column ") {
        return 19;
    }
    if text.starts_with(b"\tat ") && contains(text, b"(") && contains(text, b".java:") {
        return 20;
    }
    if text.starts_with(b"In file included from ") || text.starts_with(b"                 from ") {
        return 22;
    }
    if text.starts_with(b"NMAKE : fatal error")
        || contains(text, b"warning LNK")
        || contains(text, b"error LNK")
    {
        return 3;
    }
    if bash(text) {
        return 26;
    }
    if gcc_excerpt(text) {
        return 25;
    }
    let initial_tab = text[0] == b'\t';
    let mut colon_part = false;
    let mut ctags = !initial_tab;
    // States follow the original recognizer, including its delayed acceptance.
    let mut state = 0;
    for (i, &ch) in text.iter().enumerate() {
        let next = text.get(i + 1).copied().unwrap_or(b' ');
        match state {
            0 => {
                if ch == b':' {
                    if !matches!(next, b'\\' | b'/' | b' ') {
                        state = 1;
                    } else if next == b' ' {
                        colon_part = true;
                    }
                } else if ch == b'(' && (b'1'..=b'9').contains(&next) && !initial_tab {
                    state = 5;
                } else if ch == b'\t' && ctags {
                    state = 11;
                } else if ch == b' ' {
                    ctags = false;
                }
            }
            1 => {
                state = if ch == b'-' || ch.is_ascii_digit() {
                    2
                } else {
                    16
                }
            }
            2 => {
                if ch == b':' {
                    state = 3;
                    *value = (i + 1) as isize;
                } else if !ch.is_ascii_digit() {
                    state = 16;
                }
            }
            3 => {
                if !ch.is_ascii_digit() {
                    state = 4;
                    if ch == b':' {
                        *value = (i + 1) as isize;
                    }
                    break;
                }
            }
            5 => state = if ch.is_ascii_digit() { 6 } else { 16 },
            6 => {
                if ch == b',' {
                    state = 9;
                } else if ch == b')' {
                    state = 7;
                } else if ch != b' ' && !ch.is_ascii_digit() {
                    state = 16;
                }
            }
            7 => {
                if ch == b' ' && next == b':' {
                    state = 8;
                } else if (ch == b':' && next == b' ') || ch == b' ' {
                    let rest = &text[(i + if ch == b' ' { 1 } else { 2 }).min(text.len())..];
                    let end = rest
                        .iter()
                        .take_while(|ch| ch.is_ascii_alphabetic())
                        .count();
                    state = if [
                        b"error".as_slice(),
                        b"warning",
                        b"fatal",
                        b"catastrophic",
                        b"note",
                        b"remark",
                    ]
                    .iter()
                    .any(|word| rest[..end].eq_ignore_ascii_case(word))
                    {
                        8
                    } else {
                        16
                    };
                } else {
                    state = 16;
                }
            }
            9 => {
                if ch == b')' {
                    state = 10;
                    break;
                } else if ch != b' ' && !ch.is_ascii_digit() {
                    state = 16;
                }
            }
            11 => {
                if ch == b'\t' {
                    state = 12;
                }
            }
            12 => {
                if text[i - 1] == b'\t' && ((ch == b'/' && next == b'^') || ch.is_ascii_digit()) {
                    state = 15;
                    break;
                } else if ch == b'/' && next == b'^' {
                    state = 13;
                }
            }
            13
                if ch == b'$' && next == b'/' => {
                    state = 14;
                    break;
                }
            _ => {}
        }
    }
    match state {
        4 => {
            if colon_part {
                8
            } else {
                2
            }
        }
        8 | 10 => 3,
        14 | 15 => 9,
        _ => {
            if colon_part && contains(text, b": warning C") {
                3
            } else {
                0
            }
        }
    }
}
fn sequence_end(ch: u8) -> bool {
    ch == 0 || (b'@'..=b'~').contains(&ch)
}
fn sequence_style(text: &[u8]) -> i32 {
    let (mut bold, mut style, mut i) = (false, 0, 0);
    while i < text.len() && !sequence_end(text[i]) {
        if text[i].is_ascii_digit() {
            let mut base = (text[i] - b'0') as i32;
            if text.get(i + 1).is_some_and(u8::is_ascii_digit) {
                i += 1;
                base = base * 10 + (text[i] - b'0') as i32;
            }
            match base {
                0 => {
                    style = 0;
                    bold = false;
                }
                1 => {
                    bold = true;
                    if style == 0 {
                        style = 40;
                    }
                }
                30..=37 => style = base + 10,
                90..=97 => style = base - 42,
                _ => {}
            }
        }
        i += 1;
    }
    if bold && (40..=47).contains(&style) {
        style += 8;
    }
    style
}
fn colour(source: Source, text: &[u8], end: usize, separate: bool, escapes: bool) {
    let mut value = -1;
    let style = recognise(text, &mut value);
    if escapes && contains(text, b"\x1b[") {
        let start = end as isize - text.len() as isize;
        let mut portion = 0;
        let mut portion_style = style;
        while let Some(offset) = find(
            &text[portion
                ..text
                    .iter()
                    .position(|&ch| ch == 0)
                    .unwrap_or(text.len())
                    .max(portion)],
            b"\x1b[",
        ) {
            let seq = portion + offset;
            if seq > portion {
                source.colour_to(start + seq as isize, portion_style);
            }
            let mut finish = seq + 2;
            while finish < text.len() && !sequence_end(text[finish]) {
                finish += 1;
            }
            let ch = text.get(finish).copied().unwrap_or(0);
            let end_sequence = start + finish as isize + 1;
            match ch {
                0 => {
                    source.colour_to(end as isize, 24);
                    return;
                }
                b'm' => {
                    source.colour_to(end_sequence, 23);
                    portion_style = sequence_style(&text[seq + 2..]);
                }
                b'K' => source.colour_to(end_sequence, 23),
                _ => {
                    source.colour_to(end_sequence, 24);
                    portion_style = style;
                }
            }
            portion = finish + 1;
        }
        source.colour_to(end as isize, portion_style);
    } else if separate && value >= 0 {
        source.colour_to(end as isize - text.len() as isize + value, style);
        source.colour_to(end as isize, 21);
    } else {
        source.colour_to(end as isize, style);
    }
}
unsafe fn notex_errorlist_lex(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    separate: bool,
    escapes: bool,
) {
    let source = Source(accessor);
    source.start_at(start);
    source.start_segment(start);
    let mut buffer = Vec::new();
    for i in start..start + length {
        let ch = source.byte(i as isize, b'\0');
        buffer.push(ch);
        if ch == b'\n' || (ch == b'\r' && source.byte(i as isize + 1, b'\0') != b'\n') {
            colour(source, &buffer, i, separate, escapes);
            buffer.clear();
        }
    }
    if !buffer.is_empty() {
        colour(source, &buffer, start + length - 1, separate, escapes);
    }
    source.flush();
}

// Lexilla's `LexerErrorList` (options and metadata), formerly the generated
// native adapter.
use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule, valid_range},
    option_set::OptionSet,
};
use std::ffi::c_char;

#[derive(Default)]
struct OptionsErrorList {
    value_separate: bool,
    escape_sequences: bool,
}

fn option_set() -> OptionSet<OptionsErrorList> {
    let mut set = OptionSet::<OptionsErrorList>::new();
    set.define_bool("lexer.errorlist.value.separate", |options| &mut options.value_separate,
        concat!(
            "For lines in the output pane that are matches from Find in Files or GCC-style",
            "diagnostics, style the path and line number separately from the rest of the",
            "line with style 21 used for the rest of the line.",
            "This allows matched text to be more easily distinguished from its location."
        ));
    set.define_bool("lexer.errorlist.escape.sequences", |options| &mut options.escape_sequences,
        "Set to 1 to interpret escape sequences.");
    set
}

static CLASSES: &[LexicalClass] = &[
    LexicalClass { value: 0, name: c"SCE_ERR_DEFAULT", tags: c"diagnostic", description: c"Text" },
    LexicalClass { value: 1, name: c"SCE_ERR_PYTHON", tags: c"diagnostic", description: c"Python Error" },
    LexicalClass { value: 2, name: c"SCE_ERR_GCC", tags: c"diagnostic", description: c"GCC Error" },
    LexicalClass { value: 3, name: c"SCE_ERR_MS", tags: c"diagnostic", description: c"Microsoft Error" },
    LexicalClass { value: 4, name: c"SCE_ERR_CMD", tags: c"default", description: c"Command or return status" },
    LexicalClass { value: 5, name: c"SCE_ERR_BORLAND", tags: c"diagnostic", description: c"Borland error and warning messages" },
    LexicalClass { value: 6, name: c"SCE_ERR_PERL", tags: c"diagnostic", description: c"Perl error and warning messages" },
    LexicalClass { value: 7, name: c"SCE_ERR_NET", tags: c"diagnostic", description: c".NET tracebacks" },
    LexicalClass { value: 8, name: c"SCE_ERR_LUA", tags: c"diagnostic", description: c"Lua error and warning messages" },
    LexicalClass { value: 9, name: c"SCE_ERR_CTAG", tags: c"diagnostic", description: c"ctags" },
    LexicalClass { value: 10, name: c"SCE_ERR_DIFF_CHANGED", tags: c"default", description: c"Diff changed !" },
    LexicalClass { value: 11, name: c"SCE_ERR_DIFF_ADDITION", tags: c"default", description: c"Diff addition +" },
    LexicalClass { value: 12, name: c"SCE_ERR_DIFF_DELETION", tags: c"default", description: c"Diff deletion -" },
    LexicalClass { value: 13, name: c"SCE_ERR_DIFF_MESSAGE", tags: c"default", description: c"Diff message ---" },
    LexicalClass { value: 14, name: c"SCE_ERR_PHP", tags: c"diagnostic", description: c"PHP error" },
    LexicalClass { value: 15, name: c"SCE_ERR_ELF", tags: c"diagnostic", description: c"Essential Lahey Fortran 90 error" },
    LexicalClass { value: 16, name: c"SCE_ERR_IFC", tags: c"diagnostic", description: c"Intel Fortran Compiler error" },
    LexicalClass { value: 17, name: c"SCE_ERR_IFORT", tags: c"diagnostic", description: c"Intel Fortran Compiler v8.0 error/warning" },
    LexicalClass { value: 18, name: c"SCE_ERR_ABSF", tags: c"diagnostic", description: c"Absoft Pro Fortran 90/95 v8.2 error or warning" },
    LexicalClass { value: 19, name: c"SCE_ERR_TIDY", tags: c"diagnostic", description: c"HTML Tidy" },
    LexicalClass { value: 20, name: c"SCE_ERR_JAVA_STACK", tags: c"diagnostic", description: c"Java runtime stack trace" },
    LexicalClass { value: 21, name: c"SCE_ERR_VALUE", tags: c"default", description: c"Text matched with find in files and message part of GCC errors" },
    LexicalClass { value: 22, name: c"SCE_ERR_GCC_INCLUDED_FROM", tags: c"diagnostic", description: c"GCC showing include path to following error" },
    LexicalClass { value: 23, name: c"SCE_ERR_ESCSEQ", tags: c"escapesequence", description: c"Escape sequence" },
    LexicalClass { value: 24, name: c"SCE_ERR_ESCSEQ_UNKNOWN", tags: c"escapesequence", description: c"Escape sequence unknown" },
    LexicalClass { value: 25, name: c"SCE_ERR_GCC_EXCERPT", tags: c"diagnostic", description: c"GCC showing excerpt of code with pointer" },
    LexicalClass { value: 26, name: c"SCE_ERR_BASH", tags: c"diagnostic", description: c"Bash diagnostic" },
    LexicalClass { value: 27, name: c"", tags: c"unused", description: c"" },
    LexicalClass { value: 28, name: c"", tags: c"unused", description: c"" },
    LexicalClass { value: 29, name: c"", tags: c"unused", description: c"" },
    LexicalClass { value: 30, name: c"", tags: c"unused", description: c"" },
    LexicalClass { value: 31, name: c"", tags: c"unused", description: c"" },
    LexicalClass { value: 32, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 33, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 34, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 35, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 36, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 37, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 38, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 39, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 40, name: c"SCE_ERR_ES_BLACK", tags: c"default", description: c"Black" },
    LexicalClass { value: 41, name: c"SCE_ERR_ES_RED", tags: c"default", description: c"Red" },
    LexicalClass { value: 42, name: c"SCE_ERR_ES_GREEN", tags: c"default", description: c"Green" },
    LexicalClass { value: 43, name: c"SCE_ERR_ES_BROWN", tags: c"default", description: c"Brown" },
    LexicalClass { value: 44, name: c"SCE_ERR_ES_BLUE", tags: c"default", description: c"Blue" },
    LexicalClass { value: 45, name: c"SCE_ERR_ES_MAGENTA", tags: c"default", description: c"Magenta" },
    LexicalClass { value: 46, name: c"SCE_ERR_ES_CYAN", tags: c"default", description: c"Cyan" },
    LexicalClass { value: 47, name: c"SCE_ERR_ES_GRAY", tags: c"default", description: c"Gray" },
    LexicalClass { value: 48, name: c"SCE_ERR_ES_DARK_GRAY", tags: c"default", description: c"Dark Gray" },
    LexicalClass { value: 49, name: c"SCE_ERR_ES_BRIGHT_RED", tags: c"default", description: c"Bright Red" },
    LexicalClass { value: 50, name: c"SCE_ERR_ES_BRIGHT_GREEN", tags: c"default", description: c"Bright Green" },
    LexicalClass { value: 51, name: c"SCE_ERR_ES_YELLOW", tags: c"default", description: c"Yellow" },
    LexicalClass { value: 52, name: c"SCE_ERR_ES_BRIGHT_BLUE", tags: c"default", description: c"Bright Blue" },
    LexicalClass { value: 53, name: c"SCE_ERR_ES_BRIGHT_MAGENTA", tags: c"default", description: c"Bright Magenta" },
    LexicalClass { value: 54, name: c"SCE_ERR_ES_BRIGHT_CYAN", tags: c"default", description: c"Bright Cyan" },
    LexicalClass { value: 55, name: c"SCE_ERR_ES_WHITE", tags: c"default", description: c"White" },
];

struct LexerErrorList {
    options: OptionsErrorList,
    option_set: OptionSet<OptionsErrorList>,
}

impl Lexer for LexerErrorList {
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
    fn lex(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if valid_range(start, length, accessor.length()) {
            unsafe { notex_errorlist_lex(support::Source::of(&mut accessor).0, start, length as usize, self.options.value_separate, self.options.escape_sequences) }
        }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"errorlist".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        10 // SCLEX_ERRORLIST
    }
}

unsafe extern "C" fn factory() -> *mut std::ffi::c_void {
    into_raw(Box::new(LexerErrorList { options: OptionsErrorList::default(), option_set: option_set() }))
}

pub static MODULE: LexerModule = LexerModule {
    language: 10, // SCLEX_ERRORLIST
    name: c"errorlist",
    create: Create::Factory(factory),
    word_list_descriptions: Some(&[]),
};
