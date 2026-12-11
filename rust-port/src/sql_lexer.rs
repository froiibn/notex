//! SQL/PLSQL lexical, quote-complement and fold-state logic from LexSQL.cxx.
//! Copyright Neil Hodgson and Jerome Laforge. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword, operator};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const LINE: i32 = 2;
const DOC: i32 = 3;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const SQLPLUS: i32 = 8;
const PROMPT: i32 = 9;
const OPERATOR: i32 = 10;
const IDENTIFIER: i32 = 11;
const SQL_COMMENT: i32 = 13;
const LINE_DOC: i32 = 15;
const WORD2: i32 = 16;
const DOC_KEY: i32 = 17;
const DOC_ERROR: i32 = 18;
const QUOTED_ID: i32 = 23;
const QOPERATOR: i32 = 24;
const CASES: u32 = 0x1ff;
const SELECT: u32 = 0x200;
const CASE_WITHOUT_WHEN: u32 = 0x400;
const MERGE: u32 = 0x800;
const DECLARE: u32 = 0x1000;
const EXCEPTION: u32 = 0x2000;
const CONDITION: u32 = 0x4000;
const IGNORE_WHEN: u32 = 0x8000;
const CREATE: u32 = 0x10000;
const VIEW: u32 = 0x20000;
const VIEW_AS: u32 = 0x40000;
#[derive(Default)]
struct Sparse(Vec<(isize, i32)>);
impl Sparse {
    fn delete(&mut self, line: isize) {
        let index = self.0.partition_point(|entry| entry.0 < line);
        self.0.truncate(index)
    }
    fn value(&self, line: isize) -> i32 {
        let index = self.0.partition_point(|entry| entry.0 <= line);
        if index == 0 { 0 } else { self.0[index - 1].1 }
    }
    fn set(&mut self, line: isize, value: i32) {
        self.delete(line);
        if self.0.last().is_none_or(|entry| entry.1 != value) {
            self.0.push((line, value))
        }
    }
}
#[derive(Default)]
struct State {
    sql: Sparse,
    quotes: Sparse,
}
/// `words[3]->InListAbbreviated(text, '~')` with the text read as a C string.
unsafe fn notex_sql_abbreviated(words: *const c_void, text: *const u8, length: usize) -> bool {
    support::keyword_abbreviated(words, 3, unsafe { std::slice::from_raw_parts(text, length) }, b'~')
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn word(ch: i32, dotted: bool) -> bool {
    alpha(ch) || digit(ch) || ch == 95 || dotted && ch == 46
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn doxy(ch: i32) -> bool {
    (97..=122).contains(&ch) || matches!(ch, 36 | 64 | 92 | 38 | 60 | 62 | 35 | 123 | 125 | 91 | 93)
}
fn stream(style: i32) -> bool {
    matches!(style, COMMENT | DOC | DOC_KEY | DOC_ERROR)
}
fn comment(style: i32) -> bool {
    stream(style) || matches!(style, LINE | LINE_DOC)
}
unsafe fn notex_sql_lex(
    raw: *mut c_void,
    state: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
    flags: u32,
) {
    let source = Source(raw);
    let memory = unsafe { &mut *state.cast::<State>() };
    let mut sc = Context::new(source, start, length, initial);
    let mut before_doc = DEFAULT;
    memory.quotes.delete(sc.current_line);
    let mut complement = memory.quotes.value(sc.current_line);
    let dotted = flags & 8 != 0;
    let escapes = flags & 4 != 0;
    while sc.more {
        match sc.state {
            OPERATOR => sc.set_state(DEFAULT),
            NUMBER => {
                if !(digit(sc.ch)
                    || matches!(sc.ch, 69 | 101 | 46)
                    || matches!(sc.ch, 43 | 45) && matches!(sc.ch_prev, 69 | 101))
                {
                    sc.set_state(DEFAULT)
                }
            }
            IDENTIFIER => {
                if !word(sc.ch, dotted) {
                    let text = sc.current(1000, true);
                    let mut next = DEFAULT;
                    if keyword(words, 0, &text) {
                        sc.change_state(WORD)
                    } else if keyword(words, 1, &text) {
                        sc.change_state(WORD2)
                    } else if unsafe { notex_sql_abbreviated(words, text.as_ptr(), text.len()) } {
                        sc.change_state(SQLPLUS);
                        if text.starts_with(b"rem") {
                            next = SQL_COMMENT
                        } else if text.starts_with(b"pro") {
                            next = PROMPT
                        }
                    } else {
                        for slot in 4..8 {
                            if keyword(words, slot, &text) {
                                sc.change_state(19 + slot as i32 - 4);
                                break;
                            }
                        }
                    }
                    sc.set_state(next)
                }
            }
            QUOTED_ID => {
                if sc.ch == 96 {
                    if sc.ch_next == 96 {
                        sc.forward(1)
                    } else {
                        sc.forward_set_state(DEFAULT)
                    }
                }
            }
            COMMENT => {
                if sc.matches(b"*/") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT)
                }
            }
            DOC => {
                if sc.matches(b"*/") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT)
                } else if matches!(sc.ch, 64 | 92)
                    && (space(sc.ch_prev) || sc.ch_prev == 42)
                    && !space(sc.ch_next)
                {
                    before_doc = DOC;
                    sc.set_state(DOC_KEY)
                }
            }
            LINE | LINE_DOC | SQL_COMMENT | PROMPT => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT)
                }
            }
            DOC_KEY => {
                if before_doc == DOC && sc.matches(b"*/") {
                    sc.change_state(DOC_ERROR);
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT)
                } else if !doxy(sc.ch) {
                    let text = sc.current(100, true);
                    if !space(sc.ch) || !keyword(words, 2, text.get(1..).unwrap_or_default()) {
                        sc.change_state(DOC_ERROR)
                    }
                    sc.set_state(before_doc)
                }
            }
            CHARACTER | STRING => {
                if escapes && sc.ch == 92 {
                    sc.forward(1)
                } else if sc.ch == if sc.state == CHARACTER { 39 } else { 34 } {
                    if sc.ch_next == sc.ch {
                        sc.forward(1)
                    } else {
                        sc.forward_set_state(DEFAULT)
                    }
                }
            }
            QOPERATOR
                if sc.ch == complement && sc.ch_next == 39 => {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT);
                    memory.quotes.delete(sc.current_line)
                }
            _ => {}
        }
        if sc.state == DEFAULT {
            if matches!(sc.ch, 81 | 113) && sc.ch_next == 39 {
                sc.set_state(QOPERATOR);
                sc.forward(1);
                complement = match sc.ch_next {
                    60 => 62,
                    40 => 41,
                    123 => 125,
                    91 => 93,
                    other => other,
                };
                memory.quotes.set(sc.current_line, complement)
            } else if digit(sc.ch)
                || sc.ch == 46 && digit(sc.ch_next)
                || matches!(sc.ch, 43 | 45) && digit(sc.ch_next) && !digit(sc.ch_prev)
            {
                sc.set_state(NUMBER)
            } else if alpha(sc.ch) || sc.ch == 95 {
                sc.set_state(IDENTIFIER)
            } else if sc.ch == 96 && flags & 1 != 0 {
                sc.set_state(QUOTED_ID)
            } else if sc.matches(b"/*") {
                sc.set_state(if sc.matches(b"/**") || sc.matches(b"/*!") {
                    DOC
                } else {
                    COMMENT
                });
                sc.forward(1)
            } else if sc.matches(b"--") {
                sc.set_state(LINE)
            } else if sc.ch == 35 && flags & 2 != 0 {
                sc.set_state(LINE_DOC)
            } else if sc.ch == 39 {
                sc.set_state(CHARACTER)
            } else if sc.ch == 34 {
                sc.set_state(STRING)
            } else if operator(sc.ch) {
                sc.set_state(OPERATOR)
            }
        }
        sc.forward(1)
    }
    sc.complete();
}
fn comment_line(source: Source, line: isize) -> bool {
    let start = source.line_start(line);
    let end = source.line_start(line + 1) - 1;
    for pos in start..end - 1 {
        if source.style(pos) == LINE && source.matches(pos, b"--") {
            return true;
        } else if !matches!(source.byte(pos, b' '), b' ' | b'\t') {
            return false;
        }
    }
    false
}
unsafe fn notex_sql_fold(
    raw: *mut c_void,
    state: *mut c_void,
    mut start: usize,
    length: usize,
    initial: i32,
    flags: u32,
) {
    let source = Source(raw);
    let memory = unsafe { &mut *state.cast::<State>() };
    let mut end = start + length;
    let mut visible = 0;
    let mut line = source.line(start as isize);
    let mut current = 0x400;
    let only_begin = flags & 8 != 0;
    let at_else = flags & 1 != 0;
    let fold_comment = flags & 2 != 0;
    let compact = flags & 4 != 0;
    if line > 0 {
        let mut last_newline = -1;
        while start > 0 {
            start -= 1;
            if start == 0 {
                break;
            }
            let pos = start as isize;
            let ch = source.byte(pos, b' ');
            if ch == b'\n' || ch == b'\r' && source.byte(pos + 1, b' ') != b'\n' {
                last_newline = pos
            } else if ch == b';' && source.style(pos) == OPERATOR {
                let clear = (pos + 1..last_newline)
                    .all(|cursor| comment(source.style(cursor)) || source.style(cursor) == DEFAULT);
                if clear {
                    start = (last_newline + 1) as usize;
                    break;
                }
            }
        }
        line = source.line(start as isize);
        if line > 0 {
            current = source.level(line - 1) >> 16
        }
    }
    while end < source.length() {
        if source.byte(end as isize, b' ') == b';' {
            break;
        }
        end += 1
    }
    let mut next = current;
    let mut style = initial;
    let mut end_found = false;
    let mut ignored = false;
    let mut statement = false;
    let mut sql = if only_begin {
        0
    } else {
        memory.sql.value(line) as u32
    };
    for i in start..end {
        let pos = i as isize;
        let ch = source.byte(pos, b' ');
        let following = source.byte(pos + 1, b' ');
        let old = style;
        style = source.style(pos);
        let next_style = source.style(pos + 1);
        let eol = ch == b'\n' || ch == b'\r' && following != b'\n';
        if eol || !comment(style) && ch == b';' {
            if end_found {
                sql &= !EXCEPTION
            }
            end_found = false;
            ignored = false
        }
        if !comment(style) && ch == b';' {
            if sql & MERGE != 0 {
                if sql & CASE_WITHOUT_WHEN == 0 {
                    next -= 1
                }
                sql &= !MERGE;
                next -= 1
            }
            sql &= !SELECT;
            if sql & CREATE != 0 {
                if sql & VIEW != 0 {
                    if sql & VIEW_AS != 0 {
                        next -= 1;
                        sql &= !VIEW_AS
                    }
                    sql &= !VIEW
                }
                sql &= !CREATE
            }
        }
        if ch == b':' && following == b'=' && !comment(style) {
            sql |= SELECT
        }
        if fold_comment && stream(style) {
            if !stream(old) {
                next += 1
            } else if !stream(next_style) && !eol {
                next -= 1
            }
        }
        if fold_comment && style == LINE && ch == b'-' && following == b'-' {
            let second = source.byte(pos + 2, b' ');
            let third = source.byte(pos + 3, b' ');
            if second == b'{' || third == b'{' {
                next += 1
            } else if second == b'}' || third == b'}' {
                next -= 1
            }
        }
        if fold_comment && eol && comment_line(source, line) {
            if !comment_line(source, line - 1) && comment_line(source, line + 1) {
                next += 1
            } else if comment_line(source, line - 1) && !comment_line(source, line + 1) {
                next -= 1
            }
        }
        if style == OPERATOR {
            if ch == b'(' {
                if current > next {
                    current -= 1
                }
                next += 1
            } else if ch == b')' {
                next -= 1
            } else if !only_begin && ch == b';' {
                sql &= !IGNORE_WHEN
            }
        }
        if style == WORD && old != WORD {
            let mut text = Vec::new();
            for offset in 0..10 {
                let ch = source.byte(pos + offset, b' ');
                if !word(i32::from(ch), true) {
                    break;
                }
                text.push(ch.to_ascii_lowercase())
            }
            if text.len() == 10 {
                text.clear()
            }
            match text.as_slice() {
                b"select" if !only_begin => sql |= SELECT,
                b"if" => {
                    if end_found {
                        end_found = false;
                        if only_begin && !ignored {
                            next += 1
                        }
                    } else {
                        if !only_begin {
                            sql |= CONDITION
                        }
                        if current > next {
                            current = next
                        }
                    }
                }
                b"then" if !only_begin && sql & CONDITION != 0 => {
                    sql &= !CONDITION;
                    if current > next {
                        current = next
                    }
                    if !statement {
                        next += 1
                    }
                    statement = true
                }
                b"loop" | b"case" => {
                    if end_found {
                        end_found = false;
                        if only_begin && !ignored {
                            next += 1
                        }
                        if !only_begin && text == b"case" {
                            if sql & CASES > 0 {
                                sql -= 1
                            }
                            if sql & CASE_WITHOUT_WHEN == 0 {
                                next -= 1
                            }
                        }
                    } else if !only_begin {
                        if text == b"case" {
                            if sql & CASES < CASES {
                                sql += 1
                            }
                            sql |= CASE_WITHOUT_WHEN
                        }
                        if current > next {
                            current = next
                        }
                        if !statement {
                            next += 1
                        }
                        statement = true
                    } else if current > next {
                        current = next
                    }
                }
                b"elsif" if !only_begin && at_else && !statement => {
                    sql |= CONDITION;
                    current -= 1;
                    next -= 1
                }
                b"else" if !only_begin && at_else && !statement => {
                    statement = true;
                    if sql & CASES != 0 && sql & CASE_WITHOUT_WHEN != 0 {
                        sql &= !CASE_WITHOUT_WHEN;
                        next += 1
                    } else {
                        current -= 1
                    }
                }
                b"begin" => {
                    next += 1;
                    sql &= !DECLARE
                }
                b"end" | b"endif" => {
                    end_found = true;
                    next -= 1;
                    if sql & SELECT != 0 && sql & CASE_WITHOUT_WHEN == 0 {
                        next -= 1
                    }
                    if next < 0x400 {
                        next = 0x400;
                        ignored = true
                    }
                }
                b"when"
                    if !only_begin
                        && sql & IGNORE_WHEN == 0
                        && sql & EXCEPTION == 0
                        && (sql & CASES != 0 || sql & MERGE != 0) =>
                {
                    sql |= CONDITION;
                    if !statement {
                        if sql & CASE_WITHOUT_WHEN == 0 {
                            current -= 1;
                            next -= 1
                        }
                        sql &= !CASE_WITHOUT_WHEN
                    }
                }
                b"exit" if !only_begin => sql |= IGNORE_WHEN,
                b"exception" if !only_begin && sql & DECLARE == 0 => sql |= EXCEPTION,
                b"declare" | b"function" | b"procedure" | b"package" if !only_begin => {
                    sql |= DECLARE
                }
                b"merge" if !only_begin => {
                    sql |= MERGE | CASE_WITHOUT_WHEN;
                    next += 1;
                    statement = true
                }
                b"create" if !only_begin => sql |= CREATE,
                b"view" if !only_begin && sql & CREATE != 0 => sql |= VIEW,
                b"as" if !only_begin && sql & VIEW != 0 && sql & VIEW_AS == 0 => {
                    sql |= VIEW_AS;
                    next += 1
                }
                _ => {}
            }
        }
        if eol {
            let level = current
                | (next << 16)
                | if current < next { 0x2000 } else { 0 }
                | if visible == 0 && compact { 0x1000 } else { 0 };
            if level != source.level(line) {
                source.set_level(line, level)
            }
            line += 1;
            current = next;
            visible = 0;
            statement = false;
            if !only_begin {
                memory.sql.set(line, (sql as u16) as i32)
            }
        }
        if !space(i32::from(ch)) {
            visible += 1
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
use std::ffi::{CStr, c_char};

const SCLEX_SQL: i32 = 7;

const WORD_LISTS: &[&CStr] = &[
    c"Keywords",
    c"Database Objects",
    c"PLDoc",
    c"SQL*Plus",
    c"User Keywords 1",
    c"User Keywords 2",
    c"User Keywords 3",
    c"User Keywords 4",
];

struct Options {
    fold: bool,
    fold_at_else: bool,
    fold_comment: bool,
    fold_compact: bool,
    fold_only_begin: bool,
    sql_backticks_identifier: bool,
    sql_numbersign_comment: bool,
    sql_backslash_escapes: bool,
    sql_allow_dotted_word: bool,
}

/// Lexilla's `LexerSQL`. The word lists are keywords1, keywords2, kw_pldoc,
/// kw_sqlplus and kw_user1 to kw_user4; `state` holds the per-line SQL and
/// quote states.
struct LexerSql {
    options: Options,
    option_set: OptionSet<Options>,
    state: State,
    keywords: [WordList; 8],
}

impl LexerSql {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.sql.at.else", |options: &mut Options| &mut options.fold_at_else, "This option enables SQL folding on a \"ELSE\" and \"ELSIF\" line of an IF statement.");
        option_set.define_bool("fold.comment", |options: &mut Options| &mut options.fold_comment, "");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_bool("fold.sql.only.begin", |options: &mut Options| &mut options.fold_only_begin, "Set to 1 to only fold on 'begin' but not other keywords.");
        option_set.define_bool("lexer.sql.backticks.identifier", |options: &mut Options| &mut options.sql_backticks_identifier, "Recognise backtick quoting of identifiers.");
        option_set.define_bool("lexer.sql.numbersign.comment", |options: &mut Options| &mut options.sql_numbersign_comment, "If \"lexer.sql.numbersign.comment\" property is set to 0 a line beginning with '#' will not be a comment.");
        option_set.define_bool("sql.backslash.escapes", |options: &mut Options| &mut options.sql_backslash_escapes, "Enables backslash as an escape character in SQL.");
        option_set.define_bool("lexer.sql.allow.dotted.word", |options: &mut Options| &mut options.sql_allow_dotted_word, "Set to 1 to colourise recognized words with dots (recommended for Oracle PL/SQL objects).");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            options: Options {
                fold: false,
                fold_at_else: false,
                fold_comment: false,
                fold_compact: false,
                fold_only_begin: false,
                sql_backticks_identifier: false,
                sql_numbersign_comment: false,
                sql_backslash_escapes: false,
                sql_allow_dotted_word: false,
            },
            option_set,
            state: State::default(),
            keywords: std::array::from_fn(|_| WordList::default()),
        }
    }
}

impl Lexer for LexerSql {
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
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let words: [*const WordList; 8] = std::array::from_fn(|n| &self.keywords[n] as *const WordList);
        let options = &self.options;
        let flags = u32::from(options.sql_backticks_identifier)
            | (u32::from(options.sql_numbersign_comment) << 1)
            | (u32::from(options.sql_backslash_escapes) << 2)
            | (u32::from(options.sql_allow_dotted_word) << 3);
        unsafe {
            notex_sql_lex(
                Source::of(&mut styler).0,
                (&mut self.state as *mut State).cast(),
                words.as_ptr().cast(),
                start,
                length as usize,
                init_style,
                flags,
            )
        }
    }
    fn fold(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        if !self.options.fold {
            return;
        }
        let mut styler = unsafe { Accessor::new(document, std::ptr::null()) };
        let options = &self.options;
        let flags = u32::from(options.fold_at_else)
            | (u32::from(options.fold_comment) << 1)
            | (u32::from(options.fold_compact) << 2)
            | (u32::from(options.fold_only_begin) << 3);
        unsafe {
            notex_sql_fold(
                Source::of(&mut styler).0,
                (&mut self.state as *mut State).cast(),
                start,
                length as usize,
                init_style,
                flags,
            )
        }
    }
    fn get_name(&mut self) -> *const c_char {
        c"sql".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_SQL
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerSql::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_SQL,
    name: c"sql",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
