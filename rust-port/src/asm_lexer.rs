//! MASM/NASM and GNU assembler scanner and folding ported from Lexilla.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const STRING: i32 = 3;
const OP: i32 = 4;
const IDENT: i32 = 5;
const DIRECTIVE: i32 = 9;
const CHARACTER: i32 = 12;
const EOL: i32 = 13;
const COMMENT_DIRECTIVE: i32 = 15;
const BACKQUOTE: i32 = 16;
fn alnum(ch: i32) -> bool {
    (0..128).contains(&ch) && (ch as u8).is_ascii_alphanumeric()
}
fn word(ch: i32) -> bool {
    alnum(ch) || matches!(ch, 46 | 95 | 63)
}
fn start_word(ch: i32) -> bool {
    alnum(ch) || matches!(ch, 95 | 46 | 37 | 64 | 36 | 63)
}
fn op(ch: i32) -> bool {
    (0..128).contains(&ch) && !alnum(ch) && b"*/-+()=^[]<&>,|~%:".contains(&(ch as u8))
}
fn space(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}
unsafe fn notex_asm_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    mut init: i32,
    comment: i32,
    delimiter: i32,
) {
    if init == EOL {
        init = DEFAULT;
    }
    let mut sc = Context::new(Source(raw), start, length, init);
    while sc.more {
        if sc.at_line_start {
            match sc.state {
                STRING | CHARACTER | BACKQUOTE => {
                    let state = sc.state;
                    sc.set_state(state);
                }
                COMMENT => sc.set_state(DEFAULT),
                _ => {}
            }
        }
        if sc.ch == 92 && matches!(sc.ch_next, 10 | 13) {
            sc.forward(1);
            if sc.ch == 13 && sc.ch_next == 10 {
                sc.forward(1);
            }
            sc.forward(1);
            continue;
        }
        match sc.state {
            OP => {
                if !op(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            NUMBER => {
                if !word(sc.ch) {
                    sc.set_state(DEFAULT);
                }
            }
            IDENT => {
                if !word(sc.ch) {
                    let token = sc.current(100, true);
                    let mut directive = false;
                    for (slot, state) in [(0, 6), (1, 7), (2, 8), (3, DIRECTIVE), (4, 10), (5, 14)]
                    {
                        if keyword(words, slot, &token) {
                            sc.change_state(state);
                            directive = state == DIRECTIVE;
                            break;
                        }
                    }
                    sc.set_state(DEFAULT);
                    if directive && token == b"comment" {
                        while matches!(sc.ch, 9 | 32) && !sc.at_line_end {
                            sc.forward_set_state(DEFAULT);
                        }
                        if sc.ch == delimiter {
                            sc.set_state(COMMENT_DIRECTIVE);
                        }
                    }
                }
            }
            COMMENT_DIRECTIVE => {
                if sc.ch == delimiter {
                    // Native Forward stalls at request end; bound its delimiter scan for incremental calls.
                    while sc.more && sc.current_pos as isize != sc.line_end {
                        sc.forward(1);
                    }
                    sc.set_state(DEFAULT);
                }
            }
            STRING | CHARACTER | BACKQUOTE => {
                let quote = match sc.state {
                    STRING => 34,
                    CHARACTER => 39,
                    _ => 96,
                };
                if sc.ch == 92 {
                    if matches!(sc.ch_next, 34 | 39 | 92) || (quote == 96 && sc.ch_next == 96) {
                        sc.forward(1);
                    }
                } else if sc.ch == quote {
                    sc.forward_set_state(DEFAULT);
                } else if sc.at_line_end {
                    sc.change_state(EOL);
                    sc.forward_set_state(DEFAULT);
                }
            }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.ch == comment {
                sc.set_state(COMMENT);
            } else if (48..=57).contains(&sc.ch) || (sc.ch == 46 && (48..=57).contains(&sc.ch_next))
            {
                sc.set_state(NUMBER);
            } else if start_word(sc.ch) {
                sc.set_state(IDENT);
            } else if sc.ch == 34 {
                sc.set_state(STRING);
            } else if sc.ch == 39 {
                sc.set_state(CHARACTER);
            } else if sc.ch == 96 {
                sc.set_state(BACKQUOTE);
            } else if op(sc.ch) {
                sc.set_state(OP);
            }
        }
        sc.forward(1);
    }
    sc.complete();
}
fn stream(style: i32) -> bool {
    matches!(style, COMMENT_DIRECTIVE | 11)
}
#[expect(clippy::too_many_arguments, reason = "the former native adapter's argument list")]
unsafe fn notex_asm_fold(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
    flags: i32,
    explicit_start: *const u8,
    start_len: usize,
    explicit_end: *const u8,
    end_len: usize,
) {
    if flags & 1 == 0 {
        return;
    }
    let begin = unsafe { std::slice::from_raw_parts(explicit_start, start_len) };
    let finish = unsafe { std::slice::from_raw_parts(explicit_end, end_len) };
    let custom = !begin.is_empty() && !finish.is_empty();
    let s = Source(raw);
    let end = start + length;
    let mut visible = 0;
    let mut line = s.line(start as isize);
    let mut current = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut next = current;
    let mut ch_next = s.byte(start as isize, 32);
    let mut style_next = s.style(start as isize);
    let mut style = init;
    let mut word = Vec::new();
    for p in start..end {
        let ch = ch_next;
        ch_next = s.byte(p as isize + 1, 32);
        let previous = style;
        style = style_next;
        style_next = s.style(p as isize + 1);
        let eol = (ch == 13 && ch_next != 10) || ch == 10;
        if flags & 4 != 0 && stream(style) {
            if !stream(previous) {
                next += 1;
            } else if !stream(style_next) && !eol {
                next -= 1;
            }
        }
        if flags & 8 != 0 && (style == COMMENT || flags & 16 != 0) {
            if custom {
                if s.matches(p as isize, begin) {
                    next += 1;
                } else if s.matches(p as isize, finish) {
                    next -= 1;
                }
            } else if ch == b';' {
                if ch_next == b'{' {
                    next += 1;
                } else if ch_next == b'}' {
                    next -= 1;
                }
            }
        }
        if flags & 2 != 0 && style == DIRECTIVE {
            word.push(ch.to_ascii_lowercase());
            if style_next != DIRECTIVE {
                if keyword(words, 6, &word) {
                    next += 1;
                } else if keyword(words, 7, &word) {
                    next -= 1;
                }
                word.clear();
            }
        }
        if !space(ch as i8 as i32) {
            visible += 1;
        }
        if eol || p == end - 1 {
            let mut level = current | (next << 16);
            if visible == 0 && flags & 32 != 0 {
                level |= 0x1000;
            }
            if current < next {
                level |= 0x2000;
            }
            if s.level(line) != level {
                s.set_level(line, level);
            }
            line += 1;
            current = next;
            if eol && p == s.length() - 1 {
                s.set_level(line, current | (current << 16) | 0x1000);
            }
            visible = 0;
        }
    }
}

// Lexilla's `LexerAsm` for asm and as (options, keyword lists and metadata),
// formerly the generated native adapter.
use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule, valid_range, words_pointer},
    option_set::OptionSet,
    word_list::WordList,
};
use std::ffi::c_char;

struct OptionsAsm {
    delimiter: Vec<u8>,
    fold: bool,
    fold_syntax_based: bool,
    fold_comment_multiline: bool,
    fold_comment_explicit: bool,
    fold_explicit_start: Vec<u8>,
    fold_explicit_end: Vec<u8>,
    fold_explicit_anywhere: bool,
    fold_compact: bool,
    comment_char: Vec<u8>,
}

impl Default for OptionsAsm {
    fn default() -> Self {
        Self {
            delimiter: Vec::new(),
            fold: false,
            fold_syntax_based: true,
            fold_comment_multiline: false,
            fold_comment_explicit: false,
            fold_explicit_start: Vec::new(),
            fold_explicit_end: Vec::new(),
            fold_explicit_anywhere: false,
            fold_compact: true,
            comment_char: Vec::new(),
        }
    }
}

impl OptionsAsm {
    /// `Delimiter()`: the first byte as a (signed) `char`, or `~`.
    fn delimiter(&self) -> i32 {
        i32::from(self.delimiter.first().copied().unwrap_or(b'~') as i8)
    }
}

static WORD_LISTS: &[&std::ffi::CStr] = &[c"CPU instructions", c"FPU instructions", c"Registers", c"Directives", c"Directive operands", c"Extended instructions", c"Directives4Foldstart", c"Directives4Foldend"];

fn option_set() -> OptionSet<OptionsAsm> {
    let mut set = OptionSet::<OptionsAsm>::new();
    set.define_str("lexer.asm.comment.delimiter", |options| &mut options.delimiter,
        "Character used for COMMENT directive's delimiter, replacing the standard \"~\".");
    set.define_bool("fold", |options| &mut options.fold, "");
    set.define_bool("fold.asm.syntax.based", |options| &mut options.fold_syntax_based,
        "Set this property to 0 to disable syntax based folding.");
    set.define_bool("fold.asm.comment.multiline", |options| &mut options.fold_comment_multiline,
        "Set this property to 1 to enable folding multi-line comments.");
    set.define_bool("fold.asm.comment.explicit", |options| &mut options.fold_comment_explicit,
        concat!(
            "This option enables folding explicit fold points when using the Asm lexer. ",
            "Explicit fold points allows adding extra folding by placing a ;{ comment at the start and a ;} ",
            "at the end of a section that should fold."
        ));
    set.define_str("fold.asm.explicit.start", |options| &mut options.fold_explicit_start,
        "The string to use for explicit fold start points, replacing the standard ;{.");
    set.define_str("fold.asm.explicit.end", |options| &mut options.fold_explicit_end,
        "The string to use for explicit fold end points, replacing the standard ;}.");
    set.define_bool("fold.asm.explicit.anywhere", |options| &mut options.fold_explicit_anywhere,
        "Set this property to 1 to enable explicit fold points anywhere, not just in line comments.");
    set.define_bool("fold.compact", |options| &mut options.fold_compact, "");
    set.define_str("lexer.as.comment.character", |options| &mut options.comment_char,
        "Overrides the default comment character (which is ';' for asm and '#' for as).");
    set.define_word_list_sets(WORD_LISTS);
    set
}

static CLASSES_ASM: &[LexicalClass] = &[
    LexicalClass { value: 0, name: c"SCE_ASM_DEFAULT", tags: c"default", description: c"White space" },
    LexicalClass { value: 1, name: c"SCE_ASM_COMMENT", tags: c"comment line", description: c"Comment" },
    LexicalClass { value: 2, name: c"SCE_ASM_NUMBER", tags: c"literal numeric", description: c"Number" },
    LexicalClass { value: 3, name: c"SCE_ASM_STRING", tags: c"literal string", description: c"String" },
    LexicalClass { value: 4, name: c"SCE_ASM_OPERATOR", tags: c"operator", description: c"Operator" },
    LexicalClass { value: 5, name: c"SCE_ASM_IDENTIFIER", tags: c"identifier", description: c"Identifier" },
    LexicalClass { value: 6, name: c"SCE_ASM_CPUINSTRUCTION", tags: c"keyword", description: c"CPU Instruction" },
    LexicalClass { value: 7, name: c"SCE_ASM_MATHINSTRUCTION", tags: c"keyword", description: c"FPU Instruction" },
    LexicalClass { value: 8, name: c"SCE_ASM_REGISTER", tags: c"keyword identifier", description: c"Register" },
    LexicalClass { value: 9, name: c"SCE_ASM_DIRECTIVE", tags: c"keyword", description: c"Directive" },
    LexicalClass { value: 10, name: c"SCE_ASM_DIRECTIVEOPERAND", tags: c"keyword", description: c"Directive Operand" },
    LexicalClass { value: 11, name: c"SCE_ASM_COMMENTBLOCK", tags: c"comment", description: c"Comment block" },
    LexicalClass { value: 12, name: c"SCE_ASM_CHARACTER", tags: c"literal string", description: c"Single quoted string" },
    LexicalClass { value: 13, name: c"SCE_ASM_STRINGEOL", tags: c"error literal string", description: c"End of line where string is not closed" },
    LexicalClass { value: 14, name: c"SCE_ASM_EXTINSTRUCTION", tags: c"keyword", description: c"Extended Instruction" },
    LexicalClass { value: 15, name: c"SCE_ASM_COMMENTDIRECTIVE", tags: c"comment", description: c"Directive Comment" },
    LexicalClass { value: 16, name: c"SCE_ASM_STRINGBACKQUOTE", tags: c"literal string", description: c"Back quoted string" },
];
static CLASSES_AS: &[LexicalClass] = &[
    LexicalClass { value: 0, name: c"SCE_ASM_DEFAULT", tags: c"default", description: c"White space" },
    LexicalClass { value: 1, name: c"SCE_ASM_COMMENT", tags: c"comment line", description: c"Comment" },
    LexicalClass { value: 2, name: c"SCE_ASM_NUMBER", tags: c"literal numeric", description: c"Number" },
    LexicalClass { value: 3, name: c"SCE_ASM_STRING", tags: c"literal string", description: c"String" },
    LexicalClass { value: 4, name: c"SCE_ASM_OPERATOR", tags: c"operator", description: c"Operator" },
    LexicalClass { value: 5, name: c"SCE_ASM_IDENTIFIER", tags: c"identifier", description: c"Identifier" },
    LexicalClass { value: 6, name: c"SCE_ASM_CPUINSTRUCTION", tags: c"keyword", description: c"CPU Instruction" },
    LexicalClass { value: 7, name: c"SCE_ASM_MATHINSTRUCTION", tags: c"keyword", description: c"FPU Instruction" },
    LexicalClass { value: 8, name: c"SCE_ASM_REGISTER", tags: c"keyword identifier", description: c"Register" },
    LexicalClass { value: 9, name: c"SCE_ASM_DIRECTIVE", tags: c"keyword", description: c"Directive" },
    LexicalClass { value: 10, name: c"SCE_ASM_DIRECTIVEOPERAND", tags: c"keyword", description: c"Directive Operand" },
    LexicalClass { value: 11, name: c"SCE_ASM_COMMENTBLOCK", tags: c"comment", description: c"Comment block" },
    LexicalClass { value: 12, name: c"SCE_ASM_CHARACTER", tags: c"literal string", description: c"Single quoted string" },
    LexicalClass { value: 13, name: c"SCE_ASM_STRINGEOL", tags: c"error literal string", description: c"End of line where string is not closed" },
    LexicalClass { value: 14, name: c"SCE_ASM_EXTINSTRUCTION", tags: c"keyword", description: c"Extended Instruction" },
    LexicalClass { value: 15, name: c"SCE_ASM_COMMENTDIRECTIVE", tags: c"comment", description: c"Directive Comment" },
    LexicalClass { value: 16, name: c"SCE_ASM_STRINGBACKQUOTE", tags: c"literal string", description: c"Back quoted string" },
];

struct LexerAsm {
    name: &'static std::ffi::CStr,
    language: i32,
    classes: &'static [LexicalClass],
    keywords: [WordList; 8],
    options: OptionsAsm,
    option_set: OptionSet<OptionsAsm>,
    comment_char: u8,
}

impl LexerAsm {
    fn new(name: &'static std::ffi::CStr, language: i32, comment_char: u8) -> Self {
        Self {
            name,
            language,
            classes: if language == 34 { CLASSES_ASM } else { CLASSES_AS },
            keywords: std::array::from_fn(|_| WordList::default()),
            options: OptionsAsm::default(),
            option_set: option_set(),
            comment_char,
        }
    }
}

impl Lexer for LexerAsm {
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
            .is_some_and(|words| words.set(list, true));
        if changed { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, init: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if !valid_range(start, length, accessor.length()) {
            return;
        }
        let words: [&WordList; 8] = std::array::from_fn(|n| &self.keywords[n]);
        let comment = i32::from(self.options.comment_char.first().copied().unwrap_or(self.comment_char) as i8);
        let delimiter = self.options.delimiter();
        unsafe { notex_asm_lex(support::Source::of(&mut accessor).0, words_pointer(&words), start, length as usize, init, comment, delimiter) }
    }
    fn fold(&mut self, start: usize, length: Position, init: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if !valid_range(start, length, accessor.length()) {
            return;
        }
        let words: [&WordList; 8] = std::array::from_fn(|n| &self.keywords[n]);
        let options = &self.options;
        let flags = i32::from(options.fold)
            | i32::from(options.fold_syntax_based) << 1
            | i32::from(options.fold_comment_multiline) << 2
            | i32::from(options.fold_comment_explicit) << 3
            | i32::from(options.fold_explicit_anywhere) << 4
            | i32::from(options.fold_compact) << 5;
        unsafe {
            notex_asm_fold(
                support::Source::of(&mut accessor).0,
                words_pointer(&words),
                start,
                length as usize,
                init,
                flags,
                options.fold_explicit_start.as_ptr(),
                options.fold_explicit_start.len(),
                options.fold_explicit_end.as_ptr(),
                options.fold_explicit_end.len(),
            )
        }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        self.classes
    }
    fn get_name(&mut self) -> *const c_char {
        self.name.as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        self.language
    }
}

unsafe extern "C" fn factory() -> *mut std::ffi::c_void {
    into_raw(Box::new(LexerAsm::new(c"asm", 34, b';')))
}

pub static MODULE: LexerModule = LexerModule {
    language: 34, // SCLEX_ASM
    name: c"asm",
    create: Create::Factory(factory),
    word_list_descriptions: Some(&[c"CPU instructions", c"FPU instructions", c"Registers", c"Directives", c"Directive operands", c"Extended instructions", c"Directives4Foldstart", c"Directives4Foldend"]),
};

unsafe extern "C" fn factory_as() -> *mut std::ffi::c_void {
    into_raw(Box::new(LexerAsm::new(c"as", 113, b'#')))
}

pub static MODULE_AS: LexerModule = LexerModule {
    language: 113, // SCLEX_AS
    name: c"as",
    create: Create::Factory(factory_as),
    word_list_descriptions: Some(&[c"CPU instructions", c"FPU instructions", c"Registers", c"Directives", c"Directive operands", c"Extended instructions", c"Directives4Foldstart", c"Directives4Foldend"]),
};
