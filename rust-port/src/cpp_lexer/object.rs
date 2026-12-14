//! Lexilla's `LexerCPP` object (LexCPP.cxx): options, keyword lists, substyles
//! and style metadata around the C-family lexing and folding in this module.
//! Original implementation copyright 1998-2005 Neil Hodgson with folding
//! contributions by Udo Lechner. See lexilla/License.txt.

use std::ffi::{CStr, c_char, c_void};

use super::lexical::{self, Cursor};
use super::state::State;
use super::{Document, FoldOptions, Words};
use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule, valid_range},
    option_set::OptionSet,
    style_context::StyleContext,
    sub_styles::{SUB_STYLES_AVAILABLE, SUB_STYLES_FIRST, SubStyles},
    word_list::WordList,
};

const SCLEX_CPP: i32 = 3;
const SCLEX_CPPNOCASE: i32 = 35;
const SC_LINE_END_TYPE_UNICODE: i32 = 1;
const INACTIVE_FLAG: i32 = 0x40;
const SCE_C_IDENTIFIER: i32 = 11;
const SCE_C_COMMENTDOCKEYWORD: i32 = 17;
/// `BackQuotedString::None` and `BackQuotedString::TemplateLiteral`.
const BACK_QUOTED_NONE: i32 = 0;
const BACK_QUOTED_TEMPLATE_LITERAL: i32 = 2;

const STYLE_SUBABLE: &[u8] = &[SCE_C_IDENTIFIER as u8, SCE_C_COMMENTDOCKEYWORD as u8];

const WORD_LISTS: &[&CStr] = &[
    c"Primary keywords and identifiers",
    c"Secondary keywords and identifiers",
    c"Documentation comment keywords",
    c"Global classes and typedefs",
    c"Preprocessor definitions",
    c"Task marker and error marker keywords",
];

static LEXICAL_CLASSES: [LexicalClass; 28] = [
    LexicalClass::new(0, c"SCE_C_DEFAULT", c"default", c"White space"),
    LexicalClass::new(1, c"SCE_C_COMMENT", c"comment", c"Comment: /* */."),
    LexicalClass::new(2, c"SCE_C_COMMENTLINE", c"comment line", c"Line Comment: //."),
    LexicalClass::new(3, c"SCE_C_COMMENTDOC", c"comment documentation", c"Doc comment: block comments beginning with /** or /*!"),
    LexicalClass::new(4, c"SCE_C_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(5, c"SCE_C_WORD", c"keyword", c"Keyword"),
    LexicalClass::new(6, c"SCE_C_STRING", c"literal string", c"Double quoted string"),
    LexicalClass::new(7, c"SCE_C_CHARACTER", c"literal string character", c"Single quoted string"),
    LexicalClass::new(8, c"SCE_C_UUID", c"literal uuid", c"UUIDs (only in IDL)"),
    LexicalClass::new(9, c"SCE_C_PREPROCESSOR", c"preprocessor", c"Preprocessor"),
    LexicalClass::new(10, c"SCE_C_OPERATOR", c"operator", c"Operators"),
    LexicalClass::new(11, c"SCE_C_IDENTIFIER", c"identifier", c"Identifiers"),
    LexicalClass::new(12, c"SCE_C_STRINGEOL", c"error literal string", c"End of line where string is not closed"),
    LexicalClass::new(13, c"SCE_C_VERBATIM", c"literal string multiline raw", c"Verbatim strings for C#"),
    LexicalClass::new(14, c"SCE_C_REGEX", c"literal regex", c"Regular expressions for JavaScript"),
    LexicalClass::new(15, c"SCE_C_COMMENTLINEDOC", c"comment documentation line", c"Doc Comment Line: line comments beginning with /// or //!."),
    LexicalClass::new(16, c"SCE_C_WORD2", c"identifier", c"Keywords2"),
    LexicalClass::new(17, c"SCE_C_COMMENTDOCKEYWORD", c"comment documentation keyword", c"Comment keyword"),
    LexicalClass::new(18, c"SCE_C_COMMENTDOCKEYWORDERROR", c"error comment documentation keyword", c"Comment keyword error"),
    LexicalClass::new(19, c"SCE_C_GLOBALCLASS", c"identifier", c"Global class"),
    LexicalClass::new(20, c"SCE_C_STRINGRAW", c"literal string multiline raw", c"Raw strings for C++0x"),
    LexicalClass::new(21, c"SCE_C_TRIPLEVERBATIM", c"literal string multiline raw", c"Triple-quoted strings for Vala"),
    LexicalClass::new(22, c"SCE_C_HASHQUOTEDSTRING", c"literal string", c"Hash-quoted strings for Pike"),
    LexicalClass::new(23, c"SCE_C_PREPROCESSORCOMMENT", c"comment preprocessor", c"Preprocessor stream comment"),
    LexicalClass::new(24, c"SCE_C_PREPROCESSORCOMMENTDOC", c"comment preprocessor documentation", c"Preprocessor stream doc comment"),
    LexicalClass::new(25, c"SCE_C_USERLITERAL", c"literal", c"User defined literals"),
    LexicalClass::new(26, c"SCE_C_TASKMARKER", c"comment taskmarker", c"Task Marker"),
    LexicalClass::new(27, c"SCE_C_ESCAPESEQUENCE", c"literal string escapesequence", c"Escape sequence"),
];
const SIZE_LEXICAL_CLASSES: i32 = LEXICAL_CLASSES.len() as i32;

/// `OptionsCPP`.
struct Options {
    styling_within_preprocessor: bool,
    identifiers_allow_dollars: bool,
    identifiers_allow_hashes: bool,
    enable_preprocessor: bool,
    track_preprocessor: bool,
    update_preprocessor: bool,
    verbatim_strings_allow_escapes: bool,
    triplequoted_strings: bool,
    hashquoted_strings: bool,
    back_quoted_strings: i32,
    escape_sequence: bool,
    continuation_only_strings: bool,
    fold: bool,
    fold_syntax_based: bool,
    fold_comment: bool,
    fold_comment_multiline: bool,
    fold_comment_explicit: bool,
    fold_explicit_start: Vec<u8>,
    fold_explicit_end: Vec<u8>,
    fold_explicit_anywhere: bool,
    fold_preprocessor: bool,
    fold_preprocessor_at_else: bool,
    fold_compact: bool,
    fold_at_else: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            styling_within_preprocessor: false,
            identifiers_allow_dollars: true,
            identifiers_allow_hashes: false,
            enable_preprocessor: true,
            track_preprocessor: true,
            update_preprocessor: true,
            verbatim_strings_allow_escapes: false,
            triplequoted_strings: false,
            hashquoted_strings: false,
            back_quoted_strings: BACK_QUOTED_NONE,
            escape_sequence: false,
            continuation_only_strings: false,
            fold: false,
            fold_syntax_based: true,
            fold_comment: false,
            fold_comment_multiline: true,
            fold_comment_explicit: true,
            fold_explicit_start: Vec::new(),
            fold_explicit_end: Vec::new(),
            fold_explicit_anywhere: false,
            fold_preprocessor: false,
            fold_preprocessor_at_else: false,
            fold_compact: false,
            fold_at_else: false,
        }
    }
}

/// `OptionSetCPP`.
fn option_set() -> OptionSet<Options> {
    let mut set = OptionSet::new();
    set.define_bool("styling.within.preprocessor", |o: &mut Options| &mut o.styling_within_preprocessor,
        "For C++ code, determines whether all preprocessor code is styled in the \
preprocessor style (0, the default) or only from the initial # to the end \
of the command word(1).");
    set.define_bool("lexer.cpp.allow.dollars", |o: &mut Options| &mut o.identifiers_allow_dollars,
        "Set to 0 to disallow the '$' character in identifiers with the cpp lexer.");
    set.define_bool("lexer.cpp.allow.hashes", |o: &mut Options| &mut o.identifiers_allow_hashes,
        "Set to 1 to allow the '#' character in identifiers.");
    set.define_bool("lexer.cpp.enable.preprocessor", |o: &mut Options| &mut o.enable_preprocessor,
        "Set to 0 to disable recognition of preprocessor directives.");
    set.define_bool("lexer.cpp.track.preprocessor", |o: &mut Options| &mut o.track_preprocessor,
        "Set to 1 to interpret #if/#else/#endif to grey out code that is not active.");
    set.define_bool("lexer.cpp.update.preprocessor", |o: &mut Options| &mut o.update_preprocessor,
        "Set to 1 to update preprocessor definitions when #define found.");
    set.define_bool("lexer.cpp.verbatim.strings.allow.escapes", |o: &mut Options| &mut o.verbatim_strings_allow_escapes,
        "Set to 1 to allow verbatim strings to contain escape sequences.");
    set.define_bool("lexer.cpp.triplequoted.strings", |o: &mut Options| &mut o.triplequoted_strings,
        "Set to 1 to enable highlighting of triple-quoted strings.");
    set.define_bool("lexer.cpp.hashquoted.strings", |o: &mut Options| &mut o.hashquoted_strings,
        "Set to 1 to enable highlighting of hash-quoted strings.");
    // An enumeration in the original, bound as an integer.
    set.define_int("lexer.cpp.backquoted.strings", |o: &mut Options| &mut o.back_quoted_strings,
        "Set how to highlighting back-quoted strings. \
0 (the default) no highlighting. \
1 highlighted as Go raw string. \
2 highlighted as JavaScript template literal.");
    set.define_bool("lexer.cpp.escape.sequence", |o: &mut Options| &mut o.escape_sequence,
        "Set to 1 to enable highlighting of escape sequences in strings");
    set.define_bool("lexer.cpp.continuation.only.in.strings", |o: &mut Options| &mut o.continuation_only_strings,
        "Set to 1 to only handle line continuation inside string literals");
    set.define_bool("fold", |o: &mut Options| &mut o.fold, "");
    set.define_bool("fold.cpp.syntax.based", |o: &mut Options| &mut o.fold_syntax_based,
        "Set this property to 0 to disable syntax based folding.");
    set.define_bool("fold.comment", |o: &mut Options| &mut o.fold_comment,
        "This option enables folding multi-line comments and explicit fold points when using the C++ lexer. \
Explicit fold points allows adding extra folding by placing a //{ comment at the start and a //} \
at the end of a section that should fold.");
    set.define_bool("fold.cpp.comment.multiline", |o: &mut Options| &mut o.fold_comment_multiline,
        "Set this property to 0 to disable folding multi-line comments when fold.comment=1.");
    set.define_bool("fold.cpp.comment.explicit", |o: &mut Options| &mut o.fold_comment_explicit,
        "Set this property to 0 to disable folding explicit fold points when fold.comment=1.");
    set.define_str("fold.cpp.explicit.start", |o: &mut Options| &mut o.fold_explicit_start,
        "The string to use for explicit fold start points, replacing the standard //{.");
    set.define_str("fold.cpp.explicit.end", |o: &mut Options| &mut o.fold_explicit_end,
        "The string to use for explicit fold end points, replacing the standard //}.");
    set.define_bool("fold.cpp.explicit.anywhere", |o: &mut Options| &mut o.fold_explicit_anywhere,
        "Set this property to 1 to enable explicit fold points anywhere, not just in line comments.");
    set.define_bool("fold.cpp.preprocessor.at.else", |o: &mut Options| &mut o.fold_preprocessor_at_else,
        "This option enables folding on a preprocessor #else or #endif line of an #if statement.");
    set.define_bool("fold.preprocessor", |o: &mut Options| &mut o.fold_preprocessor,
        "This option enables folding preprocessor directives when using the C++ lexer. \
Includes C#'s explicit #region and #endregion folding directives.");
    set.define_bool("fold.compact", |o: &mut Options| &mut o.fold_compact, "");
    set.define_bool("fold.at.else", |o: &mut Options| &mut o.fold_at_else,
        "This option enables C++ folding on a \"} else {\" line of an if statement.");
    set.define_word_list_sets(WORD_LISTS);
    set
}

/// Lexilla's `LexerCPP` (`cpp` and the case-insensitive `cppnocase`).
struct LexerCpp {
    case_sensitive: bool,
    /// Whether an identifier option was changed, which makes the original
    /// rebuild its word character set from the options.
    has_identifier_options: bool,
    options: Options,
    option_set: OptionSet<Options>,
    word_lists: [WordList; 6],
    sub_styles: SubStyles,
    /// `returnBuffer`, NUL-terminated.
    return_buffer: Vec<u8>,
    /// Preprocessor definitions, conditional state and per-line lexical state.
    state: State,
}

impl LexerCpp {
    fn new(case_sensitive: bool) -> Self {
        Self {
            case_sensitive,
            has_identifier_options: false,
            options: Options::default(),
            option_set: option_set(),
            word_lists: std::array::from_fn(|_| WordList::default()),
            sub_styles: SubStyles::with(STYLE_SUBABLE, SUB_STYLES_FIRST, SUB_STYLES_AVAILABLE, INACTIVE_FLAG),
            return_buffer: vec![0],
            state: State::default(),
        }
    }

    fn lex_flags(&self) -> u32 {
        let o = &self.options;
        let identifiers = self.has_identifier_options;
        [
            self.case_sensitive,
            identifiers && o.identifiers_allow_dollars,
            identifiers && o.identifiers_allow_hashes,
            o.styling_within_preprocessor,
            o.enable_preprocessor,
            o.verbatim_strings_allow_escapes,
            o.triplequoted_strings,
            o.hashquoted_strings,
            o.back_quoted_strings != BACK_QUOTED_NONE,
            o.back_quoted_strings == BACK_QUOTED_TEMPLATE_LITERAL,
            o.escape_sequence,
            o.continuation_only_strings,
            o.identifiers_allow_dollars,
            o.identifiers_allow_hashes,
            !self.word_lists[5].is_empty(),
            o.track_preprocessor,
            o.update_preprocessor,
        ]
        .into_iter()
        .enumerate()
        .fold(0, |flags, (bit, set)| flags | (u32::from(set) << bit))
    }

    fn fold_flags(&self) -> u32 {
        let o = &self.options;
        [
            o.fold_syntax_based,
            o.fold_comment && o.fold_comment_multiline,
            o.fold_comment && o.fold_comment_explicit,
            o.fold_explicit_anywhere,
            o.fold_compact,
            o.fold_at_else,
            o.fold_preprocessor,
            o.fold_preprocessor_at_else,
        ]
        .into_iter()
        .enumerate()
        .fold(0, |flags, (bit, set)| flags | (u32::from(set) << bit))
    }

    fn returned(&mut self, text: &[u8]) -> *const c_char {
        self.return_buffer.clear();
        self.return_buffer.extend_from_slice(text);
        self.return_buffer.push(0);
        self.return_buffer.as_ptr().cast()
    }
}

fn class(style: i32) -> Option<&'static LexicalClass> {
    usize::try_from(style).ok().and_then(|index| LEXICAL_CLASSES.get(index))
}

impl Lexer for LexerCpp {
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
        if !self.option_set.property_set(&mut self.options, key, value) {
            return -1;
        }
        if key == b"lexer.cpp.allow.dollars" || key == b"lexer.cpp.allow.hashes" {
            self.has_identifier_options = true;
        }
        0
    }
    fn describe_word_list_sets(&mut self) -> *const c_char {
        self.option_set.describe_word_list_sets()
    }
    fn word_list_set(&mut self, n: i32, list: &[u8]) -> Position {
        let Some(words) = usize::try_from(n).ok().and_then(|n| self.word_lists.get_mut(n)) else {
            return -1;
        };
        if !words.set(list, false) {
            return -1;
        }
        if n == 4 {
            // Rebuild the initial preprocessor definitions.
            self.state.clear_macros();
            let definitions = &self.word_lists[4];
            for index in 0..definitions.length() as usize {
                self.state.add_macro(definitions.word_at(index));
            }
        }
        0
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if !valid_range(start, length, accessor.length()) {
            return;
        }
        let flags = self.lex_flags();
        let accessor: *mut Accessor = &mut accessor;
        let context = unsafe { StyleContext::new(start, length as usize, init_style, accessor) };
        let mut cursor = Cursor::new(&context);
        let end = start.wrapping_add(length as usize) as Position;
        let words = Words {
            lists: &self.word_lists,
            identifiers: self.sub_styles.classifier(SCE_C_IDENTIFIER),
            doc_keywords: self.sub_styles.classifier(SCE_C_COMMENTDOCKEYWORD),
        };
        let document = Document(accessor);
        if lexical::lex(&mut self.state, document, &mut cursor, end, flags, &words) {
            unsafe { (*accessor).change_lexer_state(start as Position, end) };
        }
        document.colour_to(cursor.position, cursor.state);
        unsafe { (*accessor).flush() };
    }
    fn fold(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        if !self.options.fold {
            return;
        }
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if length <= 0 || !valid_range(start, length, accessor.length()) {
            return;
        }
        let o = &self.options;
        let markers = (!o.fold_explicit_start.is_empty() && !o.fold_explicit_end.is_empty())
            .then(|| (&o.fold_explicit_start[..], &o.fold_explicit_end[..]));
        let options = FoldOptions {
            flags: self.fold_flags(),
            markers,
        };
        let end = start.wrapping_add(length as usize) as Position;
        Document(&mut accessor).fold(start as Position, end, init_style, &options);
    }
    fn line_end_types_supported(&mut self) -> i32 {
        SC_LINE_END_TYPE_UNICODE
    }
    fn allocate_sub_styles(&mut self, style_base: i32, number_styles: i32) -> i32 {
        self.sub_styles.allocate(style_base, number_styles)
    }
    fn sub_styles_start(&mut self, style_base: i32) -> i32 {
        self.sub_styles.start(style_base)
    }
    fn sub_styles_length(&mut self, style_base: i32) -> i32 {
        self.sub_styles.length(style_base)
    }
    fn style_from_sub_style(&mut self, sub_style: i32) -> i32 {
        let style_base = self.sub_styles.base_style(sub_style & !INACTIVE_FLAG);
        style_base | (sub_style & INACTIVE_FLAG)
    }
    fn primary_style_from_style(&mut self, style: i32) -> i32 {
        style & !INACTIVE_FLAG
    }
    fn free_sub_styles(&mut self) {
        self.sub_styles.free();
    }
    fn set_identifiers(&mut self, style: i32, identifiers: Option<&[u8]>) {
        self.sub_styles.set_identifiers(style, identifiers, false);
    }
    fn distance_to_secondary_styles(&mut self) -> i32 {
        INACTIVE_FLAG
    }
    fn get_sub_style_bases(&mut self) -> *const c_char {
        self.sub_styles.bases()
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn named_styles(&mut self) -> i32 {
        (self.sub_styles.last_allocated() + 1).max(SIZE_LEXICAL_CLASSES) + INACTIVE_FLAG
    }
    // Negative styles are outside the original's `LexicalClass` precondition
    // and answer "" here.
    fn name_of_style(&mut self, style: i32) -> *const c_char {
        if style >= self.named_styles() {
            return c"".as_ptr();
        }
        class(style).map_or(c"".as_ptr(), |class| class.name.as_ptr())
    }
    fn tags_of_style(&mut self, style: i32) -> *const c_char {
        if style >= self.named_styles() {
            return c"Excess".as_ptr();
        }
        if style < 0 {
            return c"".as_ptr();
        }
        let first = self.sub_styles.first_allocated();
        if first >= 0 {
            let last = self.sub_styles.last_allocated();
            if (first..=last).contains(&style) || (first + INACTIVE_FLAG..=last + INACTIVE_FLAG).contains(&style) {
                let mut text = Vec::new();
                let mut active = style;
                if style > last {
                    text.extend_from_slice(b"inactive ");
                    active -= INACTIVE_FLAG;
                }
                let main = self.style_from_sub_style(active);
                text.extend_from_slice(class(main).map_or(&b""[..], |class| class.tags.to_bytes()));
                return self.returned(&text);
            }
        }
        if let Some(class) = class(style) {
            return class.tags.as_ptr();
        }
        if style >= INACTIVE_FLAG {
            let text = match class(style - INACTIVE_FLAG) {
                Some(class) => [&b"inactive "[..], class.tags.to_bytes()].concat(),
                None => Vec::new(),
            };
            return self.returned(&text);
        }
        c"".as_ptr()
    }
    fn description_of_style(&mut self, style: i32) -> *const c_char {
        if style >= self.named_styles() {
            return c"".as_ptr();
        }
        class(style).map_or(c"".as_ptr(), |class| class.description.as_ptr())
    }
    fn get_name(&mut self) -> *const c_char {
        if self.case_sensitive { c"cpp" } else { c"cppnocase" }.as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        if self.case_sensitive { SCLEX_CPP } else { SCLEX_CPPNOCASE }
    }
    fn property_get(&mut self, key: &[u8]) -> *const c_char {
        self.option_set.property_get(key)
    }
}

unsafe extern "C" fn factory_cpp() -> *mut c_void {
    into_raw(Box::new(LexerCpp::new(true)))
}

unsafe extern "C" fn factory_cpp_insensitive() -> *mut c_void {
    into_raw(Box::new(LexerCpp::new(false)))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_CPP,
    name: c"cpp",
    create: Create::Factory(factory_cpp),
    word_list_descriptions: Some(WORD_LISTS),
};

pub static MODULE_NO_CASE: LexerModule = LexerModule {
    language: SCLEX_CPPNOCASE,
    name: c"cppnocase",
    create: Create::Factory(factory_cpp_insensitive),
    word_list_descriptions: Some(WORD_LISTS),
};
