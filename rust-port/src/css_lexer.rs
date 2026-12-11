//! CSS/SCSS/Less lexer port from LexCSS.cxx. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword};

const DEFAULT: i32 = 0;
const TAG: i32 = 1;
const CLASS: i32 = 2;
const PSEUDO: i32 = 3;
const UNKNOWN_PSEUDO: i32 = 4;
const OPERATOR: i32 = 5;
const IDENTIFIER: i32 = 6;
const UNKNOWN_IDENTIFIER: i32 = 7;
const VALUE: i32 = 8;
const COMMENT: i32 = 9;
const ID: i32 = 10;
const IMPORTANT: i32 = 11;
const DIRECTIVE: i32 = 12;
const DOUBLE_STRING: i32 = 13;
const SINGLE_STRING: i32 = 14;
const IDENTIFIER2: i32 = 15;
const ATTRIBUTE: i32 = 16;
const IDENTIFIER3: i32 = 17;
const PSEUDO_ELEMENT: i32 = 18;
const EXT_IDENTIFIER: i32 = 19;
const EXT_PSEUDO: i32 = 20;
const EXT_PSEUDO_ELEMENT: i32 = 21;
const GROUP_RULE: i32 = 22;
const VARIABLE: i32 = 23;
fn word(ch: i32) -> bool {
    ch >= 128 || matches!(ch, 45 | 95 | 48..=57 | 65..=90 | 97..=122)
}
fn pseudo(state: i32) -> bool {
    matches!(
        state,
        PSEUDO | EXT_PSEUDO | UNKNOWN_PSEUDO | PSEUDO_ELEMENT | EXT_PSEUDO_ELEMENT
    )
}
fn selector(state: i32) -> bool {
    matches!(
        state,
        TAG | DEFAULT | CLASS | ID | PSEUDO | EXT_PSEUDO | UNKNOWN_PSEUDO
    )
}
fn identifier(state: i32) -> bool {
    matches!(
        state,
        IDENTIFIER | IDENTIFIER2 | IDENTIFIER3 | EXT_IDENTIFIER | UNKNOWN_IDENTIFIER
    )
}
fn operator(ch: i32) -> bool {
    matches!(
        ch,
        123 | 125
            | 58
            | 44
            | 59
            | 46
            | 35
            | 33
            | 64
            | 42
            | 62
            | 43
            | 61
            | 126
            | 124
            | 91
            | 93
            | 40
            | 41
    )
}
struct Css {
    sc: Context,
    source: Source,
    words: *const c_void,
    start: usize,
    end: usize,
    nesting: bool,
    less: bool,
    variables: bool,
    prefix: i32,
    depth: i32,
    parentheses: bool,
    line_comment: bool,
    before_operator: i32,
    before_comment: i32,
    before_string: i32,
    before_variable: i32,
    before_value: i32,
    op: i32,
    previous_op: i32,
}
impl Css {
    fn nested_state(&self) -> i32 {
        if self.nesting && self.depth > 0 {
            IDENTIFIER
        } else {
            DEFAULT
        }
    }
    fn operator_context(&mut self, mut index: isize) {
        self.op = i32::from(self.source.byte(index - 1, b' '));
        self.previous_op = i32::from(self.source.byte(index - 2, b' '));
        index -= 1;
        while index != 0 {
            self.before_operator = self.source.style(index - 1);
            if !matches!(self.before_operator, OPERATOR | COMMENT) {
                break;
            }
            index -= 1;
        }
    }
    fn operator_state(&mut self) {
        if self.op == 32 {
            self.operator_context(self.start as isize);
        }
        let before = self.before_operator;
        let state = match self.op {
            64 if before == DEFAULT || self.nesting => Some(DIRECTIVE),
            62 | 43
                if matches!(
                    before,
                    TAG | CLASS | ID | PSEUDO | EXT_PSEUDO | UNKNOWN_PSEUDO
                ) =>
            {
                Some(DEFAULT)
            }
            91 if selector(before) => Some(ATTRIBUTE),
            93 if before == ATTRIBUTE => Some(TAG),
            123 => {
                self.depth += 1;
                match before {
                    GROUP_RULE => Some(DEFAULT),
                    TAG | DIRECTIVE => Some(IDENTIFIER),
                    _ => None,
                }
            }
            125 => {
                self.depth = (self.depth - 1).max(0);
                if matches!(
                    before,
                    DEFAULT | VALUE | IMPORTANT | IDENTIFIER | IDENTIFIER2 | IDENTIFIER3
                ) {
                    Some(self.nested_state())
                } else {
                    None
                }
            }
            40 if before == PSEUDO => Some(TAG),
            40 if before == EXT_PSEUDO => Some(EXT_PSEUDO),
            41 if selector(before) || matches!(before, PSEUDO_ELEMENT | EXT_PSEUDO_ELEMENT) => {
                Some(TAG)
            }
            58 if selector(before) || matches!(before, PSEUDO_ELEMENT | EXT_PSEUDO_ELEMENT) => {
                Some(PSEUDO)
            }
            58 if identifier(before) || before == VARIABLE => {
                self.before_value = before;
                Some(VALUE)
            }
            46 if selector(before) => Some(CLASS),
            35 if selector(before) => Some(ID),
            44 | 124 | 126 if before == TAG => Some(DEFAULT),
            59 => match before {
                DIRECTIVE => Some(self.nested_state()),
                VALUE | IMPORTANT => Some(if self.parentheses {
                    before
                } else if self.before_value == VARIABLE {
                    DEFAULT
                } else {
                    IDENTIFIER
                }),
                VARIABLE => Some(if self.before_variable == VALUE {
                    if self.parentheses { VALUE } else { IDENTIFIER }
                } else {
                    DEFAULT
                }),
                _ => None,
            },
            33 if before == VALUE => Some(IMPORTANT),
            _ => None,
        };
        if let Some(state) = state {
            self.sc.set_state(state);
        }
    }
    fn classify(&mut self) {
        let token = self.sc.current(100, true);
        let offset = token
            .iter()
            .position(|&ch| word(i32::from(ch)))
            .unwrap_or(token.len());
        let token = &token[offset..];
        let has = |slot| keyword(self.words, slot, token);
        let state = self.sc.state;
        let style = if identifier(state) {
            if has(0) {
                Some(IDENTIFIER)
            } else if has(2) {
                Some(IDENTIFIER2)
            } else if has(3) {
                Some(IDENTIFIER3)
            } else if has(5) {
                Some(EXT_IDENTIFIER)
            } else {
                Some(UNKNOWN_IDENTIFIER)
            }
        } else if pseudo(state) {
            if self.op == 58 && self.previous_op != 58 && has(1) {
                Some(PSEUDO)
            } else if self.previous_op == 58 && has(4) {
                Some(PSEUDO_ELEMENT)
            } else if (self.op == 58 || self.op == 40 && self.before_operator == EXT_PSEUDO)
                && self.previous_op != 58
                && has(6)
            {
                Some(EXT_PSEUDO)
            } else if self.previous_op == 58 && has(7) {
                Some(EXT_PSEUDO_ELEMENT)
            } else {
                Some(UNKNOWN_PSEUDO)
            }
        } else if state == IMPORTANT && token != b"important" {
            Some(VALUE)
        } else if state == DIRECTIVE
            && self.op == 64
            && [
                b"media".as_slice(),
                b"supports",
                b"document",
                b"-moz-document",
            ]
            .contains(&token)
        {
            Some(GROUP_RULE)
        } else {
            None
        };
        if let Some(style) = style {
            self.sc.change_state(style);
        }
    }
    fn step(&mut self) {
        if self.sc.state == COMMENT
            && ((!self.line_comment && self.sc.matches(b"*/"))
                || self.line_comment && self.sc.at_line_end)
        {
            if self.before_comment == -1 {
                let mut index = self.start;
                while index > 0 {
                    self.before_comment = self.source.style(index as isize - 1);
                    if self.before_comment != COMMENT {
                        if self.before_comment == OPERATOR {
                            self.operator_context(index as isize);
                            index -= 1;
                            while index > 0
                                && matches!(
                                    self.source.style(index as isize - 1),
                                    OPERATOR | COMMENT
                                )
                            {
                                index -= 1;
                            }
                            if index == 0 {
                                self.before_operator = DEFAULT;
                            }
                        }
                        break;
                    }
                    index -= 1;
                }
                if index == 0 {
                    self.before_comment = DEFAULT;
                }
            }
            if self.line_comment {
                self.sc.set_state(self.before_comment);
            } else {
                self.sc.forward(1);
                self.sc.forward_set_state(self.before_comment);
            }
        }
        if self.sc.state == COMMENT {
            return;
        }
        if matches!(self.sc.state, DOUBLE_STRING | SINGLE_STRING) {
            let quote = if self.sc.state == DOUBLE_STRING {
                34
            } else {
                39
            };
            if self.sc.ch != quote {
                return;
            }
            let mut index = self.sc.current_pos;
            while index > 0 && self.source.byte(index as isize - 1, b' ') == 92 {
                index -= 1;
            }
            if (self.sc.current_pos - index) % 2 == 1 {
                return;
            }
            self.sc.forward_set_state(self.before_string);
        }
        if self.sc.state == OPERATOR {
            self.operator_state();
        }
        if self.sc.ch == 42 && self.sc.state == DEFAULT {
            self.sc.set_state(TAG);
            return;
        }
        if self.sc.ch == 40 {
            self.parentheses = true;
        } else if self.sc.ch == 41 {
            self.parentheses = false;
        }
        if self.variables {
            if self.sc.ch == self.prefix
                && (self.sc.state == VALUE || self.sc.state == DEFAULT && !self.less)
            {
                self.before_variable = self.sc.state;
                self.sc.set_state(VARIABLE);
                return;
            }
            if self.sc.state == VARIABLE {
                if word(self.sc.ch) {
                    return;
                }
                if self.before_variable == VALUE {
                    self.sc.set_state(VALUE);
                }
            }
            if self.sc.ch == 38 && matches!(self.sc.state, DEFAULT | IDENTIFIER) {
                self.sc.set_state(TAG);
                return;
            }
        }
        if self.nesting
            && self.sc.state == IDENTIFIER
            && (word(self.sc.ch) || matches!(self.sc.ch, 58 | 46 | 35))
        {
            for position in self.sc.current_pos..self.end {
                match self.source.byte(position as isize, b' ') {
                    59 | 125 => break,
                    123 => {
                        self.sc.set_state(DEFAULT);
                        break;
                    }
                    _ => {}
                }
            }
        }
        if word(self.sc.ch) {
            if self.sc.state == DEFAULT {
                self.sc.set_state(TAG);
            }
            return;
        }
        if word(self.sc.ch_prev)
            && (identifier(self.sc.state)
                || pseudo(self.sc.state)
                || matches!(self.sc.state, IMPORTANT | DIRECTIVE))
        {
            self.classify();
        }
        if !matches!(self.sc.ch, 46 | 58 | 35)
            && (matches!(self.sc.state, CLASS | ID)
                || !matches!(self.sc.ch, 40 | 41) && pseudo(self.sc.state))
        {
            self.sc.set_state(TAG);
        }
        if self.sc.matches(b"/*") {
            self.before_comment = self.sc.state;
            self.line_comment = false;
            self.sc.set_state(COMMENT);
            self.sc.forward(1);
        } else if self.variables && self.sc.matches(b"//") && !self.parentheses {
            self.before_comment = self.sc.state;
            self.line_comment = true;
            self.sc.set_state(COMMENT);
            self.sc.forward(1);
        } else if matches!(self.sc.state, VALUE | ATTRIBUTE) && matches!(self.sc.ch, 34 | 39) {
            self.before_string = self.sc.state;
            self.sc.set_state(if self.sc.ch == 34 {
                DOUBLE_STRING
            } else {
                SINGLE_STRING
            });
        } else if operator(self.sc.ch)
            && (self.sc.state != ATTRIBUTE || self.sc.ch == 93)
            && (self.sc.state != VALUE || matches!(self.sc.ch, 59 | 125 | 33))
            && (!matches!(self.sc.state, DIRECTIVE | GROUP_RULE) || matches!(self.sc.ch, 59 | 123))
        {
            if self.sc.state != OPERATOR {
                self.before_operator = self.sc.state;
            }
            self.sc.set_state(OPERATOR);
            self.op = self.sc.ch;
            self.previous_op = self.sc.ch_prev;
        }
    }
}
unsafe fn notex_css_lex(
    source: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    init: i32,
) {
    let source = Source(source);
    let less = source.property("lexer.css.less.language", 0) != 0;
    let nesting = less
        || source.property("lexer.css.scss.language", 0) != 0
        || source.property("lexer.css.hss.language", 0) != 0;
    let mut depth = 0;
    if nesting {
        for position in 0..start {
            match source.byte(position as isize, b' ') {
                123 => depth += 1,
                125 => depth -= 1,
                _ => {}
            }
        }
    }
    let mut lexer = Css {
        sc: Context::new(source, start, length, init),
        source,
        words,
        start,
        end: start + length,
        nesting,
        less,
        variables: nesting,
        prefix: if less { 64 } else { 36 },
        depth,
        parentheses: false,
        line_comment: false,
        before_operator: -1,
        before_comment: -1,
        before_string: -1,
        before_variable: -1,
        before_value: -1,
        op: 32,
        previous_op: 32,
    };
    while lexer.sc.more {
        lexer.step();
        lexer.sc.forward(1);
    }
    lexer.sc.complete();
}

unsafe fn notex_css_fold(source: *mut c_void, start: usize, length: usize) {
    let source = Source(source);
    let fold_comment = source.property("fold.comment", 0) != 0;
    let compact = source.property("fold.compact", 1) != 0;
    let mut visible = 0;
    let mut line = source.line(start as isize);
    let mut previous = source.level(line) & 0x0fff;
    let mut level = previous;
    let mut in_comment = source.style(start as isize - 1) == COMMENT;
    for position in start..start + length {
        let ch = source.byte(position as isize, b' ');
        let next = source.byte(position as isize + 1, b' ');
        let style = source.style(position as isize);
        if fold_comment {
            if !in_comment && style == COMMENT {
                level += 1;
            } else if in_comment && style != COMMENT {
                level -= 1;
            }
            in_comment = style == COMMENT;
        }
        if style == OPERATOR {
            if ch == 123 {
                level += 1;
            } else if ch == 125 {
                level -= 1;
            }
        }
        if ch == 10 || ch == 13 && next != 10 {
            let mut stored = previous;
            if visible == 0 && compact {
                stored |= 0x1000;
            }
            if level > previous && visible > 0 {
                stored |= 0x2000;
            }
            if stored != source.level(line) {
                source.set_level(line, stored);
            }
            line += 1;
            previous = level;
            visible = 0;
        }
        if !matches!(ch, 9..=13 | 32) {
            visible += 1;
        }
    }
    source.set_level(line, previous | (source.level(line) & !0x0fff));
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_css(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_css_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_css(start: usize, length: isize, _: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_css_fold(support::Source::of(styler).0, start, length as usize) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 38, // SCLEX_CSS
    name: c"css",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_css, folder: Some(lexilla_fold_css), classes: &[] },
    word_list_descriptions: Some(&[c"CSS1 Properties", c"Pseudo-classes", c"CSS2 Properties", c"CSS3 Properties", c"Pseudo-elements", c"Browser-Specific CSS Properties", c"Browser-Specific Pseudo-classes", c"Browser-Specific Pseudo-elements"]),
};
