//! Shared HTML, XML, SGML, and embedded-script state machine.
//! Ported from lexilla/lexers/LexHTML.cxx under lexilla/License.txt.

#[path = "html_lexer_embedded.rs"]
mod embedded;

use super::{
    JS, PHP, PYTHON, PhpCursor, PhpDocument, Styles, VB, XML, classify_attribute, classify_tag,
    classify_word, fold_script, instruction, is_string_style, line_state, notex_html_char_at,
    notex_html_colour, notex_html_keyword, php_step, script_indicator,
};
use std::{collections::BTreeMap, ffi::c_void};
const SCE_H_DEFAULT: i32 = 0;
const SCE_H_TAG: i32 = 1;
const SCE_H_TAGUNKNOWN: i32 = 2;
const SCE_H_ATTRIBUTE: i32 = 3;
const SCE_H_ATTRIBUTEUNKNOWN: i32 = 4;
const SCE_H_NUMBER: i32 = 5;
const SCE_H_DOUBLESTRING: i32 = 6;
const SCE_H_SINGLESTRING: i32 = 7;
const SCE_H_OTHER: i32 = 8;
const SCE_H_COMMENT: i32 = 9;
const SCE_H_ENTITY: i32 = 10;
const SCE_H_TAGEND: i32 = 11;
const SCE_H_XMLSTART: i32 = 12;
const SCE_H_XMLEND: i32 = 13;
const SCE_H_SCRIPT: i32 = 14;
const SCE_H_ASP: i32 = 15;
const SCE_H_ASPAT: i32 = 16;
const SCE_H_CDATA: i32 = 17;
const SCE_H_QUESTION: i32 = 18;
const SCE_H_VALUE: i32 = 19;
const SCE_H_XCCOMMENT: i32 = 20;
const SCE_H_SGML_DEFAULT: i32 = 21;
const SCE_H_SGML_COMMAND: i32 = 22;
const SCE_H_SGML_1ST_PARAM: i32 = 23;
const SCE_H_SGML_DOUBLESTRING: i32 = 24;
const SCE_H_SGML_SIMPLESTRING: i32 = 25;
const SCE_H_SGML_ERROR: i32 = 26;
const SCE_H_SGML_SPECIAL: i32 = 27;
const SCE_H_SGML_ENTITY: i32 = 28;
const SCE_H_SGML_COMMENT: i32 = 29;
const SCE_H_SGML_1ST_PARAM_COMMENT: i32 = 30;
const SCE_H_SGML_BLOCK_DEFAULT: i32 = 31;
const SCE_HJ_START: i32 = 40;
const SCE_HJ_DEFAULT: i32 = 41;
const SCE_HJ_COMMENT: i32 = 42;
const SCE_HJ_COMMENTLINE: i32 = 43;
const SCE_HJ_COMMENTDOC: i32 = 44;
const SCE_HJ_NUMBER: i32 = 45;
const SCE_HJ_WORD: i32 = 46;
const SCE_HJ_KEYWORD: i32 = 47;
const SCE_HJ_DOUBLESTRING: i32 = 48;
const SCE_HJ_SINGLESTRING: i32 = 49;
const SCE_HJ_SYMBOLS: i32 = 50;
const SCE_HJ_STRINGEOL: i32 = 51;
const SCE_HJ_REGEX: i32 = 52;
const SCE_HJ_TEMPLATELITERAL: i32 = 53;
const SCE_HJA_START: i32 = 55;
const SCE_HJA_TEMPLATELITERAL: i32 = 68;
const SCE_HB_START: i32 = 70;
const SCE_HB_DEFAULT: i32 = 71;
const SCE_HB_COMMENTLINE: i32 = 72;
const SCE_HB_WORD: i32 = 74;
const SCE_HB_STRING: i32 = 75;
const SCE_HB_STRINGEOL: i32 = 77;
const SCE_HBA_START: i32 = 80;
const SCE_HBA_COMMENTLINE: i32 = 82;
const SCE_HBA_STRING: i32 = 85;
const SCE_HBA_STRINGEOL: i32 = 87;
const SCE_HP_START: i32 = 90;
const SCE_HP_DEFAULT: i32 = 91;
const SCE_HP_COMMENTLINE: i32 = 92;
const SCE_HP_STRING: i32 = 94;
const SCE_HP_CHARACTER: i32 = 95;
const SCE_HP_WORD: i32 = 96;
const SCE_HP_TRIPLE: i32 = 97;
const SCE_HP_TRIPLEDOUBLE: i32 = 98;
const SCE_HP_OPERATOR: i32 = 101;
const SCE_HP_IDENTIFIER: i32 = 102;
const SCE_HPHP_COMPLEX_VARIABLE: i32 = 104;
const SCE_HPA_START: i32 = 105;
const SCE_HPA_COMMENTLINE: i32 = 107;
const SCE_HPA_IDENTIFIER: i32 = 117;
const SCE_HPHP_DEFAULT: i32 = 118;
const SCE_HPHP_HSTRING: i32 = 119;
const SCE_HPHP_SIMPLESTRING: i32 = 120;
const SCE_HPHP_WORD: i32 = 121;
const SCE_HPHP_COMMENT: i32 = 124;
const SCE_HPHP_COMMENTLINE: i32 = 125;
const SCE_HPHP_HSTRING_VARIABLE: i32 = 126;
const SCE_HPHP_OPERATOR: i32 = 127;

const SCRIPT: i32 = 1;
const PREPROC: i32 = 2;
const SCRIPT_PREPROC: i32 = 3;
const SGML: i32 = 6;
const SGML_BLOCK: i32 = 7;
const COMMENT: i32 = 8;
const CLIENT_JS: i32 = 0;
const SERVER_JS: i32 = 1;

const IS_XML: u32 = 1 << 0;
const PHP_DOCUMENT: u32 = 1 << 1;
const CASE_SENSITIVE: u32 = 1 << 2;
const ALLOW_SCRIPTS: u32 = 1 << 3;
const MAKO: u32 = 1 << 4;
const DJANGO: u32 = 1 << 5;
const ASP: u32 = 1 << 6;
const FOLD_HTML: u32 = 1 << 7;
const FOLD: u32 = 1 << 8;
const FOLD_PREPROC: u32 = 1 << 9;
const FOLD_COMPACT: u32 = 1 << 10;
const FOLD_COMMENT: u32 = 1 << 11;
const FOLD_HEREDOC: u32 = 1 << 12;
const FOLD_XML_OPEN: u32 = 1 << 13;

const FOLD_NUM: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
const MAX_LOOKAHEAD: isize = 200;
const NON_FOLDING: &[&[u8]] = &[
    b"area",
    b"base",
    b"basefont",
    b"br",
    b"col",
    b"command",
    b"embed",
    b"frame",
    b"hr",
    b"img",
    b"input",
    b"isindex",
    b"keygen",
    b"link",
    b"meta",
    b"param",
    b"source",
    b"track",
    b"wbr",
];

#[repr(C)]
struct Config {
    flags: u32,
    asp: i32,
    php: i32,
    words: [*const c_void; 6],
    classifiers: [*const c_void; 7],
}

unsafe extern "C-unwind" {
    fn notex_html_byte(doc: *mut c_void, position: isize, fallback: i32) -> i32;
    fn notex_html_start(doc: *mut c_void, position: isize);
    fn notex_html_flush(doc: *mut c_void);
    fn notex_html_segment(doc: *mut c_void) -> isize;
    fn notex_html_style(doc: *mut c_void, position: isize) -> i32;
    fn notex_html_get_line(doc: *mut c_void, position: isize) -> isize;
    fn notex_html_line_start(doc: *mut c_void, line: isize) -> isize;
    fn notex_html_get_line_state(doc: *mut c_void, line: isize) -> i32;
    fn notex_html_set_line_state(doc: *mut c_void, line: isize, state: i32);
    fn notex_html_get_level(doc: *mut c_void, line: isize) -> i32;
    fn notex_html_set_level(doc: *mut c_void, line: isize, level: i32);
    fn notex_html_is_lead(doc: *mut c_void, ch: i32) -> i32;
    fn notex_html_range(
        doc: *mut c_void,
        start: isize,
        end: isize,
        output: *mut u8,
        capacity: usize,
    ) -> usize;
}

pub(super) fn range(doc: *mut c_void, start: isize, end: isize, lower: bool) -> Vec<u8> {
    if end <= start {
        return Vec::new();
    }
    let mut bytes = vec![0; (end - start) as usize];
    let len = unsafe { notex_html_range(doc, start, end, bytes.as_mut_ptr(), bytes.len()) };
    bytes.truncate(len);
    if lower {
        // LexAccessor lowercases up to the first NUL.
        let length = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        bytes[..length].make_ascii_lowercase();
    }
    bytes
}

#[derive(Clone, Copy)]
struct Interpolation {
    kind: i32,
    braces: i32,
}

type LineInterpolation = BTreeMap<isize, Vec<Interpolation>>;

struct Cursor {
    i: isize,
    ch: i32,
    prev: i32,
    prev2: i32,
    next: i32,
    next2: i32,
    prev_nonwhite: i32,
    state: i32,
    print: i32,
}

struct Lexer<'a> {
    doc: *mut c_void,
    config: &'a Config,
    end: isize,
    lines: &'a mut LineInterpolation,
    mode: i32,
    language: i32,
    before: i32,
    before_language: i32,
    client: i32,
    asp: i32,
    interpolation: Vec<Interpolation>,
    regex_class: bool,
    line: isize,
    level: i32,
    level_prev: i32,
    visible: isize,
    line_visible: isize,
    tag: Vec<u8>,
    tag_dir: i32,
    tag_no_fold: bool,
    language_attribute: bool,
    prev_word: Vec<u8>,
    mako_block: Vec<u8>,
    mako_comment: bool,
    django_block: i32,
    sgml_depth: i32,
    php_delimiter: Vec<u8>,
    php_number: u16,
}

fn space(ch: i32) -> bool {
    matches!(ch, 9..=13 | 32)
}

fn line_end(ch: i32) -> bool {
    matches!(ch, 10 | 13)
}

fn operator(ch: i32) -> bool {
    u8::try_from(ch).is_ok_and(|ch| b"%^&*()-+=|{}[]:;<>,/?!.~".contains(&ch))
}

fn alpha(ch: i32) -> bool {
    (b'A' as i32..=b'Z' as i32).contains(&ch) || (b'a' as i32..=b'z' as i32).contains(&ch)
}

fn alnum(ch: i32) -> bool {
    alpha(ch) || (b'0' as i32..=b'9' as i32).contains(&ch)
}

fn html_word(ch: i32) -> bool {
    ch >= 128 || alnum(ch) || b".-_:!#".contains(&(ch as u8))
}

fn sgml_word(ch: i32) -> bool {
    ch >= 128 || alnum(ch) || b"._:!#".contains(&(ch as u8))
}

fn php_state(state: i32) -> bool {
    (SCE_HPHP_DEFAULT..=SCE_HPHP_OPERATOR).contains(&state) || state == SCE_HPHP_COMPLEX_VARIABLE
}

fn php_string(state: i32) -> bool {
    matches!(
        state,
        SCE_HPHP_HSTRING
            | SCE_HPHP_SIMPLESTRING
            | SCE_HPHP_HSTRING_VARIABLE
            | SCE_HPHP_COMPLEX_VARIABLE
    )
}

fn backtrack_state(state: i32) -> bool {
    matches!(
        state,
        SCE_H_TAG
            | SCE_H_TAGUNKNOWN
            | SCE_H_SCRIPT
            | SCE_H_ATTRIBUTE
            | SCE_H_ATTRIBUTEUNKNOWN
            | SCE_H_NUMBER
            | SCE_H_OTHER
            | SCE_H_DOUBLESTRING
            | SCE_H_SINGLESTRING
    ) || php_string(state)
}

fn language_of(state: i32) -> i32 {
    match state {
        SCE_HP_START..=SCE_HP_IDENTIFIER => PYTHON,
        SCE_HB_START..=SCE_HB_STRINGEOL | SCE_H_ASPAT | SCE_H_XCCOMMENT => VB,
        SCE_HJ_START..=SCE_HJ_TEMPLATELITERAL => JS,
        SCE_H_SGML_DEFAULT..=SCE_H_SGML_1ST_PARAM_COMMENT => SGML,
        SCE_H_SGML_BLOCK_DEFAULT => SGML_BLOCK,
        _ if php_state(state) => PHP,
        _ => 0,
    }
}

fn state_for_language(language: i32) -> i32 {
    match language {
        VB => SCE_HB_START,
        PYTHON => SCE_HP_START,
        PHP => SCE_HPHP_DEFAULT,
        XML => SCE_H_TAGUNKNOWN,
        SGML => SCE_H_SGML_DEFAULT,
        COMMENT => SCE_H_COMMENT,
        _ => SCE_HJ_START,
    }
}

fn input_state(style: i32) -> i32 {
    style
        - match style {
            SCE_HJA_START..=SCE_HJA_TEMPLATELITERAL => 15,
            SCE_HBA_START..=SCE_HBA_STRINGEOL => 10,
            SCE_HPA_START..=SCE_HPA_IDENTIFIER => 15,
            _ => 0,
        }
}

fn can_terminate(state: i32) -> bool {
    !is_string_style(state)
        && !matches!(
            state,
            SCE_HPHP_COMMENT | SCE_HP_COMMENTLINE | SCE_HPA_COMMENTLINE
        )
}

fn preproc_end(state: i32, ch: i32) -> bool {
    match language_of(state) {
        VB | JS | PYTHON => ch == 37,
        PHP => matches!(ch, 37 | 63),
        _ if state == SCE_H_ASP => ch == 37,
        _ => ch == 63,
    }
}

fn asp_comment(state: i32) -> bool {
    matches!(
        state,
        SCE_HJ_COMMENT
            | SCE_HJ_COMMENTLINE
            | SCE_HJ_COMMENTDOC
            | SCE_HB_COMMENTLINE
            | SCE_HP_COMMENTLINE
            | SCE_HPHP_COMMENT
            | SCE_HPHP_COMMENTLINE
    )
}

fn mako_ends(ch: i32, next: i32, block: &[u8]) -> bool {
    match block {
        b"" => ch == 37 && next == 62,
        b"inherit" | b"namespace" | b"include" | b"page" => ch == 47 && next == 62,
        b"%" => (ch == 47 && line_end(next)) || line_end(ch),
        b"{" => ch == 125,
        _ => ch == 62,
    }
}

impl Lexer<'_> {
    fn has(&self, flag: u32) -> bool {
        self.config.flags & flag == flag
    }

    fn byte(&self, at: isize) -> i32 {
        unsafe { notex_html_char_at(self.doc, at) }
    }

    fn byte_or(&self, at: isize, fallback: i32) -> i32 {
        unsafe { notex_html_byte(self.doc, at, fallback) }
    }

    fn colour(&self, at: isize, style: i32) {
        unsafe { notex_html_colour(self.doc, at, style) };
    }

    fn segment(&self) -> isize {
        unsafe { notex_html_segment(self.doc) }
    }

    fn print_style(&self, style: i32) -> i32 {
        if self.mode == SCRIPT {
            return style;
        }
        style
            + match style {
                SCE_HJ_START..=SCE_HJ_TEMPLATELITERAL => 15,
                SCE_HB_START..=SCE_HB_STRINGEOL => 10,
                SCE_HP_START..=SCE_HP_IDENTIFIER => 15,
                _ => 0,
            }
    }

    fn styles(&self, word: usize, classifier: usize) -> Styles {
        Styles {
            keywords: self.config.words[word],
            classifier: self.config.classifiers[classifier],
        }
    }

    fn keyword(&self, list: usize, text: &[u8]) -> bool {
        unsafe { notex_html_keyword(self.config.words[list], text.as_ptr(), text.len()) != 0 }
    }

    fn finish_word(&mut self, state: i32, end: isize) -> i32 {
        let (language, styles, lower, next_state) = match state {
            SCE_HJ_WORD => (
                JS,
                self.styles(1, if self.mode == SCRIPT { 2 } else { 3 }),
                false,
                SCE_HJ_DEFAULT,
            ),
            SCE_HB_WORD => (VB, self.styles(2, 4), true, SCE_HB_DEFAULT),
            SCE_HP_WORD => (PYTHON, self.styles(3, 5), false, SCE_HP_DEFAULT),
            SCE_HPHP_WORD => (PHP, self.styles(4, 6), true, SCE_HPHP_DEFAULT),
            _ => return state,
        };
        let word = range(self.doc, self.segment(), end + 1, lower);
        let print = classify_word(&word, &self.prev_word, &styles, language, self.has(MAKO));
        self.colour(end, self.print_style(print));
        if state == SCE_HP_WORD {
            self.prev_word = word;
        }
        if state == SCE_HB_WORD && print == SCE_HB_COMMENTLINE {
            SCE_HB_COMMENTLINE
        } else {
            next_state
        }
    }

    fn scripting_indicator(&self, end: isize, previous: i32) -> i32 {
        let text = range(self.doc, self.segment(), end + 1, true);
        script_indicator(&text, previous, self.asp)
    }

    fn next_mako_word(&self, start: isize) -> Vec<u8> {
        (0..MAX_LOOKAHEAD)
            .map(|offset| self.byte(start + offset))
            .enumerate()
            .take_while(|&(offset, ch)| alnum(ch) || ch == 95 || (offset > 0 && ch == 46))
            .map(|(_, ch)| ch as u8)
            .collect()
    }

    fn save_interpolation(&mut self) {
        if !self.interpolation.is_empty() {
            self.lines.insert(self.line, self.interpolation.clone());
        }
    }

    fn start_preproc(&mut self, state: i32) {
        self.before = state;
        self.mode = if self.mode == SCRIPT {
            SCRIPT_PREPROC
        } else {
            PREPROC
        };
    }

    fn finish_preproc(&mut self, c: &mut Cursor) {
        c.state = self.before;
        self.mode = if self.mode == SCRIPT_PREPROC {
            SCRIPT
        } else {
            0
        };
    }

    fn end_of_line(&mut self) {
        if self.has(FOLD_HTML | FOLD) {
            let mut lev = self.level_prev;
            if self.visible == 0 {
                lev |= FOLD_WHITE;
            }
            if self.level > self.level_prev && self.visible > 0 {
                lev |= FOLD_HEADER;
            }
            unsafe { notex_html_set_level(self.doc, self.line, lev) };
            self.visible = 0;
            self.level_prev = self.level;
        }
        let state = line_state(
            self.mode,
            self.asp,
            self.client,
            self.before,
            self.sgml_depth,
        );
        unsafe { notex_html_set_line_state(self.doc, self.line, state) };
        self.save_interpolation();
        self.line += 1;
        self.line_visible = 0;
    }

    fn tag_end(&mut self, c: &mut Cursor, style: i32, fold_xml_open: bool) {
        self.colour(c.i, style);
        c.state = if self.mode == SCRIPT {
            state_for_language(self.language)
        } else {
            SCE_H_DEFAULT
        };
        if !self.tag_no_fold && !fold_xml_open {
            self.level += self.tag_dir;
        }
        self.tag_dir = 0;
    }

    fn closed_tag(&mut self, c: &mut Cursor, style: i32, fold_xml_open: bool) {
        self.colour(c.i + 1, style);
        c.i += 1;
        c.ch = c.next;
        c.state = SCE_H_DEFAULT;
        self.tag_dir = 0;
        if fold_xml_open {
            self.level -= 1;
        }
    }

    fn classify_tag_at(&mut self, end: isize) -> i32 {
        self.tag.clear();
        for pos in self.segment()..=end {
            let ch = self.byte(pos);
            if space(ch) {
                break;
            }
            if !matches!(ch, 60 | 47) {
                let byte = ch as u8;
                self.tag.push(if self.has(CASE_SENSITIVE) {
                    byte
                } else {
                    byte.to_ascii_lowercase()
                });
            }
        }
        let xml = self.has(IS_XML);
        self.tag_no_fold = !xml && NON_FOLDING.contains(&self.tag.as_slice());
        let style = classify_tag(&self.tag, &self.styles(0, 0), xml);
        if style != SCE_H_TAGUNKNOWN {
            self.colour(end, style);
        }
        if style == SCE_H_TAG && self.has(ALLOW_SCRIPTS) && self.tag == b"script" {
            for pos in end..=end + MAX_LOOKAHEAD {
                let ch = self.byte_or(pos, 0);
                if matches!(ch, 0 | 62) {
                    break;
                }
                if ch == 47 && self.byte_or(pos + 1, 0) == 62 {
                    return style;
                }
            }
            return SCE_H_SCRIPT;
        }
        if style == SCE_H_TAG && !xml && self.tag == b"comment" {
            return SCE_H_COMMENT;
        }
        style
    }

    fn classify_attribute_at(&mut self, end: isize) {
        let word = range(self.doc, self.segment(), end + 1, true);
        let (style, language) = classify_attribute(&word, &self.styles(0, 1), &self.tag, self.mode);
        self.colour(end, style);
        self.language_attribute = language;
    }
}

impl Lexer<'_> {
    // Return true when the delimiter consumed this iteration.
    fn script_boundaries(&mut self, c: &mut Cursor, eol: bool, fold_xml_open: bool) -> bool {
        let Cursor {
            ch,
            prev,
            next,
            next2,
            print,
            ..
        } = *c;
        let xml = self.has(IS_XML);
        let mako = self.has(MAKO);
        let django = self.has(DJANGO);
        let preproc_fold = self.has(FOLD_HTML | FOLD_PREPROC);
        let in_preproc = matches!(self.mode, PREPROC | SCRIPT_PREPROC);
        if mako && ch == 35 && next == 35 {
            self.mako_comment = true;
            c.state = SCE_HP_COMMENTLINE;
        } else if mako && self.mako_comment && line_end(ch) {
            self.mako_comment = false;
            self.colour(c.i - 1, print);
            c.state = if self.language == PYTHON {
                SCE_HP_DEFAULT
            } else {
                SCE_H_DEFAULT
            };
        }
        if (eol && (!mako || self.mako_block != b"%")) || (mako && self.mako_comment) {
            return false;
        }

        if self.mode == SCRIPT && ch == 60 && next == 47 {
            if matches!(
                c.state,
                SCE_H_DOUBLESTRING
                    | SCE_H_SINGLESTRING
                    | SCE_HJ_COMMENT
                    | SCE_HJ_COMMENTDOC
                    | SCE_HBA_COMMENTLINE
                    | SCE_HJ_DOUBLESTRING
                    | SCE_HJ_SINGLESTRING
                    | SCE_HJ_REGEX
                    | SCE_HJ_TEMPLATELITERAL
                    | SCE_HB_STRING
                    | SCE_HBA_STRING
                    | SCE_HP_STRING
                    | SCE_HP_TRIPLE
                    | SCE_HP_TRIPLEDOUBLE
                    | SCE_HPHP_HSTRING
                    | SCE_HPHP_SIMPLESTRING
                    | SCE_HPHP_COMMENT
                    | SCE_HPHP_COMMENTLINE
            ) {
                return false;
            }
            let required: &[u8] =
                if matches!(c.state, SCE_HJ_COMMENTLINE | SCE_HB_COMMENTLINE) || xml {
                    b"script"
                } else if c.state == SCE_H_COMMENT {
                    b"comment"
                } else {
                    b""
                };
            if !required.iter().enumerate().all(|(offset, &b)| {
                (self.byte(c.i + 2 + offset as isize) as u8).to_ascii_lowercase() == b
            }) {
                return false;
            }
            self.colour(c.i - 1, print);
            c.state = SCE_H_TAGUNKNOWN;
            self.mode = 0;
            self.language = 0;
            self.client = JS;
            self.language_attribute = false;
            c.i += 2;
            self.visible += 2;
            self.tag_dir = -1;
            self.level -= i32::from(fold_xml_open);
            self.save_interpolation();
            self.interpolation.clear();
            return true;
        }
        if ch == 60 && next == 63 && !php_state(c.state) {
            let tag = range(self.doc, c.i + 2, c.i + 5, true);
            let tag = instruction(&tag, self.config.php, c.state, xml);
            if tag == 0 {
                return false;
            }
            self.before_language = self.language;
            self.language = if tag == 1 { XML } else { PHP };
            self.colour(c.i - 1, print);
            self.start_preproc(c.state);
            c.i += 1 + match tag {
                3 => 1,
                4 => 3,
                _ => 0,
            };
            self.visible += 1;
            self.colour(
                c.i,
                if self.language == XML {
                    SCE_H_XMLSTART
                } else {
                    SCE_H_QUESTION
                },
            );
            c.state = state_for_language(self.language);
            self.level += i32::from(preproc_fold && self.language != XML);
            c.ch = self.byte(c.i);
            return true;
        }
        if mako
            && self.language == 0
            && ((ch == 60 && matches!(next, 37))
                || (self.line_visible == 1 && (ch == 37 || ch == 47 && next == 37))
                || (ch == 36 && next == 123)
                || (ch == 60 && next == 47 && next2 == 37))
        {
            self.mako_block = match ch {
                37 | 47 => b"%".to_vec(),
                36 => b"{".to_vec(),
                _ => self.next_mako_word(c.i + if next == 47 { 3 } else { 2 }),
            };
            self.colour(c.i - 1, print);
            self.start_preproc(c.state);
            let advance = if next == 47 { 2 } else { isize::from(ch != 37) };
            c.i += advance;
            self.visible += advance;
            c.state = SCE_HP_START;
            self.language = PYTHON;
            self.colour(c.i, SCE_H_ASP);
            if !matches!(ch, 37 | 36 | 47) {
                c.i += self.mako_block.len() as isize;
                self.visible += self.mako_block.len() as isize;
                self.colour(
                    c.i,
                    if self.keyword(3, &self.mako_block) {
                        SCE_HP_WORD
                    } else {
                        SCE_H_TAGUNKNOWN
                    },
                );
            }
            c.ch = self.byte(c.i);
            return true;
        }
        if django && c.state != SCE_H_COMMENT && ch == 123 && next == 35 {
            self.colour(c.i - 1, print);
            self.start_preproc(c.state);
            self.before_language = self.language;
            c.i += 1;
            self.visible += 1;
            self.language = COMMENT;
            c.state = SCE_H_COMMENT;
            self.colour(c.i, SCE_H_ASP);
            c.ch = self.byte(c.i);
            return true;
        }
        if django && c.state == SCE_H_COMMENT && ch == 35 && next == 125 {
            self.colour(c.i - 1, print);
            c.i += 1;
            self.visible += 1;
            self.colour(c.i, SCE_H_ASP);
            self.finish_preproc(c);
            self.language = self.before_language;
            return true;
        }
        if django
            && !matches!(self.language, PYTHON | COMMENT)
            && ch == 123
            && matches!(next, 37 | 123)
        {
            self.django_block = next;
            self.colour(c.i - 1, print);
            self.start_preproc(c.state);
            c.i += 1;
            self.visible += 1;
            c.state = SCE_HP_START;
            self.before_language = self.language;
            self.language = PYTHON;
            self.colour(c.i, SCE_H_ASP);
            c.ch = self.byte(c.i);
            return true;
        }
        if ch == 60
            && next == 37
            && self.has(ASP)
            && !mako
            && !django
            && !asp_comment(c.state)
            && !php_string(c.state)
        {
            self.colour(c.i - 1, print);
            self.start_preproc(c.state);
            self.level += i32::from(preproc_fold);
            if next2 == 64 {
                c.i += 2;
                self.visible += 2;
                c.state = SCE_H_ASPAT;
                self.language = VB;
            } else if next2 == 45 && self.byte(c.i + 3) == 45 {
                self.colour(c.i + 3, SCE_H_ASP);
                c.state = SCE_H_XCCOMMENT;
                self.language = VB;
                return true;
            } else {
                let advance = if matches!(next2, 61 | 33 | 35 | 36 | 58) {
                    2
                } else {
                    1
                };
                c.i += advance;
                self.visible += advance;
                c.state = state_for_language(self.asp);
                self.language = self.asp;
            }
            self.colour(c.i, SCE_H_ASP);
            c.ch = self.byte(c.i);
            return true;
        }
        if matches!(self.language, 0 | XML | SGML_BLOCK)
            && prev == 60
            && ch == 33
            && matches!(c.state, SCE_H_DEFAULT | SCE_H_SGML_BLOCK_DEFAULT)
        {
            self.before = c.state;
            self.colour(c.i - 2, print);
            if c.state != SCE_H_SGML_BLOCK_DEFAULT && next == 45 && next2 == 45 {
                c.state = SCE_H_COMMENT;
                self.colour(c.i + 2, SCE_H_COMMENT);
                c.i += 2;
                if !xml {
                    c.next = self.byte(c.i + 1);
                    if c.next == 62 || c.next == 45 && self.byte(c.i + 2) == 62 {
                        c.i += isize::from(c.next == 45);
                        c.prev = 45;
                        c.ch = 45;
                    }
                }
            } else if c.state != SCE_H_SGML_BLOCK_DEFAULT
                && range(self.doc, c.i + 1, c.i + 8, false) == b"[CDATA["
            {
                c.state = SCE_H_CDATA;
                self.colour(c.i + 1, SCE_H_SGML_DEFAULT);
                self.colour(c.i + 6, SCE_H_SGML_COMMAND);
                self.colour(c.i + 7, SCE_H_SGML_DEFAULT);
            } else {
                self.colour(c.i, SCE_H_SGML_DEFAULT);
                self.before_language = self.language;
                self.language = SGML;
                c.state = if next == 45 && next2 == 45 {
                    c.i += 2;
                    SCE_H_SGML_COMMENT
                } else if next == 91 {
                    SCE_H_SGML_DEFAULT
                } else {
                    SCE_H_SGML_COMMAND
                };
            }
            self.level += i32::from(preproc_fold || matches!(c.state, SCE_H_COMMENT | SCE_H_CDATA));
            return true;
        }
        let template_end = in_preproc && self.language != 0 && can_terminate(c.state);
        let django_end = match self.django_block {
            37 => ch == 37 && next == 125,
            123 => ch == 125 && next == 125,
            _ => false,
        };
        let mako_end = mako && mako_ends(ch, next, &self.mako_block);
        if template_end && (mako_end || django && django_end) {
            if c.state == SCE_H_ASPAT {
                self.asp = self.scripting_indicator(c.i - 1, self.asp);
            }
            if c.state == SCE_HP_WORD {
                self.finish_word(c.state, c.i - 1);
            } else {
                self.colour(c.i - 1, print);
            }
            if mako_end {
                if (self.mako_block == b"%" && ch == 47)
                    || (!matches!(self.mako_block.as_slice(), b"%" | b"{") && ch != 62)
                {
                    c.i += 1;
                    self.visible += 1;
                }
                if self.mako_block != b"%" || ch == 47 {
                    self.colour(c.i, SCE_H_ASP);
                }
                self.language = 0;
            } else {
                c.i += 1;
                self.visible += 1;
                self.colour(c.i, SCE_H_ASP);
                self.language = self.before_language;
            }
            self.finish_preproc(c);
            return true;
        }
        if (!mako && !django && template_end && next == 62 && preproc_end(c.state, ch))
            || (self.language == SGML
                && ch == 62
                && !matches!(
                    c.state,
                    SCE_H_SGML_COMMENT | SCE_H_SGML_DOUBLESTRING | SCE_H_SGML_SIMPLESTRING
                ))
        {
            if c.state == SCE_H_ASPAT {
                self.asp = self.scripting_indicator(c.i - 1, self.asp);
            }
            match c.state {
                SCE_HJ_WORD | SCE_HB_WORD | SCE_HP_WORD | SCE_HPHP_WORD => {
                    self.finish_word(c.state, c.i - 1);
                }
                SCE_H_XCCOMMENT => self.colour(c.i - 1, c.state),
                _ => self.colour(c.i - 1, print),
            }
            if self.language != SGML {
                c.i += 1;
                self.visible += 1;
            }
            if self.language == JS
                && self
                    .interpolation
                    .last()
                    .is_some_and(|frame| frame.kind == SERVER_JS)
            {
                self.save_interpolation();
                while self
                    .interpolation
                    .last()
                    .is_some_and(|frame| frame.kind == SERVER_JS)
                {
                    self.interpolation.pop();
                }
            }
            self.colour(
                c.i,
                if ch == 37 {
                    SCE_H_ASP
                } else {
                    match self.language {
                        XML => SCE_H_XMLEND,
                        SGML => SCE_H_SGML_DEFAULT,
                        _ => SCE_H_QUESTION,
                    }
                },
            );
            self.finish_preproc(c);
            self.level -= i32::from(preproc_fold && self.language != XML);
            self.language = self.before_language;
            return true;
        }
        false
    }

    fn step(&mut self, c: &mut Cursor, fold_xml_open: bool) -> bool {
        let previous_style = c.state;
        let Cursor {
            ch,
            prev,
            prev2,
            next,
            print,
            ..
        } = *c;
        match c.state {
            SCE_H_DEFAULT => {
                if ch == 60 {
                    self.tag_dir = if next == 47 { -1 } else { 1 };
                    if fold_xml_open {
                        self.level += match next {
                            47 => -1,
                            63 | 33 | 45 | 37 => 0,
                            _ => 1,
                        };
                    }
                    self.colour(c.i - 1, print);
                    if next != 33 {
                        c.state = SCE_H_TAGUNKNOWN;
                    }
                } else if ch == 38 {
                    self.colour(c.i - 1, SCE_H_DEFAULT);
                    c.state = SCE_H_ENTITY;
                }
            }
            SCE_H_SGML_DEFAULT | SCE_H_SGML_BLOCK_DEFAULT => {
                if matches!(ch, 34 | 39) {
                    self.colour(c.i - 1, print);
                    c.state = if ch == 34 {
                        SCE_H_SGML_DOUBLESTRING
                    } else {
                        SCE_H_SGML_SIMPLESTRING
                    };
                } else if ch == 45 && prev == 45 {
                    if self.segment() <= c.i - 2 {
                        self.colour(c.i - 2, print);
                    }
                    c.state = SCE_H_SGML_COMMENT;
                } else if ch == 37 && alpha(next) {
                    self.colour(c.i - 1, print);
                    c.state = SCE_H_SGML_ENTITY;
                } else if ch == 35 {
                    self.colour(c.i - 1, print);
                    c.state = SCE_H_SGML_SPECIAL;
                } else if ch == 91 {
                    self.colour(c.i - 1, print);
                    self.colour(c.i, SCE_H_SGML_DEFAULT);
                    self.sgml_depth += 1;
                    self.language = SGML_BLOCK;
                    c.state = SCE_H_SGML_BLOCK_DEFAULT;
                } else if ch == 93 {
                    self.colour(c.i - 1, print);
                    if self.sgml_depth > 0 {
                        self.sgml_depth -= 1;
                        if self.sgml_depth == 0 {
                            self.before = SCE_H_DEFAULT;
                        }
                        self.colour(c.i, SCE_H_SGML_DEFAULT);
                        self.language = SGML;
                    } else {
                        self.colour(c.i, SCE_H_SGML_ERROR);
                    }
                    c.state = SCE_H_SGML_DEFAULT;
                }
            }
            SCE_H_SGML_COMMAND if !sgml_word(ch) => {
                if self.keyword(5, &range(self.doc, self.segment(), c.i, false)) {
                    self.colour(c.i - 1, print);
                    c.state = SCE_H_SGML_1ST_PARAM;
                } else {
                    c.state = SCE_H_SGML_ERROR;
                }
            }
            SCE_H_SGML_1ST_PARAM => {
                if ch == 45 && prev == 45 {
                    self.colour(c.i - 2, SCE_H_SGML_DEFAULT);
                    c.state = SCE_H_SGML_1ST_PARAM_COMMENT;
                } else if sgml_word(ch) {
                    self.colour(c.i - 1, SCE_H_SGML_DEFAULT);
                    let mut size = 1;
                    while html_word(self.byte(c.i + size)) {
                        size += 1;
                    }
                    self.colour(c.i + size - 1, print);
                    c.i += size - 1;
                    self.visible += size - 1;
                    c.ch = self.byte(c.i);
                    c.state = SCE_H_SGML_DEFAULT;
                    return true;
                }
            }
            SCE_H_SGML_ERROR if ch == 45 && prev == 45 => {
                self.colour(c.i - 2, print);
                c.state = SCE_H_SGML_COMMENT;
            }
            SCE_H_SGML_DOUBLESTRING if ch == 34 => {
                self.colour(c.i, print);
                c.state = SCE_H_SGML_DEFAULT;
            }
            SCE_H_SGML_SIMPLESTRING if ch == 39 => {
                self.colour(c.i, print);
                c.state = SCE_H_SGML_DEFAULT;
            }
            SCE_H_SGML_COMMENT if ch == 45 && prev == 45 => {
                self.colour(c.i, print);
                c.state = SCE_H_SGML_DEFAULT;
            }
            SCE_H_CDATA if prev2 == 93 && prev == 93 && ch == 62 => {
                self.colour(c.i - 3, print);
                self.colour(c.i, SCE_H_SGML_DEFAULT);
                c.state = SCE_H_DEFAULT;
                self.level -= 1;
            }
            SCE_H_COMMENT
                if self.language != COMMENT
                    && prev2 == 45
                    && prev == 45
                    && (ch == 62 || !self.has(IS_XML) && ch == 33 && next == 62) =>
            {
                c.i += isize::from(ch == 33);
                self.colour(c.i, print);
                c.state = SCE_H_DEFAULT;
                self.level -= 1;
            }
            SCE_H_SGML_1ST_PARAM_COMMENT if ch == 45 && prev == 45 => {
                self.colour(c.i, SCE_H_SGML_COMMENT);
                c.state = SCE_H_SGML_1ST_PARAM;
            }
            SCE_H_SGML_SPECIAL if !(65..=90).contains(&ch) => {
                self.colour(c.i - 1, print);
                c.state = if alnum(ch) {
                    SCE_H_SGML_ERROR
                } else {
                    SCE_H_SGML_DEFAULT
                };
            }
            SCE_H_SGML_ENTITY if !alnum(ch) && !matches!(ch, 45 | 46 | 95) => {
                self.colour(c.i, if ch == 59 { print } else { SCE_H_SGML_ERROR });
                c.state = if self.language == SGML_BLOCK {
                    SCE_H_SGML_BLOCK_DEFAULT
                } else {
                    SCE_H_SGML_DEFAULT
                };
            }
            SCE_H_ENTITY => {
                if ch == 59 {
                    self.colour(c.i, print);
                    c.state = SCE_H_DEFAULT;
                } else if !(alnum(ch) || matches!(ch, 46 | 35 | 45 | 95 | 58)) {
                    self.colour(c.i - 1, SCE_H_TAGUNKNOWN);
                    c.state = SCE_H_DEFAULT;
                    if !line_end(ch) {
                        // The invalid entity byte may begin a markup token.
                        c.i -= 1;
                        return true;
                    }
                }
            }
            SCE_H_TAGUNKNOWN if !(html_word(ch) || ch == 91 || ch == 47 && prev == 60) => {
                let mut style = self.classify_tag_at(c.i - 1);
                if matches!(style, SCE_H_SCRIPT | SCE_H_COMMENT) {
                    if self.tag_dir == 1 {
                        self.mode = SCRIPT;
                        self.language = if style == SCE_H_SCRIPT {
                            self.client
                        } else {
                            COMMENT
                        };
                    } else {
                        self.language = 0;
                    }
                    self.language_attribute = false;
                    style = SCE_H_TAG;
                }
                if ch == 62 {
                    self.tag_end(c, style, fold_xml_open);
                } else if ch == 47 && next == 62 {
                    if style == SCE_H_TAGUNKNOWN {
                        self.closed_tag(c, SCE_H_TAGUNKNOWN, fold_xml_open);
                    } else {
                        self.colour(c.i - 1, print);
                        self.closed_tag(c, SCE_H_TAGEND, fold_xml_open);
                    }
                } else if style != SCE_H_TAGUNKNOWN {
                    c.state = if style == SCE_H_SGML_DEFAULT {
                        self.tag_dir = 0;
                        SCE_H_SGML_DEFAULT
                    } else {
                        SCE_H_OTHER
                    };
                }
            }
            SCE_H_ATTRIBUTE if !(html_word(ch) || ch == 47) => {
                self.classify_attribute_at(c.i - 1);
                if ch == 62 {
                    self.tag_end(c, SCE_H_TAG, fold_xml_open);
                } else if ch == 61 {
                    self.colour(c.i, SCE_H_OTHER);
                    c.state = SCE_H_VALUE;
                } else {
                    c.state = SCE_H_OTHER;
                }
            }
            SCE_H_OTHER => match ch {
                62 => {
                    self.colour(c.i - 1, print);
                    self.tag_end(c, SCE_H_TAG, fold_xml_open);
                }
                34 | 39 => {
                    self.colour(c.i - 1, print);
                    c.state = if ch == 34 {
                        SCE_H_DOUBLESTRING
                    } else {
                        SCE_H_SINGLESTRING
                    };
                }
                61 => {
                    self.colour(c.i, print);
                    c.state = SCE_H_VALUE;
                }
                47 if next == 62 => {
                    self.colour(c.i - 1, print);
                    self.closed_tag(c, SCE_H_TAGEND, fold_xml_open);
                }
                63 if next == 62 => {
                    self.colour(c.i - 1, print);
                    self.closed_tag(c, SCE_H_XMLEND, false);
                }
                _ if html_word(ch) => {
                    self.colour(c.i - 1, print);
                    c.state = SCE_H_ATTRIBUTE;
                }
                _ => {}
            },
            SCE_H_DOUBLESTRING | SCE_H_SINGLESTRING
                if ch
                    == if c.state == SCE_H_DOUBLESTRING {
                        34
                    } else {
                        39
                    } =>
            {
                if self.language_attribute {
                    self.language = self.scripting_indicator(c.i, self.language);
                    self.client = self.language;
                    self.language_attribute = false;
                }
                self.colour(c.i, c.state);
                c.state = SCE_H_OTHER;
            }
            SCE_H_VALUE if !html_word(ch) => {
                if matches!(ch, 34 | 39) && prev == 61 {
                    c.state = if ch == 34 {
                        SCE_H_DOUBLESTRING
                    } else {
                        SCE_H_SINGLESTRING
                    };
                } else {
                    let first = self.byte(self.segment());
                    self.colour(
                        c.i - 1,
                        if matches!(first, 48..=57 | 46 | 45 | 35) {
                            SCE_H_NUMBER
                        } else {
                            print
                        },
                    );
                    if ch == 62 {
                        self.tag_end(c, SCE_H_TAG, false);
                    } else {
                        c.state = SCE_H_OTHER;
                    }
                }
            }
            _ if php_state(c.state) => {
                let mut php = PhpCursor {
                    position: c.i,
                    range_end: self.end,
                    state: c.state,
                    style_to_print: c.print,
                    fold_level: self.level,
                    previous: c.prev,
                    current: c.ch,
                    next: c.next,
                    after: c.next2,
                    first_visible: i32::from(self.line_visible == 1),
                    fold_heredoc: i32::from(self.has(FOLD_HTML | FOLD | FOLD_HEREDOC)),
                    number: self.php_number,
                };
                let styles = self.styles(4, 6);
                let segment = self.segment();
                php_step(
                    PhpDocument {
                        styler: self.doc,
                        delimiter: &mut self.php_delimiter,
                    },
                    styles,
                    segment,
                    &mut php,
                );
                c.i = php.position;
                c.state = php.state;
                self.level = php.fold_level;
                self.php_number = php.number;
            }
            _ => {}
        }
        embedded::step(self, c, previous_style)
    }
}

impl Lexer<'_> {
    fn run(&mut self, mut c: Cursor) {
        let fold = self.has(FOLD_HTML | FOLD);
        let fold_xml_open = self.has(IS_XML | FOLD_HTML | FOLD | FOLD_XML_OPEN);
        while c.i < self.end {
            c.prev2 = c.prev;
            c.prev = c.ch;
            if !space(c.ch)
                && !matches!(
                    c.state,
                    SCE_HJ_COMMENT | SCE_HJ_COMMENTLINE | SCE_HJ_COMMENTDOC
                )
            {
                c.prev_nonwhite = c.ch;
            }
            c.ch = self.byte(c.i);
            c.next = self.byte(c.i + 1);
            c.next2 = self.byte(c.i + 2);
            if c.ch >= 128 && unsafe { notex_html_is_lead(self.doc, c.ch) } != 0 {
                c.prev = 32;
                c.i += 2;
                continue;
            }
            if fold && (!space(c.ch) || !self.has(FOLD_COMPACT)) {
                self.visible += 1;
            }
            if !space(c.ch) {
                self.line_visible += 1;
            }
            c.print = self.print_style(c.state);
            if fold
                && (matches!(self.language, JS | PHP) && matches!(c.ch, 35 | 123 | 125 | 47 | 42)
                    || self.language == PYTHON && matches!(c.ch, 58 | 10))
            {
                self.level = fold_script(
                    self.doc,
                    c.i,
                    self.end,
                    self.language,
                    c.state,
                    self.level,
                    c.ch,
                    c.next,
                    c.next2,
                    self.has(FOLD_COMMENT),
                    self.has(MAKO),
                );
            }
            let eol = c.ch == 10 || c.ch == 13 && c.next != 10;
            if eol {
                self.end_of_line();
            }
            if !self.script_boundaries(&mut c, eol, fold_xml_open) {
                self.step(&mut c, fold_xml_open);
            }
            c.i += 1;
        }
        if matches!(
            c.state,
            SCE_HJ_WORD | SCE_HB_WORD | SCE_HP_WORD | SCE_HPHP_WORD
        ) {
            self.finish_word(c.state, self.end - 1);
        } else if self.segment() < self.end {
            self.colour(self.end - 1, self.print_style(c.state));
        }
        if fold {
            let flags = unsafe { notex_html_get_level(self.doc, self.line) } & !FOLD_NUM;
            unsafe { notex_html_set_level(self.doc, self.line, self.level_prev | flags) };
        }
        unsafe { notex_html_flush(self.doc) };
    }
}

fn previous_nonwhite(doc: *mut c_void, start: isize, language: i32) -> i32 {
    if language != JS || start == 0 {
        return 32;
    }
    for at in (1..start).rev() {
        let style = unsafe { notex_html_style(doc, at) };
        let state = if (SCE_HJA_START..=SCE_HJA_TEMPLATELITERAL).contains(&style) {
            style - 15
        } else {
            style
        };
        if !(SCE_HJ_DEFAULT..=SCE_HJ_COMMENTDOC).contains(&state) {
            if matches!(
                state,
                SCE_HJ_SYMBOLS | SCE_HJ_NUMBER | SCE_HJ_WORD | SCE_HJ_KEYWORD
            ) {
                return unsafe { notex_html_char_at(doc, at) };
            }
            break;
        }
    }
    32
}

// The Lexilla module keeps the per-lexer interpolation table in this slot.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_html_lex(
    doc: *mut c_void,
    state_slot: &mut *mut LineInterpolation,
    mut start: isize,
    length: isize,
    initial: i32,
    config: &Config,
) {
    let end = start + length;
    let php_only = config.flags & PHP_DOCUMENT != 0;
    let initial = if php_only && start == 0 {
        SCE_HPHP_DEFAULT
    } else {
        initial
    };
    let mut state = input_state(initial);
    if backtrack_state(state) {
        while start > 0 && backtrack_state(unsafe { notex_html_style(doc, start - 1) }) {
            let line = unsafe { notex_html_get_line(doc, start - 1) };
            start = unsafe { notex_html_line_start(doc, line) };
        }
        state = if start > 0 {
            unsafe { notex_html_style(doc, start - 1) }
        } else if php_only {
            SCE_HPHP_DEFAULT
        } else {
            SCE_H_DEFAULT
        };
    }
    unsafe { notex_html_start(doc, start) };
    if matches!(
        state,
        SCE_H_QUESTION | SCE_H_XMLSTART | SCE_H_XMLEND | SCE_H_ASP
    ) {
        state = SCE_H_DEFAULT;
    }
    let line = unsafe { notex_html_get_line(doc, start) };
    let saved_line = if line > 0 {
        unsafe { notex_html_get_line_state(doc, line - 1) }
    } else {
        JS << 8 | config.asp << 4
    };
    let mode = saved_line & 3;
    let before = saved_line >> 12 & 255;
    let language = if mode == SCRIPT && state == SCE_H_COMMENT {
        COMMENT
    } else {
        language_of(state)
    };
    if state_slot.is_null() {
        *state_slot = Box::into_raw(Box::default());
    }
    let lines = unsafe { &mut **state_slot };
    let interpolation = lines.get(&(line - 1)).cloned().unwrap_or_default();
    // Discard line states that may have been invalidated by edits.
    lines.split_off(&line);
    let level = unsafe { notex_html_get_level(doc, line) } & FOLD_NUM;
    let cursor = Cursor {
        i: start,
        ch: 32,
        prev: 32,
        prev2: 32,
        next: 32,
        next2: 32,
        prev_nonwhite: previous_nonwhite(doc, start, language),
        state,
        print: initial,
    };
    Lexer {
        doc,
        config,
        end,
        lines,
        mode,
        language,
        before,
        before_language: language_of(before),
        client: saved_line >> 8 & 15,
        asp: saved_line >> 4 & 15,
        interpolation,
        regex_class: false,
        line,
        level,
        level_prev: level,
        visible: 0,
        line_visible: 0,
        tag: Vec::new(),
        tag_dir: 0,
        tag_no_fold: false,
        language_attribute: false,
        prev_word: Vec::new(),
        mako_block: Vec::new(),
        mako_comment: false,
        django_block: 0,
        sgml_depth: saved_line >> 21,
        php_delimiter: Vec::new(),
        php_number: 0,
    }
    .run(cursor);
}

// The slot is either null or points to the table allocated by notex_html_lex.
#[unsafe(no_mangle)]
unsafe extern "C-unwind" fn notex_html_release(state: *mut LineInterpolation) {
    if !state.is_null() {
        drop(unsafe { Box::from_raw(state) });
    }
}
