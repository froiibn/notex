//! Free and fixed-format Fortran lexical and folding logic from LexFortran.cxx.
//! Copyright Chuan-jian Shen and Neil Hodgson. See ../../lexilla/License.txt.
use std::ffi::c_void;
use crate::lexlib::support;
use support::{Context, Source, keyword, operator};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const STRING1: i32 = 3;
const STRING2: i32 = 4;
const STRING_EOL: i32 = 5;
const OPERATOR: i32 = 6;
const IDENTIFIER: i32 = 7;
const WORD: i32 = 8;
const WORD2: i32 = 9;
const WORD3: i32 = 10;
const PREPROCESSOR: i32 = 11;
const OPERATOR2: i32 = 12;
const LABEL: i32 = 13;
const CONTINUATION: i32 = 14;
const FOLD_MASK: i32 = 0x0fff;
const FOLD_WHITE: i32 = 0x1000;
const FOLD_HEADER: i32 = 0x2000;
fn word(ch: i32) -> bool {
    (0..128).contains(&ch) && ((ch as u8).is_ascii_alphanumeric() || matches!(ch, 95 | 37))
}
fn digit(ch: i32) -> bool {
    (48..=57).contains(&ch)
}
fn alpha(ch: i32) -> bool {
    (65..=90).contains(&ch) || (97..=122).contains(&ch)
}
fn blank(ch: i32) -> bool {
    matches!(ch, 32 | 9 | 11)
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn line_end(ch: u8) -> bool {
    matches!(ch, b'\n' | b'\r')
}
fn continuation_position(source: Source, mut pos: isize) -> isize {
    while pos <= source.length() as isize {
        let ch = source.byte(pos, b' ');
        pos += 1;
        if line_end(ch) {
            break;
        }
    }
    if source.byte(pos, b' ') == b'\n' {
        pos += 1
    }
    loop {
        let ch = source.byte(pos, b' ');
        pos += 1;
        if !blank(i32::from(ch)) || pos > source.length() as isize {
            break;
        }
    }
    if source.byte(pos, b' ') == b'&' {
        loop {
            pos += 1;
            if !blank(i32::from(source.byte(pos, b' '))) {
                break;
            }
        }
    }
    pos
}

unsafe fn notex_fortran_lex(
    accessor: *mut c_void,
    words: *const c_void,
    mut start: usize,
    length: usize,
    _initial: i32,
    fixed: bool,
) {
    let source = Source(accessor);
    let end = start + length;
    let mut line_start = 0;
    let mut nonblank = 0;
    let mut previous_state = 0;
    while start > 1 && source.style(start as isize) != WORD {
        start -= 1
    }
    start = source.line_start(source.line(start as isize)) as usize;
    let initial = source.style(start as isize - 1);
    let mut sc = Context::new(source, start, end - start, initial);
    while sc.more {
        if sc.at_line_start {
            line_start = sc.current_pos;
            nonblank = 0;
            sc.set_state(DEFAULT)
        }
        if !matches!(sc.ch, 32 | 9) {
            nonblank += 1
        }
        let column = sc.current_pos - line_start;
        if fixed && !(6..72).contains(&column) {
            if column == 0 && matches!(sc.ch, 67 | 99 | 42) || sc.ch == 33 {
                let directive = [
                    b"cdec$".as_slice(),
                    b"*dec$",
                    b"!dec$",
                    b"cdir$",
                    b"*dir$",
                    b"!dir$",
                    b"cms$",
                    b"*ms$",
                    b"!ms$",
                    b"!gcc$",
                ]
                .iter()
                .any(|text| sc.matches_ignore_case(text))
                    || sc.ch_next == 36;
                sc.set_state(if directive { PREPROCESSOR } else { COMMENT });
                while !sc.at_line_end && sc.more {
                    sc.forward(1)
                }
            } else if column >= 72 {
                sc.set_state(COMMENT);
                while !sc.at_line_end && sc.more {
                    sc.forward(1)
                }
            } else if column < 5 {
                sc.set_state(if digit(sc.ch) { LABEL } else { DEFAULT })
            } else if column == 5 {
                if !matches!(sc.ch, 10 | 13) {
                    sc.set_state(CONTINUATION);
                    if !space(sc.ch) && sc.ch != 48 {
                        sc.forward_set_state(previous_state)
                    }
                } else {
                    sc.set_state(DEFAULT)
                }
            }
            sc.forward(1);
            continue;
        }
        if !fixed && sc.ch == 38 && sc.state != COMMENT {
            let mut temporary = 32;
            let mut offset = 1;
            while blank(temporary) && offset < 132 {
                temporary = sc.relative(offset);
                offset += 1
            }
            if temporary == 33 {
                sc.set_state(CONTINUATION);
                if sc.ch_next == 33 {
                    sc.forward_set_state(COMMENT)
                }
            } else if matches!(temporary, 10 | 13) {
                let state = sc.state;
                sc.set_state(CONTINUATION);
                sc.forward_set_state(DEFAULT);
                while space(sc.ch) && sc.more {
                    sc.forward(1);
                    if sc.at_line_start {
                        nonblank = 0
                    }
                    if !matches!(sc.ch, 32 | 9) {
                        nonblank += 1
                    }
                }
                if sc.ch == 38 {
                    sc.set_state(CONTINUATION);
                    sc.forward(1)
                }
                sc.set_state(state);
            }
        }
        if sc.ch == 35 && nonblank == 1 {
            sc.set_state(PREPROCESSOR);
            while !sc.at_line_end && sc.more {
                sc.forward(1)
            }
        }
        match sc.state {
            OPERATOR => sc.set_state(DEFAULT),
            NUMBER if !(word(sc.ch) || matches!(sc.ch, 39 | 34 | 46)) => sc.set_state(DEFAULT),
            IDENTIFIER if !word(sc.ch) || sc.ch == 37 => {
                let text = sc.current(100, true);
                for (slot, style) in [(0, WORD), (1, WORD2), (2, WORD3)] {
                    if keyword(words, slot, &text) {
                        sc.change_state(style);
                        break;
                    }
                }
                sc.set_state(DEFAULT);
            }
            COMMENT | PREPROCESSOR if matches!(sc.ch, 10 | 13) => sc.set_state(DEFAULT),
            STRING1 => {
                previous_state = sc.state;
                if sc.ch == 39 {
                    if sc.ch_next == 39 {
                        sc.forward(1)
                    } else {
                        sc.forward_set_state(DEFAULT);
                        previous_state = DEFAULT
                    }
                } else if sc.at_line_end {
                    sc.change_state(STRING_EOL);
                    sc.forward_set_state(DEFAULT)
                }
            }
            STRING2 => {
                previous_state = sc.state;
                if sc.at_line_end {
                    sc.change_state(STRING_EOL);
                    sc.forward_set_state(DEFAULT)
                } else if sc.ch == 34 {
                    if sc.ch_next == 34 {
                        sc.forward(1)
                    } else {
                        sc.forward_set_state(DEFAULT);
                        previous_state = DEFAULT
                    }
                }
            }
            OPERATOR2 if sc.ch == 46 => sc.forward_set_state(DEFAULT),
            CONTINUATION => sc.set_state(DEFAULT),
            LABEL
                if (!digit(sc.ch)
                    || fixed && sc.current_pos - line_start > 4
                    || digit(sc.ch) && nonblank > 5)
                => {
                    sc.set_state(DEFAULT)
                }
            _ => {}
        }
        if sc.state == DEFAULT {
            if sc.ch == 33 {
                sc.set_state(
                    if [b"!dec$".as_slice(), b"!dir$", b"!gcc$", b"!ms$"]
                        .iter()
                        .any(|text| sc.matches_ignore_case(text))
                        || sc.ch_next == 36
                    {
                        PREPROCESSOR
                    } else {
                        COMMENT
                    },
                );
            } else if !fixed && digit(sc.ch) && nonblank == 1 {
                sc.set_state(LABEL)
            } else if digit(sc.ch) || sc.ch == 46 && digit(sc.ch_next) {
                sc.set_state(NUMBER)
            } else if matches!(sc.ch, 66 | 98 | 79 | 111 | 90 | 122)
                && matches!(sc.ch_next, 34 | 39)
            {
                sc.set_state(NUMBER);
                sc.forward(1)
            } else if sc.ch == 46 && alpha(sc.ch_next) {
                sc.set_state(OPERATOR2)
            } else if (0..128).contains(&sc.ch) && (sc.ch as u8).is_ascii_alphanumeric() {
                sc.set_state(IDENTIFIER)
            } else if sc.ch == 34 {
                sc.set_state(STRING2)
            } else if sc.ch == 39 {
                sc.set_state(STRING1)
            } else if operator(sc.ch as u8 as i8 as i32) {
                sc.set_state(OPERATOR)
            }
        }
        sc.forward(1);
    }
    sc.complete();
}

fn comment(source: Source, fixed: bool, line: isize) -> (bool, isize) {
    let mut pos = source.line_start(line);
    let mut column = 0;
    while pos < source.length() as isize {
        let ch = source.byte(pos, b' ');
        if ch == b'!' || fixed && column == 0 && matches!(ch, b'c' | b'C' | b'*') {
            return (true, column);
        }
        if !blank(i32::from(ch)) || line_end(ch) {
            break;
        }
        pos += 1;
        column += 1;
    }
    (false, column)
}
struct Comments {
    back: [(bool, isize); 3],
    forward: [(bool, isize); 3],
    current: (bool, isize),
}
impl Comments {
    fn new(source: Source, fixed: bool, line: isize, total: isize) -> Self {
        let mut result = Self {
            back: [(false, 0); 3],
            forward: [(false, 0); 3],
            current: comment(source, fixed, line),
        };
        for (i, back) in result.back.iter_mut().enumerate() {
            let other = line - i as isize - 1;
            if other < 0 {
                break;
            }
            *back = comment(source, fixed, other);
            if !back.0 {
                break;
            }
        }
        for (i, forward) in result.forward.iter_mut().enumerate() {
            let other = line + i as isize + 1;
            if other >= total {
                break;
            }
            *forward = comment(source, fixed, other)
        }
        result
    }
    fn delta(&self) -> i32 {
        if !self.current.0 {
            return 0;
        }
        if !self.forward[0].0 || self.forward[0].1 != self.current.1 {
            if self
                .back
                .iter()
                .all(|&(comment, column)| comment && column == self.current.1)
            {
                return -1;
            }
        } else if (!self.back[0].0 || self.back[0].1 != self.current.1)
            && self
                .forward
                .iter()
                .all(|&(comment, column)| comment && column == self.current.1)
        {
            return 1;
        }
        0
    }
    fn step(&mut self, source: Source, fixed: bool, line: isize, total: isize) {
        if line >= total {
            return;
        }
        self.back[2] = self.back[1];
        self.back[1] = self.back[0];
        self.back[0] = self.current;
        self.current = self.forward[0];
        self.forward[0] = self.forward[1];
        self.forward[1] = self.forward[2];
        if line + 3 < total {
            self.forward[2] = comment(source, fixed, line + 3)
        } else {
            self.forward[2].0 = false
        }
    }
    fn repair(&self, source: Source, line: isize) {
        let mut window = [(false, 0); 7];
        for i in 0..3 {
            window[2 - i] = self.back[i];
            window[4 + i] = self.forward[i]
        }
        window[3] = self.current;
        let mut current = line - 2;
        let first = if current <= 0 {
            current = 0;
            (3 - line) as usize
        } else {
            1
        };
        let mut changed = false;
        let mut level = source.level(current) & FOLD_MASK;
        for index in first..=3 {
            if window[index].0 && (!window[index - 1].0 || window[index].1 != window[index - 1].1) {
                let increase = (index + 1..=index + 3)
                    .all(|next| window[next].0 && window[next].1 == window[index].1);
                level = source.level(current) & FOLD_MASK;
                if increase {
                    let header = level | FOLD_HEADER;
                    level += 1;
                    if header != source.level(current) {
                        source.set_level(current, header)
                    }
                    for next in current + 1..=line {
                        if level != source.level(next) {
                            source.set_level(next, level)
                        }
                    }
                    break;
                } else if level != source.level(current) {
                    source.set_level(current, level)
                }
                changed = true;
            } else if changed && window[index].0
                && level != source.level(current) {
                    source.set_level(current, level)
                }
            current += 1;
        }
    }
}

fn point(word: &[u8], previous: &[u8], next: u8) -> i32 {
    if previous == b"module" && matches!(word, b"subroutine" | b"function") {
        return 0;
    }
    if matches!(
        word,
        b"associate"
            | b"block"
            | b"blockdata"
            | b"select"
            | b"selecttype"
            | b"selectcase"
            | b"do"
            | b"enum"
            | b"function"
            | b"interface"
            | b"module"
            | b"program"
            | b"subroutine"
            | b"then"
            | b"enumeration"
            | b"critical"
            | b"submodule"
    ) || word == b"type" && next != b'(' && previous != b"enumeration"
    {
        return i32::from(previous != b"end");
    }
    if word == b"end" && !matches!(next, b'=' | b'(')
        || matches!(
            word,
            b"endassociate"
                | b"endblock"
                | b"endblockdata"
                | b"endselect"
                | b"enddo"
                | b"endenum"
                | b"endif"
                | b"endforall"
                | b"endfunction"
                | b"endinterface"
                | b"endmodule"
                | b"endprogram"
                | b"endsubroutine"
                | b"endtype"
                | b"endwhere"
                | b"endcritical"
                | b"endsubmodule"
                | b"endteam"
        )
        || previous == b"module" && word == b"procedure"
    {
        return -1;
    }
    if previous == b"end" && word == b"if" {
        return 0;
    }
    if previous == b"type" && word == b"is" {
        return -1;
    }
    if previous == b"end" && word == b"procedure" || word == b"endprocedure" {
        return 1;
    }
    i32::from(previous == b"change" && word == b"team")
}
fn fold_word(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'_')
}

unsafe fn notex_fortran_fold(
    accessor: *mut c_void,
    mut start: usize,
    length: usize,
    initial: i32,
    fixed: bool,
) {
    let source = Source(accessor);
    let comments = source.property("fold.comment", 1) != 0;
    let compact = source.property("fold.compact", 1) != 0;
    let end = start + length;
    let mut visible = 0;
    let mut line = source.line(start as isize);
    let mut previous_line = false;
    if line > 0 {
        line -= 1;
        start = source.line_start(line) as usize;
        previous_line = true
    }
    let mut next_ch = source.byte(start as isize, b' ');
    let mut next_style = source.style(start as isize);
    let mut style = initial;
    let total = source.line(source.length() as isize - 1) + 1;
    let mut comment_lines = Comments::new(source, fixed, line, total);
    if comments {
        comment_lines.repair(source, line)
    }
    let mut level = source.level(line) & FOLD_MASK;
    let mut delta = 0;
    let mut word_start = 0;
    let mut previous_word = Vec::new();
    for pos in start..end {
        let ch = next_ch;
        next_ch = source.byte(pos as isize + 1, b' ');
        let mut next_nonblank = next_ch;
        let mut next_eol = line_end(next_nonblank);
        let mut next = pos + 1;
        while blank(i32::from(next_nonblank)) && next < end {
            next += 1;
            next_nonblank = source.byte(next as isize, b' ');
            if line_end(next_nonblank) {
                next_eol = true
            }
        }
        if !next_eol && next == end {
            next_eol = true
        }
        let previous_style = style;
        style = next_style;
        next_style = source.style(pos as isize + 1);
        let at_end = ch == b'\n' || ch == b'\r' && next_ch != b'\n';
        if ((fixed && previous_style == CONTINUATION)
            || matches!(previous_style, DEFAULT | OPERATOR))
            && matches!(style, WORD | LABEL)
        {
            word_start = pos
        }
        if style == WORD && fold_word(ch) && !fold_word(next_ch) {
            let text = source.range(word_start, pos + 1, 32, true);
            if text == b"forall" || text == b"where" && previous_word != b"else" {
                if previous_word != b"end" {
                    next = pos + 1;
                    while next < end && source.byte(next as isize, b' ') != b'(' {
                        next += 1
                    }
                    let brace_style = source.style(next as isize);
                    let mut depth = 1;
                    while next < end {
                        next += 1;
                        let c = source.byte(next as isize, b' ');
                        if source.style(next as isize) == brace_style {
                            if c == b'(' {
                                depth += 1
                            }
                            if c == b')' {
                                depth -= 1
                            }
                            if depth == 0 {
                                break;
                            }
                        }
                    }
                    let mut continuation_line = line;
                    while next < end {
                        next += 1;
                        let c = source.byte(next as isize, b' ');
                        let style = source.style(next as isize);
                        if !line_end(c) && (style == COMMENT || blank(i32::from(c))) {
                            continue;
                        }
                        if fixed {
                            if !line_end(c) {
                                break;
                            } else if continuation_line < source.line(source.length() as isize - 1)
                            {
                                continuation_line += 1;
                                next = source.line_start(continuation_line) as usize;
                                let marker = source.byte(next as isize + 5, b' ');
                                if source.style(next as isize + 5) == CONTINUATION
                                    && !blank(i32::from(marker))
                                    && marker != b'0'
                                {
                                    next += 5;
                                    continue;
                                } else {
                                    delta += 1;
                                    break;
                                }
                            }
                        } else if c == b'&' && style == CONTINUATION {
                            next = continuation_position(source, next as isize + 1) as usize;
                            continue;
                        } else if line_end(c) {
                            delta += 1;
                            break;
                        } else {
                            break;
                        }
                    }
                }
            } else {
                let word_delta = point(&text, &previous_word, next_nonblank);
                delta += word_delta;
                if text == b"else" && (next_eol || next_nonblank == b'!')
                    || previous_word == b"else" && text == b"where"
                    || text == b"elsewhere"
                {
                    if !previous_line {
                        level -= 1
                    }
                    delta += 1;
                } else if previous_word == b"else" && text == b"if" || text == b"elseif" {
                    if !previous_line {
                        level -= 1
                    }
                } else if previous_word == b"select"
                    && matches!(text.as_slice(), b"case" | b"type" | b"rank")
                    || matches!(text.as_slice(), b"selectcase" | b"selecttype")
                {
                    delta += 2
                } else if text == b"case" && next_nonblank == b'('
                    || previous_word == b"case" && text == b"default"
                    || previous_word == b"type" && text == b"is"
                    || previous_word == b"class" && matches!(text.as_slice(), b"is" | b"default")
                {
                    if !previous_line {
                        level -= 1
                    }
                    delta += 1;
                } else if previous_word == b"end" && text == b"select" || text == b"endselect" {
                    delta -= 2
                }
                if text == b"do" && next_nonblank.is_ascii_digit() {
                    delta -= word_delta
                }
            }
            previous_word = text;
        }
        if at_end {
            if comments {
                delta += comment_lines.delta()
            }
            let mut stored = level;
            if visible == 0 && compact {
                stored |= FOLD_WHITE
            }
            if delta > 0 && visible > 0 {
                stored |= FOLD_HEADER
            }
            if stored != source.level(line) {
                source.set_level(line, stored)
            }
            line += 1;
            level += delta;
            delta = 0;
            visible = 0;
            previous_word.clear();
            previous_line = false;
            if comments {
                comment_lines.step(source, fixed, line, total)
            }
        }
        if !space(i32::from(ch)) {
            visible += 1
        }
    }
}

// Lexilla's catalogue entries, formerly the native adapter.
fn lexilla_lex_fortran(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_fortran_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init, false) }
    }
}

fn lexilla_lex_f77(start: usize, length: isize, init: i32, words: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_fortran_lex(support::Source::of(styler).0, crate::lexlib::module::words_pointer(words), start, length as usize, init, true) }
    }
}

fn lexilla_fold_fortran(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_fortran_fold(support::Source::of(styler).0, start, length as usize, init, false) }
    }
}

fn lexilla_fold_f77(start: usize, length: isize, init: i32, _: crate::lexlib::module::Keywords, styler: &mut crate::lexlib::accessor::Accessor) {
    if crate::lexlib::module::valid_range(start, length, styler.length()) {
        unsafe { notex_fortran_fold(support::Source::of(styler).0, start, length as usize, init, true) }
    }
}

pub static MODULE: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 36, // SCLEX_FORTRAN
    name: c"fortran",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_fortran, folder: Some(lexilla_fold_fortran), classes: &[] },
    word_list_descriptions: Some(&[c"Primary keywords and identifiers", c"Intrinsic functions", c"Extended and user defined functions"]),
};

pub static MODULE_F77: crate::lexlib::module::LexerModule = crate::lexlib::module::LexerModule {
    language: 37, // SCLEX_F77
    name: c"f77",
    create: crate::lexlib::module::Create::Functions { lexer: lexilla_lex_f77, folder: Some(lexilla_fold_f77), classes: &[] },
    word_list_descriptions: Some(&[c"Primary keywords and identifiers", c"Intrinsic functions", c"Extended and user defined functions"]),
};
