//! Erlang lexical/folding state machines ported from LexErlang.cxx.
//! Copyright Neil Hodgson, Peter-Henry Mander, Etienne Girondel. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword, operator};
const DEFAULT: i32 = 0;
const COMMENT_STYLE: i32 = 1;
const VARIABLE: i32 = 2;
const NUMBER: i32 = 3;
const KEYWORD: i32 = 4;
const STRING: i32 = 5;
const OPERATOR: i32 = 6;
const ATOM: i32 = 7;
const FUNCTION: i32 = 8;
const CHARACTER: i32 = 9;
const MACRO: i32 = 10;
const RECORD: i32 = 11;
const PREPROC: i32 = 12;
const NODE: i32 = 13;
const COMMENT_FUNCTION_STYLE: i32 = 14;
const COMMENT_MODULE_STYLE: i32 = 15;
const DOC_STYLE: i32 = 16;
const DOC_MACRO_STYLE: i32 = 17;
const QUOTED_ATOM_STYLE: i32 = 18;
const QUOTED_MACRO_STYLE: i32 = 19;
const QUOTED_RECORD_STYLE: i32 = 20;
const QUOTED_NODE_STYLE: i32 = 21;
const BIF: i32 = 22;
const MODULE: i32 = 23;
const ATTRIBUTE: i32 = 24;
const UNKNOWN: i32 = 31;
#[derive(Clone, Copy, PartialEq)]
enum Parse {
    Null,
    Comment,
    CommentFunction,
    CommentModule,
    Doc,
    DocMacro,
    Atom,
    QuotedAtom,
    Node,
    QuotedNode,
    MacroStart,
    Macro,
    QuotedMacro,
    RecordStart,
    Record,
    QuotedRecord,
    Number,
    Base,
    Float,
    Exponent,
    Preproc,
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn upper(ch: i32) -> bool {
    (65..=90).contains(&ch)
}
fn lower(ch: i32) -> bool {
    (97..=122).contains(&ch)
}
fn alpha(ch: i32) -> bool {
    upper(ch) || lower(ch)
}
fn alnum(ch: i32) -> bool {
    alpha(ch) || digit(ch)
}
fn word(ch: i32) -> bool {
    alnum(ch) || ch == 95
}
fn radix(base: i32, ch: i32) -> bool {
    if !(2..=36).contains(&base) {
        return false;
    }
    let value = if digit(ch) {
        ch - 48
    } else if alpha(ch) {
        (ch as u8).to_ascii_uppercase() as i32 - 65 + 10
    } else {
        return false;
    };
    value < base
}
fn end(sc: &Context) -> bool {
    sc.current_pos as isize == sc.line_end
}
unsafe fn notex_erlang_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
) {
    let source = Source(raw);
    let mut sc = Context::new(source, start, length, initial);
    let mut parse = Parse::Null;
    let mut old_parse = Parse::Null;
    let mut late = false;
    let mut old_style = DEFAULT;
    let mut base: i32 = 0;
    let mut exponent = 0;
    source.start_at(start);
    while sc.more {
        use Parse::*;
        if parse != Null {
            match parse {
                Comment | CommentFunction | CommentModule => {
                    let entry = parse;
                    if entry == Comment {
                        if sc.ch != 37 {
                            late = true
                        } else if !late {
                            sc.change_state(COMMENT_FUNCTION_STYLE);
                            old_style = COMMENT_FUNCTION_STYLE;
                            parse = CommentFunction;
                            sc.forward(1)
                        }
                    }
                    if entry == Comment || entry == CommentFunction {
                        if sc.ch != 37 {
                            late = true
                        } else if !late {
                            sc.change_state(COMMENT_MODULE_STYLE);
                            old_style = COMMENT_MODULE_STYLE;
                            parse = CommentModule;
                            sc.forward(1)
                        }
                    }
                    if parse != Comment && sc.ch_next == 64 {
                        old_parse = parse;
                        parse = if sc.ch == 123 { DocMacro } else { Doc };
                        sc.forward_set_state(sc.state)
                    }
                    if end(&sc) {
                        late = false;
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                Doc | DocMacro => {
                    if !alnum(sc.ch) {
                        let text = sc.current(100, false);
                        if parse == DocMacro && keyword(words, 5, &text) {
                            sc.change_state(DOC_MACRO_STYLE);
                            while sc.ch != 125 && !sc.at_line_end {
                                sc.forward(1)
                            }
                        } else if keyword(words, 4, &text) {
                            sc.change_state(DOC_STYLE)
                        } else {
                            sc.change_state(old_style)
                        }
                        sc.set_state(old_style);
                        parse = old_parse
                    }
                    if end(&sc) {
                        late = false;
                        sc.change_state(old_style);
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                Atom => {
                    if sc.ch == 64 {
                        parse = Node
                    } else if sc.ch == 58 {
                        if sc.ch_next == 32 {
                            sc.change_state(UNKNOWN);
                            parse = Null
                        } else {
                            sc.forward(1);
                            if alnum(sc.ch) || sc.ch == 39 {
                                sc.change_state(MODULE);
                                sc.set_state(MODULE)
                            }
                            if sc.ch == 39 {
                                parse = QuotedAtom
                            }
                        }
                    } else if !word(sc.ch) {
                        let text = sc.current(100, false);
                        let style = if keyword(words, 0, &text) {
                            KEYWORD
                        } else if keyword(words, 1, &text) && text != b"erlang:" {
                            BIF
                        } else if matches!(sc.ch, 40 | 47) {
                            FUNCTION
                        } else {
                            ATOM
                        };
                        sc.change_state(style);
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                QuotedAtom => {
                    if sc.ch == 64 {
                        parse = QuotedNode
                    } else if sc.ch == 39 && sc.ch_prev != 92 {
                        sc.change_state(QUOTED_ATOM_STYLE);
                        sc.forward_set_state(DEFAULT);
                        parse = Null
                    }
                }
                Node => {
                    if sc.ch == 64 {
                        sc.set_state(DEFAULT);
                        parse = Null
                    } else if !word(sc.ch) {
                        sc.change_state(NODE);
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                QuotedNode => {
                    if sc.ch == 64 {
                        sc.set_state(DEFAULT);
                        parse = Null
                    } else if sc.ch == 39 && sc.ch_prev != 92 {
                        sc.change_state(QUOTED_NODE_STYLE);
                        sc.forward_set_state(DEFAULT);
                        parse = Null
                    }
                }
                RecordStart => {
                    if sc.ch == 39 {
                        parse = QuotedRecord
                    } else if lower(sc.ch) {
                        parse = Record
                    } else {
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                MacroStart => {
                    if sc.ch == 39 {
                        parse = QuotedMacro
                    } else if alpha(sc.ch) {
                        parse = Macro
                    } else {
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                Record | Macro => {
                    if !word(sc.ch) {
                        sc.change_state(if parse == Record { RECORD } else { MACRO });
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                QuotedRecord | QuotedMacro => {
                    if sc.ch == 39 && sc.ch_prev != 92 {
                        sc.change_state(if parse == QuotedRecord {
                            QUOTED_RECORD_STYLE
                        } else {
                            QUOTED_MACRO_STYLE
                        });
                        sc.forward_set_state(DEFAULT);
                        parse = Null
                    }
                }
                Number => {
                    if digit(sc.ch) {
                        base = base.wrapping_mul(10).wrapping_add(sc.ch - 48)
                    } else if sc.ch == 35 {
                        if !(2..=36).contains(&base) {
                            sc.set_state(DEFAULT);
                            parse = Null
                        } else {
                            parse = Base
                        }
                    } else if sc.ch == 46 && digit(sc.ch_next) {
                        base = 0;
                        parse = Float
                    } else if matches!(sc.ch, 69 | 101) {
                        exponent = 0;
                        parse = Exponent
                    } else {
                        base = 0;
                        sc.change_state(NUMBER);
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                Base => {
                    if !radix(base, sc.ch) {
                        base = 0;
                        if !alnum(sc.ch) {
                            sc.change_state(NUMBER)
                        }
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                Float => {
                    if matches!(sc.ch, 69 | 101) {
                        exponent = 0;
                        parse = Exponent
                    } else if !digit(sc.ch) {
                        sc.change_state(NUMBER);
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                Exponent => {
                    if matches!(sc.ch, 43 | 45) && digit(sc.ch_next) {
                        sc.forward(1)
                    } else if !digit(sc.ch) {
                        if exponent > 0 {
                            sc.change_state(NUMBER)
                        }
                        sc.set_state(DEFAULT);
                        parse = Null
                    } else {
                        exponent += 1
                    }
                }
                Preproc => {
                    if !word(sc.ch) {
                        let text = sc.current(100, false);
                        sc.change_state(if keyword(words, 2, &text) {
                            PREPROC
                        } else if keyword(words, 3, &text) {
                            ATTRIBUTE
                        } else {
                            DEFAULT
                        });
                        sc.set_state(DEFAULT);
                        parse = Null
                    }
                }
                Null => sc.set_state(DEFAULT),
            }
        } else {
            match sc.state {
                VARIABLE => {
                    if !word(sc.ch) {
                        sc.set_state(DEFAULT)
                    }
                }
                STRING => {
                    if sc.ch == 34 && sc.ch_prev != 92 {
                        sc.forward_set_state(DEFAULT)
                    }
                }
                COMMENT_STYLE => {
                    if sc.at_line_end {
                        sc.set_state(DEFAULT)
                    }
                }
                CHARACTER => {
                    if sc.ch_prev == 92 || sc.ch != 92 {
                        sc.forward_set_state(DEFAULT)
                    }
                }
                OPERATOR => {
                    if sc.ch_prev == 46 && matches!(sc.ch, 42 | 47 | 92 | 94 | 39) {
                        sc.forward_set_state(DEFAULT)
                    } else {
                        sc.set_state(DEFAULT)
                    }
                }
                _ => {}
            }
        }
        if sc.state == DEFAULT {
            let mut generic = false;
            match sc.ch {
                34 => sc.set_state(STRING),
                36 => sc.set_state(CHARACTER),
                37 => {
                    parse = Comment;
                    sc.set_state(COMMENT_STYLE)
                }
                35 => {
                    parse = RecordStart;
                    sc.set_state(UNKNOWN)
                }
                63 => {
                    parse = MacroStart;
                    sc.set_state(UNKNOWN)
                }
                39 => {
                    parse = QuotedAtom;
                    sc.set_state(UNKNOWN)
                }
                43 | 45 => {
                    if digit(sc.ch_next) {
                        parse = Number;
                        base = 0;
                        sc.set_state(UNKNOWN)
                    } else if sc.ch != 43 {
                        parse = Preproc;
                        sc.set_state(UNKNOWN)
                    }
                }
                _ => generic = true,
            }
            if generic {
                if digit(sc.ch) {
                    parse = Number;
                    base = sc.ch - 48;
                    sc.set_state(UNKNOWN)
                } else if upper(sc.ch) || sc.ch == 95 {
                    sc.set_state(VARIABLE)
                } else if alpha(sc.ch) {
                    parse = Atom;
                    sc.set_state(UNKNOWN)
                } else if operator(sc.ch as u8 as i8 as i32) || sc.ch == 92 {
                    sc.set_state(OPERATOR)
                }
            }
        }
        sc.forward(1);
    }
    sc.complete();
}
unsafe fn notex_erlang_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    initial: i32,
) {
    let source = Source(raw);
    let mut line = source.line(start as isize);
    let mut previous = source.level(line) & 0xfff;
    let mut current = previous;
    let mut style = initial;
    let mut keyword_start = 0;
    for i in start..start + length {
        let pos = i as isize;
        let ch = source.byte(pos, b' ');
        let following = source.byte(pos + 1, b' ');
        let old = style;
        style = source.style(pos);
        let next_style = source.style(pos + 1);
        if old != KEYWORD && style == KEYWORD {
            keyword_start = pos
        }
        if old == KEYWORD && style != KEYWORD && style != ATOM {
            if source.matches(keyword_start, b"case")
                || source.matches(keyword_start, b"fun") && next_style != FUNCTION
                || source.matches(keyword_start, b"if")
                || source.matches(keyword_start, b"query")
                || source.matches(keyword_start, b"receive")
            {
                current += 1
            } else if source.matches(keyword_start, b"end") {
                current -= 1
            }
        }
        if matches!(
            style,
            COMMENT_STYLE | COMMENT_MODULE_STYLE | COMMENT_FUNCTION_STYLE
        ) && ch == b'%'
        {
            if following == b'{' {
                current += 1
            } else if following == b'}' {
                current -= 1
            }
        }
        if style == OPERATOR {
            if matches!(ch, b'{' | b'(' | b'[') {
                current += 1
            } else if matches!(ch, b'}' | b')' | b']') {
                current -= 1
            }
        }
        if ch == b'\n' || ch == b'\r' && following != b'\n' {
            let level = previous | if current > previous { 0x2000 } else { 0 };
            if level != source.level(line) {
                source.set_level(line, level)
            }
            line += 1;
            previous = current
        }
    }
    source.set_level(line, previous | (source.level(line) & !0xfff));
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_erlang(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_erlang_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init) }
    }
}

fn lexilla_fold_erlang(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_erlang_fold(support::Source::of(styler).0, start, length as usize, init) }
    }
}

pub static MODULE_ERLANG: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 53, // SCLEX_ERLANG
    name: c"erlang",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_erlang, folder: Some(lexilla_fold_erlang), classes: &[] },
    word_list_descriptions: Some(&[c"Erlang Reserved words", c"Erlang BIFs", c"Erlang Preprocessor", c"Erlang Module Attributes", c"Erlang Documentation", c"Erlang Documentation Macro"]),
};
