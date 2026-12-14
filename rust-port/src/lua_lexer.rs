//! Lua lexer and folder ported from LexLua.cxx.
//! Copyright Paul Winwood, Alexey Yutkin, Marcos E. Wurzius and Philippe Lhoste.
//! See ../../lexilla/License.txt.

use std::ffi::{CStr, c_char, c_void};

use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule, valid_range},
    option_set::OptionSet,
    sub_styles::{SubStyles, WordClassifier},
    support::{self, Context, Source, keyword},
    word_list::WordList,
};

const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE_COMMENT: i32 = 2;
const DOC_COMMENT: i32 = 3;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const LITERAL: i32 = 8;
const PREPROCESSOR: i32 = 9;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const STRING_EOL: i32 = 12;
const LABEL: i32 = 20;
const STRING_WS: i32 = 0x100;
const DOC_FLAG: i32 = 0x200;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;


fn word_start(ch: i32) -> bool {
    ch >= 128 || (65..=90).contains(&ch) || (97..=122).contains(&ch) || ch == 95
}

fn word(ch: i32) -> bool {
    word_start(ch) || (48..=57).contains(&ch)
}

fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}

fn blank(ch: i32) -> bool {
    matches!(ch, 9 | 32)
}

fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}

fn long_separator(context: &Context) -> i32 {
    let mut separator = 1;
    while context.relative(separator) == 61 && separator <= 254 {
        separator += 1;
    }
    if context.relative(separator) == context.ch {
        separator as i32
    } else {
        0
    }
}

fn identifier_style(words: *const c_void, classifier: *const c_void, text: &[u8]) -> i32 {
    for slot in 0..8 {
        if keyword(words, slot, text) {
            return if slot == 0 { WORD } else { 12 + slot as i32 };
        }
    }
    let substyle = support::classify(classifier, text);
    if substyle >= 0 { substyle } else { IDENTIFIER }
}

fn scan_label(context: &mut Context, words: *const c_void) {
    context.forward(1);
    let mut length = 0;
    while blank(context.relative(length)) {
        length += 1;
    }
    let first_space = length;
    if word_start(context.relative(length)) {
        let mut name = Vec::new();
        while word(context.relative(length)) {
            name.push(context.relative(length) as u8);
            length += 1;
        }
        let label_end = length;
        if !keyword(words, 0, &name) {
            while blank(context.relative(length)) {
                length += 1;
            }
            let second_space = length - label_end;
            if context.relative(length) == 58 && context.relative(length + 1) == 58 {
                context.change_state(LABEL);
                if first_space != 0 {
                    context.set_state(DEFAULT);
                    context.forward_bytes(first_space);
                }
                context.set_state(LABEL);
                context.forward_bytes(label_end - first_space);
                if second_space != 0 {
                    context.set_state(DEFAULT);
                    context.forward_bytes(second_space);
                }
                context.set_state(LABEL);
                context.forward_bytes(2);
            }
        }
    }
}

unsafe fn notex_lua_lex(
    accessor: *mut c_void,
    words: *const c_void,
    classifier: *const c_void,
    start: usize,
    length: usize,
    mut initial: i32,
) {
    let source = Source(accessor);
    let mut separator = 0;
    let mut string_space = 0;
    let mut documentation = 0;
    let line = source.line(start as isize);
    if line > 0
        && matches!(
            initial,
            DEFAULT | LITERAL | COMMENT | DOC_COMMENT | STRING | CHARACTER
        )
    {
        let state = source.line_state(line - 1);
        separator = state & 0xff;
        string_space = state & STRING_WS;
        documentation = state & DOC_FLAG;
    }
    if matches!(
        initial,
        STRING_EOL | LINE_COMMENT | DOC_COMMENT | PREPROCESSOR
    ) {
        initial = DEFAULT;
    }
    let mut context = Context::new(source, start, length, initial);
    let mut identifier_position = 0isize;
    let mut identifier_width = 0isize;
    let mut word_position = 0isize;
    let mut matched_style = IDENTIFIER;
    let mut found_goto = false;
    if start == 0 && context.matches(b"#!") {
        context.set_state(LINE_COMMENT);
    }
    while context.more {
        if context.at_line_end {
            let state = if matches!(
                context.state,
                DEFAULT | LITERAL | COMMENT | DOC_COMMENT | STRING | CHARACTER
            ) {
                documentation | string_space | separator
            } else {
                0
            };
            source.set_line_state(source.line(context.current_pos as isize), state);
        }
        if context.at_line_start && context.state == STRING {
            context.set_state(STRING);
        }
        if matches!(context.state, STRING | CHARACTER)
            && context.ch == 92
            && matches!(context.ch_next, 10 | 13)
        {
            context.forward(1);
            if context.ch == 13 && context.ch_next == 10 {
                context.forward(1);
            }
            context.forward(1);
            continue;
        }
        match context.state {
            OPERATOR => {
                if context.ch == 58 && context.ch_prev == 58 {
                    scan_label(&mut context, words);
                }
                context.set_state(DEFAULT);
            }
            NUMBER => {
                let ch = context.ch;
                if !(digit(ch)
                    || (0..128).contains(&ch) && b".-+abcdefpABCDEFP".contains(&(ch as u8)))
                    || (matches!(ch, 43 | 45) && !matches!(context.ch_prev, 101 | 69 | 112 | 80))
                {
                    context.set_state(DEFAULT);
                }
            }
            IDENTIFIER => {
                identifier_position -= identifier_width;
                if word_position > 0 {
                    word_position -= 1;
                    context.change_state(matched_style);
                    context.forward_bytes(word_position);
                    identifier_position -= word_position;
                    if identifier_position > 0 {
                        context.set_state(IDENTIFIER);
                        context.forward_bytes(identifier_position);
                    }
                } else {
                    context.forward_bytes(identifier_position);
                }
                context.set_state(DEFAULT);
                if found_goto {
                    while blank(context.ch) && !context.at_line_end {
                        context.forward(1);
                    }
                    if word_start(context.ch) {
                        context.set_state(LABEL);
                        context.forward(1);
                        while word(context.ch) {
                            context.forward(1);
                        }
                        if keyword(
                            words,
                            0,
                            &context.current(context.length_current() + 1, false),
                        ) {
                            context.change_state(WORD);
                        }
                    }
                    context.set_state(DEFAULT);
                }
            }
            LINE_COMMENT | DOC_COMMENT | PREPROCESSOR => {
                if context.at_line_end {
                    context.forward_set_state(DEFAULT);
                }
            }
            STRING | CHARACTER => {
                if string_space != 0 && !space(context.ch) {
                    string_space = 0;
                }
                let quote = if context.state == STRING { 34 } else { 39 };
                if context.ch == 92 {
                    if matches!(context.ch_next, 34 | 39 | 92) {
                        context.forward(1);
                    } else if context.ch_next == 122 {
                        context.forward(1);
                        string_space = STRING_WS;
                    }
                } else if context.ch == quote {
                    context.forward_set_state(DEFAULT);
                } else if string_space == 0 && context.at_line_end {
                    context.change_state(STRING_EOL);
                    context.forward_set_state(DEFAULT);
                }
            }
            LITERAL | COMMENT if context.ch == 93
                && long_separator(&context) == separator => {
                    context.forward(separator as isize);
                    context.forward_set_state(DEFAULT);
                }
            _ => {}
        }
        if context.state == DEFAULT {
            if digit(context.ch) || context.ch == 46 && digit(context.ch_next) {
                context.set_state(NUMBER);
                if context.ch == 48 && matches!(context.ch_next, 120 | 88) {
                    context.forward(1);
                }
            } else if word_start(context.ch) {
                let mut identifier = Vec::new();
                identifier_position = 0;
                identifier_width = context.width;
                word_position = 0;
                matched_style = IDENTIFIER;
                loop {
                    let old_position = identifier_position;
                    let mut segment = vec![context.relative(identifier_position) as u8];
                    identifier_position += 1;
                    let mut next = context.relative(identifier_position);
                    while word(next) {
                        segment.push(next as u8);
                        identifier_position += 1;
                        next = context.relative(identifier_position);
                    }
                    if keyword(words, 0, &segment) && old_position > 0 {
                        identifier_position = old_position - 1;
                        identifier.pop();
                        break;
                    }
                    identifier.extend(segment);
                    let style = identifier_style(words, classifier, &identifier);
                    if style != IDENTIFIER {
                        matched_style = style;
                        word_position = identifier_position;
                    }
                    if matched_style == WORD {
                        break;
                    }
                    if matches!(next, 46 | 58)
                        && word_start(context.relative(identifier_position + 1))
                    {
                        identifier.push(next as u8);
                        identifier_position += 1;
                    } else {
                        break;
                    }
                }
                found_goto = matched_style == WORD && identifier == b"goto";
                context.set_state(IDENTIFIER);
            } else if matches!(context.ch, 34 | 39) {
                context.set_state(if context.ch == 34 { STRING } else { CHARACTER });
                string_space = 0;
            } else if context.ch == 91 {
                separator = long_separator(&context);
                if separator == 0 {
                    context.set_state(OPERATOR);
                } else {
                    context.set_state(LITERAL);
                    context.forward(separator as isize);
                }
            } else if context.matches(b"--") {
                context.set_state(if documentation != 0 {
                    DOC_COMMENT
                } else {
                    LINE_COMMENT
                });
                if context.matches(b"--[") {
                    context.forward(2);
                    separator = long_separator(&context);
                    if separator > 0 {
                        context.change_state(COMMENT);
                        context.forward(separator as isize);
                    }
                } else if context.matches(b"---") {
                    context.set_state(DOC_COMMENT);
                    documentation = DOC_FLAG;
                } else {
                    context.forward(1);
                }
            } else if context.at_line_start && context.ch == 36 {
                context.set_state(PREPROCESSOR);
            } else if (0..128).contains(&context.ch)
                && b"*/-+()={}~[];<>,.^%:#&|".contains(&(context.ch as u8))
            {
                context.set_state(OPERATOR);
            }
            if !matches!(context.state, DEFAULT | DOC_COMMENT) {
                documentation = 0;
            }
        }
        context.forward(1);
    }
    context.complete();
}

unsafe fn notex_lua_fold(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    initial: i32,
    compact: bool,
) {
    let source = Source(accessor);
    let end = start + length;
    let mut visible = 0;
    let mut line = source.line(start as isize);
    let mut previous_level = source.level(line) & FOLD_MASK;
    let mut level = previous_level;
    let mut next_ch = source.byte(start as isize, b' ');
    let mut style = initial;
    let mut next_style = i32::from(source.style(start as isize) as u8);
    for position in start..end {
        let ch = next_ch;
        next_ch = source.byte(position as isize + 1, b' ');
        let previous_style = style;
        style = next_style;
        if position + 1 < end {
            next_style = i32::from(source.style(position as isize + 1) as u8);
        }
        let at_end = ch == b'\n' || (ch == b'\r' && next_ch != b'\n');
        if style == WORD {
            if style != previous_style && b"idferu".contains(&ch) {
                let mut word = Vec::new();
                for offset in 0..9 {
                    let ch = source.byte(position as isize + offset, b' ');
                    if !ch.is_ascii_alphanumeric() && !matches!(ch, b'.' | b'_') {
                        break;
                    }
                    word.push(ch);
                }
                match word.as_slice() {
                    b"if" | b"do" | b"function" | b"repeat" => level += 1,
                    b"end" | b"until" => level -= 1,
                    _ => {}
                }
            }
        } else if style == OPERATOR {
            if matches!(ch, b'{' | b'(') {
                level += 1;
            } else if matches!(ch, b'}' | b')') {
                level -= 1;
            }
        } else if matches!(style, LITERAL | COMMENT) {
            if previous_style != style {
                level += 1;
            } else if next_style != style {
                level -= 1;
            }
        }
        if at_end {
            let mut stored = previous_level;
            if visible == 0 && compact {
                stored |= FOLD_WHITE;
            }
            if level > previous_level && visible > 0 {
                stored |= FOLD_HEADER;
            }
            if source.level(line) != stored {
                source.set_level(line, stored);
            }
            line += 1;
            previous_level = level;
            visible = 0;
        }
        if !space(i32::from(ch)) {
            visible += 1;
        }
    }
    let flags = source.level(line) & !FOLD_MASK;
    source.set_level(line, previous_level | flags);
}

const WORD_LISTS: &[&CStr] = &[
    c"Keywords",
    c"Basic functions",
    c"String, (table) & math functions",
    c"(coroutines), I/O & system facilities",
    c"user1",
    c"user2",
    c"user3",
    c"user4",
];

const STYLE_SUBABLE: &[u8] = &[IDENTIFIER as u8];

static LEXICAL_CLASSES: [LexicalClass; 21] = [
    LexicalClass::new(0, c"SCE_LUA_DEFAULT", c"default", c"White space: Visible only in View Whitespace mode (or if it has a back colour)"),
    LexicalClass::new(1, c"SCE_LUA_COMMENT", c"comment", c"Block comment (Lua 5.0)"),
    LexicalClass::new(2, c"SCE_LUA_COMMENTLINE", c"comment line", c"Line comment"),
    LexicalClass::new(3, c"SCE_LUA_COMMENTDOC", c"comment documentation", c"Doc comment"),
    LexicalClass::new(4, c"SCE_LUA_NUMBER", c"literal numeric", c"Number"),
    LexicalClass::new(5, c"SCE_LUA_WORD", c"keyword", c"Keyword"),
    LexicalClass::new(6, c"SCE_LUA_STRING", c"literal string", c"(Double quoted) String"),
    LexicalClass::new(7, c"SCE_LUA_CHARACTER", c"literal string character", c"Character (Single quoted string)"),
    LexicalClass::new(8, c"SCE_LUA_LITERALSTRING", c"literal string", c"Literal string"),
    LexicalClass::new(9, c"SCE_LUA_PREPROCESSOR", c"preprocessor", c"Preprocessor (obsolete in Lua 4.0 and up)"),
    LexicalClass::new(10, c"SCE_LUA_OPERATOR", c"operator", c"Operators"),
    LexicalClass::new(11, c"SCE_LUA_IDENTIFIER", c"identifier", c"Identifier (everything else...)"),
    LexicalClass::new(12, c"SCE_LUA_STRINGEOL", c"error literal string", c"End of line where string is not closed"),
    LexicalClass::new(13, c"SCE_LUA_WORD2", c"identifier", c"Other keywords"),
    LexicalClass::new(14, c"SCE_LUA_WORD3", c"identifier", c"Other keywords"),
    LexicalClass::new(15, c"SCE_LUA_WORD4", c"identifier", c"Other keywords"),
    LexicalClass::new(16, c"SCE_LUA_WORD5", c"identifier", c"Other keywords"),
    LexicalClass::new(17, c"SCE_LUA_WORD6", c"identifier", c"Other keywords"),
    LexicalClass::new(18, c"SCE_LUA_WORD7", c"identifier", c"Other keywords"),
    LexicalClass::new(19, c"SCE_LUA_WORD8", c"identifier", c"Other keywords"),
    LexicalClass::new(20, c"SCE_LUA_LABEL", c"label", c"Labels"),
];

struct Options {
    fold_compact: bool,
}

/// Lexilla's `LexerLua`.
struct LexerLua {
    keywords: [WordList; 8],
    options: Options,
    option_set: OptionSet<Options>,
    sub_styles: SubStyles,
}

impl LexerLua {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: std::array::from_fn(|_| WordList::default()),
            options: Options { fold_compact: true },
            option_set,
            sub_styles: SubStyles::new(STYLE_SUBABLE),
        }
    }
}

impl Lexer for LexerLua {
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
        if !valid_range(start, length, source.length()) {
            return;
        }
        let words: [*const WordList; 8] = std::array::from_fn(|n| &self.keywords[n] as *const WordList);
        let classifier: *const WordClassifier = self.sub_styles.classifier(IDENTIFIER);
        unsafe {
            notex_lua_lex(
                Source::of(&mut source).0,
                words.as_ptr().cast(),
                classifier.cast(),
                start,
                length as usize,
                init_style,
            )
        }
    }
    fn fold(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        if !valid_range(start, length, source.length()) {
            return;
        }
        unsafe {
            notex_lua_fold(
                Source::of(&mut source).0,
                start,
                length as usize,
                init_style,
                self.options.fold_compact,
            )
        }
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
        c"lua".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_LUA
    }
}

const SCLEX_LUA: i32 = 15;

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerLua::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_LUA,
    name: c"lua",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
