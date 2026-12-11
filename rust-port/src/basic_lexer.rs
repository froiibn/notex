//! BlitzBasic, PureBasic and FreeBasic lexical/folding logic from LexBasic.cxx.
//! Copyright Neil Hodgson, Elias and Udo Lechner. See ../../lexilla/License.txt.
use std::ffi::{CStr, c_char, c_void};
use crate::lexlib::support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const STRING: i32 = 4;
const PREPROC: i32 = 5;
const OPERATOR: i32 = 6;
const ID: i32 = 7;
const CONSTANT: i32 = 13;
const LABEL: i32 = 15;
const ERROR: i32 = 16;
const HEX: i32 = 17;
const BIN: i32 = 18;
const BLOCK: i32 = 19;
const DOC_LINE: i32 = 20;
const DOC_BLOCK: i32 = 21;
const DOC_KEY: i32 = 22;
const CLASSES: [u8; 128] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 2, 0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 10, 2, 60, 60, 28, 28, 28, 28, 28, 28, 28, 28, 2, 2,
    2, 2, 2, 2, 2, 84, 84, 84, 84, 84, 84, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68,
    68, 68, 68, 68, 68, 68, 2, 2, 2, 2, 68, 2, 84, 84, 84, 84, 84, 84, 68, 68, 68, 68, 68, 68, 68,
    68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 2, 2, 2, 2, 0,
];
fn class(ch: i32, flag: u8) -> bool {
    (0..128).contains(&ch) && CLASSES[ch as usize] & flag != 0
}
unsafe fn notex_basic_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
    comment: u8,
) {
    let source = Source(raw);
    let mut was_first = true;
    let mut first = true;
    source.start_at(start);
    let mut before = DEFAULT;
    let mut sc = Context::new(source, start, length, initial);
    loop {
        match sc.state {
            ID => {
                if !class(sc.ch, 4) {
                    if was_first && sc.ch == 58 {
                        sc.change_state(LABEL);
                        sc.forward_set_state(DEFAULT)
                    } else {
                        let text = sc.current(100, true);
                        for (slot, style) in [(0, 3), (1, 10), (2, 11), (3, 12)] {
                            if keyword(words, slot, &text) {
                                sc.change_state(style)
                            }
                        }
                        sc.set_state(if matches!(sc.ch, 46 | 36 | 37 | 35) {
                            OPERATOR
                        } else {
                            DEFAULT
                        })
                    }
                }
            }
            OPERATOR => {
                if !class(sc.ch, 2) || sc.ch == 35 {
                    sc.set_state(DEFAULT)
                }
            }
            LABEL | CONSTANT => {
                if !class(sc.ch, 4) {
                    sc.set_state(DEFAULT)
                }
            }
            NUMBER => {
                if !class(sc.ch, 8) {
                    sc.set_state(DEFAULT)
                }
            }
            HEX => {
                if !class(sc.ch, 16) {
                    sc.set_state(DEFAULT)
                }
            }
            BIN => {
                if !class(sc.ch, 32) {
                    sc.set_state(DEFAULT)
                }
            }
            STRING => {
                if sc.ch == 34 {
                    sc.forward_set_state(DEFAULT)
                }
                if sc.at_line_end {
                    sc.change_state(ERROR);
                    sc.set_state(DEFAULT)
                }
            }
            COMMENT | PREPROC => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT)
                }
            }
            DOC_LINE => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT)
                } else if matches!(sc.ch, 92 | 64) && class(sc.ch_next, 64) && sc.ch_prev != 92 {
                    before = sc.state;
                    sc.set_state(DOC_KEY)
                }
            }
            DOC_KEY => {
                if class(sc.ch, 1) {
                    sc.set_state(before)
                } else if sc.at_line_end && before == DOC_LINE {
                    sc.set_state(DEFAULT)
                }
            }
            BLOCK => {
                if sc.matches(b"'/") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT)
                }
            }
            DOC_BLOCK => {
                if sc.matches(b"'/") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT)
                } else if matches!(sc.ch, 92 | 64) && class(sc.ch_next, 64) && sc.ch_prev != 92 {
                    before = sc.state;
                    sc.set_state(DOC_KEY)
                }
            }
            _ => {}
        }
        if sc.at_line_start {
            first = true
        }
        if matches!(sc.state, DEFAULT | ERROR) {
            if first && sc.ch == 46 && comment != b'\'' {
                sc.set_state(LABEL)
            } else if first && sc.ch == 35 {
                was_first = first;
                sc.set_state(ID)
            } else if sc.ch == i32::from(comment) {
                if comment == b'\'' && sc.ch_next == 36 {
                    sc.set_state(PREPROC)
                } else if sc.matches(b"'*") || sc.matches(b"'!") {
                    sc.set_state(DOC_LINE)
                } else {
                    sc.set_state(COMMENT)
                }
            } else if sc.matches(b"/'") {
                sc.set_state(if sc.matches(b"/'*") || sc.matches(b"/'!") {
                    DOC_BLOCK
                } else {
                    BLOCK
                });
                sc.forward(1)
            } else if sc.ch == 34 {
                sc.set_state(STRING)
            } else if class(sc.ch, 8) {
                sc.set_state(NUMBER)
            } else if sc.ch == 36
                || sc.matches(b"&h")
                || sc.matches(b"&H")
                || sc.matches(b"&o")
                || sc.matches(b"&O")
            {
                sc.set_state(HEX)
            } else if sc.ch == 37 || sc.matches(b"&b") || sc.matches(b"&B") {
                sc.set_state(BIN)
            } else if sc.ch == 35 {
                sc.set_state(CONSTANT)
            } else if class(sc.ch, 2) {
                sc.set_state(OPERATOR)
            } else if class(sc.ch, 4) {
                was_first = first;
                sc.set_state(ID)
            } else if !class(sc.ch, 1) {
                sc.set_state(ERROR)
            }
        }
        if !class(sc.ch, 1) {
            first = false
        }
        if !sc.more {
            break;
        }
        sc.forward(1)
    }
    sc.complete();
}
fn fold_point(text: &[u8], family: i32, level: &mut i32) -> i32 {
    let (open, close) = match family {
        0 => (
            matches!(text, b"function" | b"type"),
            matches!(text, b"end function" | b"end type"),
        ),
        1 => (
            matches!(
                text,
                b"procedure" | b"enumeration" | b"interface" | b"structure"
            ),
            matches!(
                text,
                b"endprocedure" | b"endenumeration" | b"endinterface" | b"endstructure"
            ),
        ),
        _ => (
            matches!(
                text,
                b"function"
                    | b"sub"
                    | b"enum"
                    | b"type"
                    | b"union"
                    | b"property"
                    | b"destructor"
                    | b"constructor"
            ),
            matches!(
                text,
                b"end function"
                    | b"end sub"
                    | b"end enum"
                    | b"end type"
                    | b"end union"
                    | b"end property"
                    | b"end destructor"
                    | b"end constructor"
            ),
        ),
    };
    if open {
        *level |= 0x2000;
        1
    } else if close {
        -1
    } else {
        0
    }
}
#[expect(clippy::too_many_arguments, reason = "The lexer class passes its options and word lists as the original adapter call did")]
unsafe fn notex_basic_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    comment: u8,
    family: i32,
    flags: u32,
    marker_start: *const c_char,
    marker_end: *const c_char,
) {
    let source = Source(raw);
    let mut line = source.line(start as isize);
    let mut level = source.level(line);
    let mut go = 0;
    let mut done = false;
    let mut text = [0u8; 256];
    let mut size = 0;
    let marker_start = unsafe { CStr::from_ptr(marker_start) }.to_bytes();
    let marker_end = unsafe { CStr::from_ptr(marker_end) }.to_bytes();
    let custom = !marker_start.is_empty() && !marker_end.is_empty();
    for i in start..start + length {
        let pos = i as isize;
        let ch = source.byte(pos, b' ');
        let following = source.byte(pos + 1, b' ');
        let eol = ch == b'\r' && following != b'\n' || ch == b'\n';
        if flags & 1 != 0 && !done && go == 0 {
            if size != 0 {
                text[size] = ch.to_ascii_lowercase();
                if !class(i32::from(ch), 4) {
                    text[size] = 0;
                    go = fold_point(&text[..size], family, &mut level);
                    if go == 0 {
                        if class(i32::from(ch), 1) && class(i32::from(text[size - 1]), 4) {
                            text[size] = b' ';
                            if size < 255 {
                                size += 1
                            }
                        } else {
                            done = true
                        }
                    }
                } else if size < 255 {
                    size += 1
                }
            } else if !class(i32::from(ch), 1) {
                if class(i32::from(ch), 4) {
                    text[0] = ch.to_ascii_lowercase();
                    size = 1
                } else {
                    done = true
                }
            }
        }
        if flags & 2 != 0 && (source.style(pos) == COMMENT || flags & 4 != 0) {
            if custom {
                if source.matches(pos, marker_start) {
                    level |= 0x2000;
                    go = 1
                } else if source.matches(pos, marker_end) {
                    go = -1
                }
            } else if ch == comment {
                if following == b'{' {
                    level |= 0x2000;
                    go = 1
                } else if following == b'}' {
                    go = -1
                }
            }
        }
        if eol {
            if !done && size == 0 && flags & 8 != 0 {
                level |= 0x1000
            }
            if level != source.level(line) {
                source.set_level(line, level)
            }
            level += go;
            line += 1;
            size = 0;
            level &= !(0x2000 | 0x1000);
            go = 0;
            done = false
        }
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
use std::ffi::CString;

const SCLEX_BLITZBASIC: i32 = 66;
const SCLEX_PUREBASIC: i32 = 67;
const SCLEX_FREEBASIC: i32 = 75;

const BLITZBASIC_WORD_LISTS: &[&CStr] = &[c"BlitzBasic Keywords", c"user1", c"user2", c"user3"];
const PUREBASIC_WORD_LISTS: &[&CStr] = &[
    c"PureBasic Keywords",
    c"PureBasic PreProcessor Keywords",
    c"user defined 1",
    c"user defined 2",
];
const FREEBASIC_WORD_LISTS: &[&CStr] = &[
    c"FreeBasic Keywords",
    c"FreeBasic PreProcessor Keywords",
    c"user defined 1",
    c"user defined 2",
];

struct Options {
    fold: bool,
    fold_syntax_based: bool,
    fold_comment_explicit: bool,
    fold_explicit_start: Vec<u8>,
    fold_explicit_end: Vec<u8>,
    fold_explicit_anywhere: bool,
    fold_compact: bool,
}

/// Lexilla's `LexerBasic`, shared by BlitzBasic, PureBasic and FreeBasic.
struct LexerBasic {
    language_name: &'static CStr,
    language: i32,
    comment_char: u8,
    fold_family: i32,
    keywordlists: [WordList; 4],
    options: Options,
    option_set: OptionSet<Options>,
}

impl LexerBasic {
    fn new(
        language_name: &'static CStr,
        language: i32,
        comment_char: u8,
        fold_family: i32,
        word_list_descriptions: &[&CStr],
    ) -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.basic.syntax.based", |options: &mut Options| &mut options.fold_syntax_based, "Set this property to 0 to disable syntax based folding.");
        option_set.define_bool("fold.basic.comment.explicit", |options: &mut Options| &mut options.fold_comment_explicit, "This option enables folding explicit fold points when using the Basic lexer. Explicit fold points allows adding extra folding by placing a ;{ (BB/PB) or '{ (FB) comment at the start and a ;} (BB/PB) or '} (FB) at the end of a section that should be folded.");
        option_set.define_str("fold.basic.explicit.start", |options: &mut Options| &mut options.fold_explicit_start, "The string to use for explicit fold start points, replacing the standard ;{ (BB/PB) or '{ (FB).");
        option_set.define_str("fold.basic.explicit.end", |options: &mut Options| &mut options.fold_explicit_end, "The string to use for explicit fold end points, replacing the standard ;} (BB/PB) or '} (FB).");
        option_set.define_bool("fold.basic.explicit.anywhere", |options: &mut Options| &mut options.fold_explicit_anywhere, "Set this property to 1 to enable explicit fold points anywhere, not just in line comments.");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_word_list_sets(word_list_descriptions);
        Self {
            language_name,
            language,
            comment_char,
            fold_family,
            keywordlists: std::array::from_fn(|_| WordList::default()),
            options: Options {
                fold: false,
                fold_syntax_based: true,
                fold_comment_explicit: false,
                fold_explicit_start: Vec::new(),
                fold_explicit_end: Vec::new(),
                fold_explicit_anywhere: false,
                fold_compact: true,
            },
            option_set,
        }
    }
}

impl Lexer for LexerBasic {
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
        let Some(words) = usize::try_from(n).ok().and_then(|n| self.keywordlists.get_mut(n)) else {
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
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let words: [*const WordList; 4] = std::array::from_fn(|n| &self.keywordlists[n] as *const WordList);
        unsafe {
            notex_basic_lex(
                Source::of(&mut styler).0,
                words.as_ptr().cast(),
                start,
                length as usize,
                init_style,
                self.comment_char,
            )
        }
    }
    fn fold(&mut self, start: usize, length: Position, _init_style: i32, document: *mut IDocument) {
        if !self.options.fold {
            return;
        }
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let options = &self.options;
        let flags = u32::from(options.fold_syntax_based)
            | (u32::from(options.fold_comment_explicit) << 1)
            | (u32::from(options.fold_explicit_anywhere) << 2)
            | (u32::from(options.fold_compact) << 3);
        // The option text holds no NUL: OptionSet stores values up to their first NUL.
        let marker_start = CString::new(options.fold_explicit_start.clone()).unwrap_or_default();
        let marker_end = CString::new(options.fold_explicit_end.clone()).unwrap_or_default();
        unsafe {
            notex_basic_fold(
                Source::of(&mut styler).0,
                start,
                length as usize,
                self.comment_char,
                self.fold_family,
                flags,
                marker_start.as_ptr(),
                marker_end.as_ptr(),
            )
        }
    }
    fn get_name(&mut self) -> *const c_char {
        self.language_name.as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        self.language
    }
}

unsafe extern "C" fn factory_blitz_basic() -> *mut c_void {
    into_raw(Box::new(LexerBasic::new(c"blitzbasic", SCLEX_BLITZBASIC, b';', 0, BLITZBASIC_WORD_LISTS)))
}

unsafe extern "C" fn factory_pure_basic() -> *mut c_void {
    into_raw(Box::new(LexerBasic::new(c"purebasic", SCLEX_PUREBASIC, b';', 1, PUREBASIC_WORD_LISTS)))
}

unsafe extern "C" fn factory_free_basic() -> *mut c_void {
    into_raw(Box::new(LexerBasic::new(c"freebasic", SCLEX_FREEBASIC, b'\'', 2, FREEBASIC_WORD_LISTS)))
}

pub static BLITZBASIC_MODULE: LexerModule = LexerModule {
    language: SCLEX_BLITZBASIC,
    name: c"blitzbasic",
    create: Create::Factory(factory_blitz_basic),
    word_list_descriptions: Some(BLITZBASIC_WORD_LISTS),
};

pub static PUREBASIC_MODULE: LexerModule = LexerModule {
    language: SCLEX_PUREBASIC,
    name: c"purebasic",
    create: Create::Factory(factory_pure_basic),
    word_list_descriptions: Some(PUREBASIC_WORD_LISTS),
};

pub static FREEBASIC_MODULE: LexerModule = LexerModule {
    language: SCLEX_FREEBASIC,
    name: c"freebasic",
    create: Create::Factory(factory_free_basic),
    word_list_descriptions: Some(FREEBASIC_WORD_LISTS),
};
