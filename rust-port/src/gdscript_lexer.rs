//! GDScript styling and folding from LexGDScript.cxx.
//! Copyright Neil Hodgson and contributors. See ../../lexilla/License.txt.

use crate::lexlib::support;

use std::ffi::c_void;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const STRING: i32 = 3;
const CHARACTER: i32 = 4;
const WORD: i32 = 5;
const TRIPLE: i32 = 6;
const TRIPLE_DOUBLE: i32 = 7;
const CLASS: i32 = 8;
const FUNCTION: i32 = 9;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const COMMENT_BLOCK: i32 = 12;
const STRING_EOL: i32 = 13;
const WORD2: i32 = 14;
const ANNOTATION: i32 = 15;
const NODE_PATH: i32 = 16;
const FOLD_MASK: i32 = 0xfff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;

unsafe fn notex_gdscript_substyle(classifier: *const c_void, text: *const u8, length: usize) -> i32 {
    support::classify(classifier, unsafe { std::slice::from_raw_parts(text, length) })
}

#[derive(Clone, Copy, PartialEq)]
enum LastKeyword {
    Other,
    Class,
    Function,
    Extends,
}

fn ascii_word(ch: i32) -> bool {
    (0..128).contains(&ch)
        && ((ch as u8).is_ascii_alphanumeric() || ch == b'_' as i32 || ch == b'.' as i32)
}

fn word(ch: i32, unicode: bool) -> bool {
    if ch < 128 {
        ascii_word(ch)
    } else {
        unicode && support::xid_continue(ch)
    }
}

fn start_word(ch: i32, unicode: bool) -> bool {
    if ch < 128 {
        ch >= 0 && ((ch as u8).is_ascii_alphabetic() || ch == b'_' as i32)
    } else {
        unicode && support::xid_start(ch)
    }
}

fn node_word(ch: i32, unicode: bool) -> bool {
    if ch < 128 {
        ch >= 0 && ((ch as u8).is_ascii_alphanumeric() || b"_/%".contains(&(ch as u8)))
    } else {
        unicode && support::xid_continue(ch)
    }
}

fn triple(style: i32) -> bool {
    matches!(style, TRIPLE | TRIPLE_DOUBLE)
}
fn single(style: i32) -> bool {
    matches!(style, STRING | CHARACTER)
}
fn quote(style: i32) -> i32 {
    match style {
        CHARACTER | TRIPLE => b'\'' as i32,
        STRING | TRIPLE_DOUBLE => b'"' as i32,
        _ => 0,
    }
}
fn digit(ch: i32) -> bool {
    (b'0' as i32..=b'9' as i32).contains(&ch)
}
fn blank(ch: i32) -> bool {
    ch == b' ' as i32 || ch == b'\t' as i32
}

unsafe extern "C-unwind" fn comment_leader(raw: *mut c_void, pos: isize, length: isize) -> bool {
    length > 0 && Source(raw).byte(pos, b' ') == b'#'
}

fn first_nonwhite(source: Source, pos: usize) -> bool {
    let start = source.line_start(source.line(pos as isize));
    (start..pos as isize).all(|at| matches!(source.byte(at, b' '), b' ' | b'\t'))
}

fn process_end(sc: &mut Context, continued: &mut bool, over_newline: bool) {
    if sc.state == DEFAULT || triple(sc.state) {
        sc.set_state(sc.state);
    }
    if single(sc.state) {
        if *continued || over_newline {
            *continued = false;
        } else {
            sc.change_state(STRING_EOL);
            sc.forward_set_state(DEFAULT);
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "The lexer class passes its options and word lists as the original adapter call did")]
unsafe fn notex_gdscript_lex(
    raw: *mut c_void,
    words: *const c_void,
    classifier: *const c_void,
    mut start: usize,
    length: usize,
    mut init: i32,
    flags: u32,
    whinge: i32,
) {
    let source = Source(raw);
    let end = start + length;
    let mut line = source.line(start as isize);
    if start > 0 {
        if line > 0 {
            line -= 1;
            while line > 0 {
                let style = source.style(source.line_start(line) - 1);
                if matches!(style, STRING | CHARACTER | STRING_EOL) {
                    line -= 1;
                } else {
                    break;
                }
            }
            start = source.line_start(line) as usize;
        }
        init = if start == 0 {
            DEFAULT
        } else {
            source.style(start as isize - 1)
        };
    }
    init &= 31;
    if init == STRING_EOL {
        init = DEFAULT;
    }
    let mut last = LastKeyword::Other;
    let _ = source.indent_with_callback(line, comment_leader);
    let mut base_number = false;
    let mut sc = Context::new(source, start, end - start, init);
    let mut indent_good = true;
    let mut indicator_start = sc.current_pos as isize;
    let mut continued = false;
    let mut percent_node = false;
    let mut node_string = DEFAULT;
    let unicode = flags & 8 != 0;
    while sc.more {
        if sc.at_line_start {
            let space = source.indent_with_callback(line, comment_leader).1;
            indent_good = match whinge {
                1 => space & 8 == 0,
                2 => space & 4 == 0,
                3 => space & 1 == 0,
                4 => space & 2 == 0,
                _ => true,
            };
            if !indent_good {
                source.indicator(indicator_start, sc.current_pos as isize, 1, 0);
                indicator_start = sc.current_pos as isize;
            }
        }
        if sc.at_line_end {
            percent_node = false;
            process_end(&mut sc, &mut continued, flags & 2 != 0);
            line += 1;
            if !sc.more {
                break;
            }
        }
        let mut check_end = false;
        match sc.state {
            OPERATOR => {
                last = LastKeyword::Other;
                sc.set_state(DEFAULT);
            }
            NUMBER => {
                if !ascii_word(sc.ch)
                    && !(!base_number && matches!(sc.ch, 43 | 45) && matches!(sc.ch_prev, 69 | 101))
                {
                    sc.set_state(DEFAULT);
                }
            }
            IDENTIFIER => {
                if sc.ch == b'.' as i32 || !word(sc.ch, unicode) {
                    let token = sc.current(100, false);
                    let style = if keyword(words, 0, &token) {
                        WORD
                    } else if last == LastKeyword::Class {
                        CLASS
                    } else if last == LastKeyword::Function {
                        FUNCTION
                    } else if keyword(words, 1, &token) {
                        let pos = source.segment() as isize - 1;
                        if flags & 4 == 0 || pos < 0 || source.byte(pos, 0) != b'.' {
                            WORD2
                        } else {
                            IDENTIFIER
                        }
                    } else {
                        let sub = unsafe {
                            notex_gdscript_substyle(classifier, token.as_ptr(), token.len())
                        };
                        if sub >= 0 { sub } else { IDENTIFIER }
                    };
                    sc.change_state(style);
                    sc.set_state(DEFAULT);
                    last = if style == WORD {
                        match token.as_slice() {
                            b"class" => LastKeyword::Class,
                            b"func" => LastKeyword::Function,
                            b"extends" => LastKeyword::Extends,
                            _ => LastKeyword::Other,
                        }
                    } else {
                        LastKeyword::Other
                    };
                }
            }
            COMMENT | COMMENT_BLOCK => {
                if matches!(sc.ch, 10 | 13) {
                    sc.set_state(DEFAULT);
                }
            }
            ANNOTATION => {
                if !start_word(sc.ch, unicode) {
                    sc.set_state(DEFAULT);
                }
            }
            NODE_PATH => {
                if node_string != DEFAULT {
                    if sc.ch == quote(node_string) {
                        node_string = DEFAULT;
                    }
                } else if matches!(sc.ch, 34 | 39) {
                    node_string = if sc.ch == 34 { STRING } else { CHARACTER };
                } else if !node_word(sc.ch, unicode) {
                    sc.set_state(DEFAULT);
                }
            }
            STRING | CHARACTER => {
                if sc.ch == b'\\' as i32 {
                    if sc.ch_next == 13 && sc.relative(2) == 10 {
                        sc.forward(1);
                    }
                    if matches!(sc.ch_next, 10 | 13) {
                        continued = true;
                    } else {
                        sc.forward(1);
                    }
                } else if sc.ch == quote(sc.state) {
                    sc.forward_set_state(DEFAULT);
                    check_end = true;
                }
            }
            TRIPLE | TRIPLE_DOUBLE => {
                if sc.ch == b'\\' as i32 {
                    sc.forward(1);
                } else if sc.matches(if sc.state == TRIPLE {
                    b"'''"
                } else {
                    b"\"\"\""
                }) {
                    sc.forward(2);
                    sc.forward_set_state(DEFAULT);
                    check_end = true;
                }
            }
            _ => {}
        }
        if !indent_good && !blank(sc.ch) {
            source.indicator(indicator_start, sc.current_pos as isize, 1, 1);
            indicator_start = sc.current_pos as isize;
            indent_good = true;
        }
        if check_end && sc.at_line_end {
            process_end(&mut sc, &mut continued, flags & 2 != 0);
            line += 1;
            let _ = source.indent_with_callback(line, comment_leader);
            if !sc.more {
                break;
            }
        }
        if sc.state == DEFAULT {
            if digit(sc.ch) || (sc.ch == b'.' as i32 && digit(sc.ch_next)) {
                if sc.ch == 48 && matches!(sc.ch_next, 88 | 120) {
                    base_number = true;
                    sc.set_state(NUMBER);
                } else if sc.ch == 48 && matches!(sc.ch_next, 79 | 111 | 66 | 98) {
                    if flags & 1 != 0 {
                        base_number = true;
                        sc.set_state(NUMBER);
                    } else {
                        sc.set_state(NUMBER);
                        sc.forward_set_state(IDENTIFIER);
                    }
                } else {
                    base_number = false;
                    sc.set_state(NUMBER);
                }
            } else if sc.ch == b'$' as i32
                || (sc.ch == b'%' as i32
                    && (percent_node || first_nonwhite(source, sc.current_pos)))
            {
                percent_node = false;
                sc.set_state(NODE_PATH);
            } else if support::operator(sc.ch) || sc.ch == b'`' as i32 {
                percent_node = !matches!(sc.ch, 41 | 93 | 125);
                sc.set_state(OPERATOR);
            } else if sc.ch == b'#' as i32 {
                let style = if sc.ch_next == b'#' as i32 {
                    COMMENT_BLOCK
                } else {
                    COMMENT
                };
                sc.set_state(style);
            } else if sc.ch == b'@' as i32 {
                let style = if first_nonwhite(source, sc.current_pos) {
                    ANNOTATION
                } else {
                    OPERATOR
                };
                sc.set_state(style);
            } else if matches!(sc.ch, 34 | 39) {
                let pos = sc.current_pos as isize;
                let ch = source.byte(pos, b' ');
                let triple_quote =
                    source.byte(pos + 1, b' ') == ch && source.byte(pos + 2, b' ') == ch;
                let next = sc.current_pos + if triple_quote { 3 } else { 1 };
                let style = match (ch, triple_quote) {
                    (b'"', true) => TRIPLE_DOUBLE,
                    (b'\'', true) => TRIPLE,
                    (b'"', false) => STRING,
                    _ => CHARACTER,
                };
                sc.set_state(style);
                while next > sc.current_pos + 1 && sc.more {
                    sc.forward(1);
                }
            } else if start_word(sc.ch, unicode) {
                sc.set_state(IDENTIFIER);
            }
        }
        sc.forward(1);
    }
    source.indicator(indicator_start, sc.current_pos as isize, 1, 0);
    sc.complete();
}

fn comment(source: Source, line: isize) -> bool {
    for pos in source.line_start(line)..source.line_start(line + 1) - 1 {
        match source.byte(pos, b' ') {
            b'#' => return true,
            b' ' | b'\t' => {}
            _ => return false,
        }
    }
    false
}

fn quote_line(source: Source, line: isize) -> bool {
    triple(source.style(source.line_start(line)) & 31)
}

unsafe fn notex_gdscript_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    flags: u32,
) {
    let source = Source(raw);
    let end = (start + length) as isize;
    let max_line = source.line(if end == source.length() as isize {
        end
    } else {
        end - 1
    });
    let doc_lines = source.line(source.length() as isize);
    let mut line = source.line(start as isize);
    let mut indent = source.indent(line);
    while line > 0 {
        line -= 1;
        indent = source.indent(line);
        if indent & FOLD_WHITE == 0 && !comment(source, line) && !quote_line(source, line) {
            break;
        }
    }
    let mut current_level = indent & FOLD_MASK;
    let previous_style = if line >= 1 {
        source.style(source.line_start(line) - 1) & 31
    } else {
        DEFAULT
    };
    let mut previous_quote = flags & 1 != 0 && triple(previous_style);
    while line <= doc_lines && (line <= max_line || previous_quote) {
        let mut level = indent;
        let mut next = line + 1;
        let mut next_indent = indent;
        let next_quote = if next <= doc_lines {
            next_indent = source.indent(next);
            let at = source.line_start(next);
            let at = if at == source.length() as isize {
                at - 1
            } else {
                at
            };
            flags & 1 != 0 && triple(source.style(at) & 31)
        } else {
            false
        };
        if !next_quote || !previous_quote {
            current_level = indent & FOLD_MASK;
        }
        if next_quote {
            next_indent = current_level;
        }
        if next_indent & FOLD_WHITE != 0 {
            next_indent = FOLD_WHITE | current_level;
        }
        if next_quote && !previous_quote {
            level |= FOLD_HEADER;
        } else if next_quote || previous_quote {
            level += 1;
        }
        let mut min_comment = current_level;
        while !next_quote
            && next < doc_lines
            && (next_indent & FOLD_WHITE != 0 || comment(source, next))
        {
            if comment(source, next) && next_indent < min_comment {
                min_comment = next_indent;
            }
            next += 1;
            next_indent = source.indent(next);
        }
        let after = if next < doc_lines {
            next_indent & FOLD_MASK
        } else {
            min_comment
        };
        let before = current_level.max(after);
        let mut skip = next;
        let mut skipped_level = after;
        loop {
            skip -= 1;
            if skip <= line {
                break;
            }
            let skipped = source.indent(skip);
            if flags & 2 != 0 {
                if skipped & FOLD_MASK > after {
                    skipped_level = before;
                }
                source.set_level(skip, skipped_level | (skipped & FOLD_WHITE));
            } else {
                if skipped & FOLD_MASK > after
                    && skipped & FOLD_WHITE == 0
                    && !comment(source, skip)
                {
                    skipped_level = before;
                }
                source.set_level(skip, skipped_level);
            }
        }
        if !next_quote && indent & FOLD_WHITE == 0 && indent & FOLD_MASK < next_indent & FOLD_MASK {
            level |= FOLD_HEADER;
        }
        previous_quote = next_quote;
        source.set_level(
            line,
            if flags & 2 != 0 {
                level
            } else {
                level & !FOLD_WHITE
            },
        );
        indent = next_indent;
        line = next;
    }
}

use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule},
    option_set::OptionSet,
    sub_styles::{SubStyles, WordClassifier},
    word_list::WordList,
};
use std::ffi::{CStr, c_char};

const SCLEX_GDSCRIPT: i32 = 135;
const SC_LINE_END_TYPE_UNICODE: i32 = 1;

const WORD_LISTS: &[&CStr] = &[
    c"Keywords",
    c"Highlighted identifiers",
];

const STYLE_SUBABLE: &[u8] = &[IDENTIFIER as u8];

static LEXICAL_CLASSES: [LexicalClass; 17] = [
    LexicalClass::new(0, c"SCE_GD_DEFAULT", c"default", c"White space"),
    LexicalClass::new(1, c"SCE_GD_COMMENTLINE", c"comment line", c"Comment"),
    LexicalClass::new(2, c"SCE_GD_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(3, c"SCE_GD_STRING", c"literal string", c"String"),
    LexicalClass::new(4, c"SCE_GD_CHARACTER", c"literal string", c"Single quoted string"),
    LexicalClass::new(5, c"SCE_GD_WORD", c"keyword", c"Keyword"),
    LexicalClass::new(6, c"SCE_GD_TRIPLE", c"literal string", c"Triple quotes"),
    LexicalClass::new(7, c"SCE_GD_TRIPLEDOUBLE", c"literal string", c"Triple double quotes"),
    LexicalClass::new(8, c"SCE_GD_CLASSNAME", c"identifier", c"Class name definition"),
    LexicalClass::new(9, c"SCE_GD_FUNCNAME", c"identifier", c"Function or method name definition"),
    LexicalClass::new(10, c"SCE_GD_OPERATOR", c"operator", c"Operators"),
    LexicalClass::new(11, c"SCE_GD_IDENTIFIER", c"identifier", c"Identifiers"),
    LexicalClass::new(12, c"SCE_GD_COMMENTBLOCK", c"comment", c"Comment-blocks"),
    LexicalClass::new(13, c"SCE_GD_STRINGEOL", c"error literal string", c"End of line where string is not closed"),
    LexicalClass::new(14, c"SCE_GD_WORD2", c"identifier", c"Highlighted identifiers"),
    LexicalClass::new(15, c"SCE_GD_ANNOTATION", c"annotation", c"Annotations"),
    LexicalClass::new(16, c"SCE_GD_NODEPATH", c"path", c"Node path"),
];

struct Options {
    whinge_level: i32,
    base2or8_literals: bool,
    strings_over_newline: bool,
    keywords2_no_sub_identifiers: bool,
    fold: bool,
    fold_quotes: bool,
    fold_compact: bool,
    unicode_identifiers: bool,
}

/// Lexilla's `LexerGDScript`. The word lists are keywords and keywords2.
struct LexerGDScript {
    keywords: [WordList; 2],
    options: Options,
    option_set: OptionSet<Options>,
    sub_styles: SubStyles,
}

impl LexerGDScript {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_int("lexer.gdscript.whinge.level", |options: &mut Options| &mut options.whinge_level, "For GDScript code, checks whether indenting is consistent. The default, 0 turns off indentation checking, 1 checks whether each line is potentially inconsistent with the previous line, 2 checks whether any space characters occur before a tab character in the indentation, 3 checks whether any spaces are in the indentation, and 4 checks for any tab characters in the indentation. 1 is a good level to use.");
        option_set.define_bool("lexer.gdscript.literals.binary", |options: &mut Options| &mut options.base2or8_literals, "Set to 0 to not recognise binary and octal literals: 0b1011 0o712.");
        option_set.define_bool("lexer.gdscript.strings.over.newline", |options: &mut Options| &mut options.strings_over_newline, "Set to 1 to allow strings to span newline characters.");
        option_set.define_bool("lexer.gdscript.keywords2.no.sub.identifiers", |options: &mut Options| &mut options.keywords2_no_sub_identifiers, "When enabled, it will not style keywords2 items that are used as a sub-identifier. Example: when set, will not highlight \"foo.open\" when \"open\" is a keywords2 item.");
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.gdscript.quotes", |options: &mut Options| &mut options.fold_quotes, "This option enables folding multi-line quoted strings when using the GDScript lexer.");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_bool("lexer.gdscript.unicode.identifiers", |options: &mut Options| &mut options.unicode_identifiers, "Set to 0 to not recognise Unicode identifiers.");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: std::array::from_fn(|_| WordList::default()),
            options: Options {
                whinge_level: 0,
                base2or8_literals: true,
                strings_over_newline: false,
                keywords2_no_sub_identifiers: false,
                fold: false,
                fold_quotes: false,
                fold_compact: false,
                unicode_identifiers: true,
            },
            option_set,
            sub_styles: SubStyles::new(STYLE_SUBABLE),
        }
    }
}

impl Lexer for LexerGDScript {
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
        let words: [*const WordList; 2] = std::array::from_fn(|n| &self.keywords[n] as *const WordList);
        let options = &self.options;
        let flags = (if options.base2or8_literals { 1 } else { 0 })
            | (if options.strings_over_newline { 2 } else { 0 })
            | (if options.keywords2_no_sub_identifiers { 4 } else { 0 })
            | (if options.unicode_identifiers { 8 } else { 0 });
        let classifier: *const WordClassifier = self.sub_styles.classifier(IDENTIFIER);
        unsafe {
            notex_gdscript_lex(
                Source::of(&mut source).0,
                words.as_ptr().cast(),
                classifier.cast(),
                start,
                length as usize,
                init_style,
                flags,
                options.whinge_level,
            )
        }
    }
    fn fold(&mut self, start: usize, length: Position, _init_style: i32, document: *mut IDocument) {
        if !self.options.fold {
            return;
        }
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let flags = (if self.options.fold_quotes { 1 } else { 0 }) | (if self.options.fold_compact { 2 } else { 0 });
        unsafe { notex_gdscript_fold(Source::of(&mut source).0, start, length as usize, flags) }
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
        self.sub_styles.base_style(sub_style)
    }
    fn primary_style_from_style(&mut self, style: i32) -> i32 {
        style
    }
    fn free_sub_styles(&mut self) {
        self.sub_styles.free();
    }
    fn set_identifiers(&mut self, style: i32, identifiers: Option<&[u8]>) {
        self.sub_styles.set_identifiers(style, identifiers, false);
    }
    fn distance_to_secondary_styles(&mut self) -> i32 {
        0
    }
    fn get_sub_style_bases(&mut self) -> *const c_char {
        self.sub_styles.bases()
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"gdscript".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_GDSCRIPT
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerGDScript::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_GDSCRIPT,
    name: c"gdscript",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
