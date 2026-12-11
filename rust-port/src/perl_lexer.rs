//! Perl lexical and fold algorithms migrated from LexPerl.cxx.
//! Copyright Neil Hodgson and Kein-Hong Man. See lexilla/License.txt.
use crate::lexlib::support;
use std::ffi::c_void;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const ERROR: i32 = 1;
const COMMENT: i32 = 2;
const POD: i32 = 3;
const NUMBER: i32 = 4;
const WORD: i32 = 5;
const STRING: i32 = 6;
const CHARACTER: i32 = 7;
const OP: i32 = 10;
const IDENT: i32 = 11;
const SCALAR: i32 = 12;
const ARRAY: i32 = 13;
const HASH: i32 = 14;
const SYMBOL: i32 = 15;
const REGEX: i32 = 17;
const REGSUBST: i32 = 18;
const BACKTICKS: i32 = 20;
const DATA: i32 = 21;
const HERE_DELIM: i32 = 22;
const HERE_Q: i32 = 23;
const HERE_QQ: i32 = 24;
const HERE_QX: i32 = 25;
const Q: i32 = 26;
const QQ: i32 = 27;
const QX: i32 = 28;
const QR: i32 = 29;
const QW: i32 = 30;
const POD_VERB: i32 = 31;
const PROTOTYPE: i32 = 40;
const FORMAT_IDENT: i32 = 41;
const FORMAT: i32 = 42;
const STRING_VAR: i32 = 43;
const XLAT: i32 = 44;
const SHIFT: i32 = 37;
fn member(ch: i32, s: &[u8]) -> bool {
    (0..128).contains(&ch) && s.contains(&(ch as u8))
}
fn digit(ch: i32, base: i32) -> bool {
    ch >= 48 && ch < 48 + base.min(10)
        || base > 10 && ((ch >= 65 && ch < 65 + base - 10) || (ch >= 97 && ch < 97 + base - 10))
}
fn alpha(ch: i32) -> bool {
    member(ch, b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ")
}
fn space(ch: i32) -> bool {
    ch == 32 || (9..=13).contains(&ch)
}
fn tab_space(ch: i32) -> bool {
    ch == 32 || ch == 9
}
fn word_start(ch: i32) -> bool {
    alpha(ch) || ch == 95 || ch >= 128
}
fn word(ch: i32) -> bool {
    word_start(ch) || digit(ch, 10)
}
fn variable(ch: i32) -> bool {
    word(ch) || member(ch, b"#$_'")
}
fn special(ch: i32) -> bool {
    member(ch, b"\"$;<>&`'+,./\\%:=~!?@[]")
}
fn control(ch: i32) -> bool {
    member(ch, b"ACDEFHILMNOPRSTVWX")
}
fn operator(ch: i32) -> bool {
    member(ch, b"^&\\()-+=|{}[]:;>,?!.~")
}
fn opposite(ch: i32) -> i32 {
    match ch {
        40 => 41,
        91 => 93,
        123 => 125,
        60 => 62,
        _ => ch,
    }
}
fn num_style(state: i32) -> i32 {
    match state {
        6 | 7 => STRING,
        8 => ERROR,
        _ => NUMBER,
    }
}
fn skip(s: Source, pos: &mut usize) {
    while *pos > 0 {
        if !matches!(s.style(*pos as isize), DEFAULT | COMMENT) {
            break;
        }
        *pos -= 1;
    }
}
fn previous_lexeme(s: Source, pos: &mut usize, style: &mut i32) -> i32 {
    skip(s, pos);
    if *pos == 0 {
        return 0;
    }
    let mut n = 1;
    *style = s.style(*pos as isize);
    while *pos > 0 && s.style(*pos as isize - 1) == *style {
        *pos -= 1;
        n += 1;
    }
    n
}
fn brace_before(s: Source, mut pos: usize) -> i32 {
    let mut count = 1;
    if pos == 0 {
        return DEFAULT;
    }
    pos -= 1;
    while pos > 0 {
        if s.style(pos as isize) == OP {
            let ch = s.byte(pos as isize, 32);
            if ch == 59 {
                break;
            } else if ch == 125 {
                count += 1;
            } else if ch == 123 {
                count -= 1;
                if count == 0 {
                    break;
                }
            }
        }
        pos -= 1;
    }
    if pos > 0 && count == 0 {
        pos -= 1;
        skip(s, &mut pos);
        s.style(pos as isize)
    } else {
        DEFAULT
    }
}
fn identifier_before(s: Source, mut pos: usize) -> i32 {
    if s.byte(pos as isize, 32) == 62 {
        return 1;
    }
    while pos > 0 && s.style(pos as isize) == IDENT {
        pos -= 1;
    }
    while pos > 0 {
        match s.style(pos as isize) {
            DEFAULT | COMMENT => {}
            OP => {
                if s.matches(pos as isize - 1, b"->") || s.matches(pos as isize - 1, b"::") {
                    return 2;
                }
            }
            _ => return 3,
        }
        pos -= 1;
    }
    0
}
fn disambiguate(s: Source, bk: usize, mut fw: usize, flag: i32, back: usize, end: usize) -> i32 {
    if flag == 0 {
        return 0;
    }
    let more = back <= s.line_start(s.line(bk as isize)) as usize;
    let pos = back.wrapping_sub(1) as isize;
    let mut ch = s.byte(pos, 32) as i32;
    let mut brace = false;
    let mut result = 0;
    if ch == 123 && !more {
        brace = true;
    } else if (ch == 38 && s.byte(pos - 1, 32) != 38)
        || s.matches(pos - 1, b"->")
        || s.matches(pos - 1, b"::")
        || s.matches(pos - 2, b"sub")
        || s.matches(pos - 5, b"method")
    {
        result |= 1;
    }
    if member(ch, b"{([,") && fw < end {
        loop {
            ch = s.byte(fw as isize, 32) as i32;
            if !tab_space(ch) || fw >= end {
                break;
            }
            fw += 1;
        }
        if (ch == 125 && brace) || s.matches(fw as isize, b"=>") {
            result |= 2;
        }
    }
    result
}
fn pod_scan(s: Source, pos: &mut usize, end: usize) -> i32 {
    let mut state = -1;
    while *pos < end {
        let ch = s.byte(*pos as isize, 32) as i32;
        if ch == 10 || ch == 13 {
            if ch == 13 && s.byte(*pos as isize + 1, 32) == 10 {
                *pos += 1;
            }
            break;
        }
        if tab_space(ch) {
            if state == -1 {
                state = DEFAULT;
            }
        } else if state == DEFAULT {
            state = POD_VERB;
        } else if state != POD_VERB {
            state = POD;
        }
        *pos += 1;
    }
    if state == -1 { DEFAULT } else { state }
}
fn sub_prototype(s: Source, mut bk: usize) -> bool {
    s.flush();
    let mut state = 0;
    loop {
        let mut style2 = DEFAULT;
        let mut pos2 = bk;
        let n2 = previous_lexeme(s, &mut pos2, &mut style2);
        let mut style1 = DEFAULT;
        let mut pos1 = pos2;
        pos1 = pos1.saturating_sub(1);
        let n1 = previous_lexeme(s, &mut pos1, &mut style1);
        if n1 == 0 || n2 == 0 {
            break;
        }
        if style1 == OP && n1 == 1 && s.byte(pos1 as isize, 32) == 58 {
            if style2 == IDENT || style2 == WORD {
                if n2 == 9 && s.matches(pos2 as isize, b"prototype") {
                    if state == 0 {
                        state = 1;
                    } else {
                        break;
                    }
                } else if state == 1 || state == 2 {
                    state = 2;
                } else {
                    break;
                }
            } else {
                break;
            }
        } else if style1 == OP && n1 == 2 && s.matches(pos1 as isize, b"::") {
            if style2 == IDENT {
                state = 3;
            } else {
                break;
            }
        } else if (style1 == WORD || style1 == IDENT)
            && ((n1 == 3 && s.matches(pos1 as isize, b"sub"))
                || (n1 == 6 && s.matches(pos1 as isize, b"method")))
        {
            if style2 == IDENT {
                state = 4;
            } else {
                break;
            }
        } else {
            break;
        }
        bk = pos1;
        bk = bk.saturating_sub(1);
        if state == 4 {
            break;
        }
    }
    state == 4
}
fn input_symbol(sc: &Context) -> isize {
    let mut n = 0;
    loop {
        n += 1;
        match sc.relative_character(n) {
            0 | 10 | 13 => return 0,
            62 => return if sc.matches(b"<=>") { 0 } else { n },
            _ => {}
        }
    }
}
fn interpolate(sc: &mut Context, mut max: isize, pattern: bool) {
    while max > 0 {
        let mut var = false;
        let mut n = 0;
        if max > 1 && member(sc.ch, b"$@") {
            let mut braces = false;
            n = 1;
            if sc.ch == 36 && sc.ch_next == 35 {
                n += 1;
            }
            while max > n && sc.relative_character(n) == 36 {
                n += 1;
            }
            if max > n && sc.relative_character(n) == 123 {
                n += 1;
                braces = true;
            }
            if max > n {
                let c = sc.relative_character(n);
                if word_start(c) {
                    n += 1;
                    var = true;
                    while max > n && word(sc.relative_character(n)) {
                        n += 1;
                    }
                } else if braces && digit(c, 10) && n == 2 {
                    n += 1;
                    var = true;
                }
            }
            if braces {
                if max > n && sc.relative_character(n) == 125 {
                    n += 1;
                } else {
                    var = false;
                }
            }
        }
        if !var && max > 1 {
            let c = sc.ch_next;
            if sc.ch == 36 {
                n = 1;
                if digit(c, 10) {
                    n += 1;
                    var = true;
                    while max > n && digit(sc.relative_character(n), 10) {
                        n += 1;
                    }
                } else if special(c) || (!pattern && member(c, b"()|")) {
                    n += 1;
                    var = true;
                } else if c == 94 {
                    n += 1;
                    if max > n && control(sc.relative_character(n)) {
                        n += 1;
                        var = true;
                    }
                }
            } else if sc.ch == 64 {
                n = 1;
                if !pattern && member(c, b"+-") {
                    n += 1;
                    var = true;
                }
            }
        }
        if var {
            if sc.state < STRING_VAR {
                let state = sc.state;
                sc.set_state(state + SHIFT);
            }
            sc.forward(n);
            max -= n;
        } else {
            if sc.state >= STRING_VAR {
                let state = sc.state;
                sc.set_state(state - SHIFT);
            }
            sc.forward(1);
            max -= 1;
        }
    }
    if sc.state >= STRING_VAR {
        let state = sc.state;
        sc.set_state(state - SHIFT);
    }
}
#[derive(Default)]
struct HereDoc {
    state: i32,
    quote: i32,
    quoted: bool,
    strip_indent: bool,
    delimiter: Vec<u8>,
}
struct Quote {
    rep: i32,
    count: i32,
    up: i32,
    down: i32,
}
impl Quote {
    fn new(rep: i32) -> Self {
        Self {
            rep,
            count: 0,
            up: 0,
            down: 0,
        }
    }
    fn open(&mut self, ch: i32) {
        self.count += 1;
        self.up = ch;
        self.down = opposite(ch);
    }
}
fn perl_token(s: Source, start: usize, end: usize) -> Vec<u8> {
    s.range(start, start + (end - start).min(30), 31, false)
}
unsafe fn notex_perl_lex(
    raw: *mut c_void,
    words: *const c_void,
    mut start: usize,
    length: usize,
    mut init: i32,
) {
    let s = Source(raw);
    let mut here = HereDoc::default();
    let mut quote = Quote::new(1);
    let mut num = 5;
    let mut dots = 0;
    let end = start + length;
    if matches!(init, HERE_Q | HERE_QQ | HERE_QX | FORMAT | 61 | 62) {
        let delim = if init == FORMAT {
            FORMAT_IDENT
        } else {
            HERE_DELIM
        };
        while start > 1 && s.style(start as isize) != delim {
            start -= 1;
        }
        start = s.line_start(s.line(start as isize)) as usize;
        init = s.style(start as isize - 1);
    }
    if matches!(
        init,
        STRING | QQ | BACKTICKS | QX | REGEX | QR | REGSUBST | 43 | 64 | 57 | 65 | 54 | 66 | 55
    ) {
        let other = if init >= STRING_VAR {
            init - SHIFT
        } else {
            init + SHIFT
        };
        while start > 1 {
            let st = s.style(start as isize - 1);
            if st != init && st != other {
                break;
            }
            start -= 1;
        }
        init = DEFAULT;
    } else if matches!(
        init,
        Q | QW | XLAT | CHARACTER | NUMBER | IDENT | ERROR | PROTOTYPE
    ) {
        while start > 1 && s.style(start as isize - 1) == init {
            start -= 1;
        }
        init = DEFAULT;
    } else if init == POD || init == POD_VERB {
        let mut ln = s.line(start as isize);
        if ln > 0 {
            ln -= 1;
            init = s.style(s.line_start(ln));
            if init == POD || init == POD_VERB {
                while ln > 0 && s.line_state(ln) == DEFAULT {
                    ln -= 1;
                }
            }
            ln += 1;
            start = s.line_start(ln) as usize;
            init = s.style(start as isize - 1);
        } else {
            start = 0;
            init = DEFAULT;
        }
    }
    let mut back_flag = 0;
    let mut back_pos = start;
    if back_pos > 0 {
        back_pos -= 1;
        skip(s, &mut back_pos);
        back_flag = match s.style(back_pos as isize) {
            OP => 1,
            WORD => 2,
            _ => 0,
        };
        back_pos += 1;
    }
    let mut sc = Context::new(s, start, end - start, init);
    while sc.more {
        match sc.state {
            OP => {
                sc.set_state(DEFAULT);
                back_flag = 1;
                back_pos = sc.current_pos;
            }
            IDENT => {
                if (!word(sc.ch) && sc.ch != 39) || sc.matches(b"..") || sc.ch_prev == 62 {
                    sc.set_state(DEFAULT);
                }
            }
            WORD => {
                if !word(sc.ch) {
                    let text = sc.current(100, false);
                    if text == b"__DATA__" || text == b"__END__" {
                        sc.change_state(DATA);
                    } else {
                        if text == b"format" {
                            sc.set_state(FORMAT_IDENT);
                            here.state = 0;
                        } else {
                            sc.set_state(DEFAULT);
                        }
                        back_flag = 2;
                        back_pos = sc.current_pos;
                    }
                }
            }
            SCALAR | ARRAY | HASH | SYMBOL => {
                if sc.matches(b"::") {
                    sc.forward(1);
                } else if !variable(sc.ch) {
                    if sc.length_current() == 1 {
                        sc.forward(1);
                    }
                    sc.set_state(DEFAULT);
                }
            }
            NUMBER => 'number: {
                if sc.ch == 46 {
                    if sc.ch_next == 46 {
                    } else if num <= 3 {
                        sc.set_state(OP);
                        break 'number;
                    } else {
                        dots += 1;
                        if num == 5 {
                            if dots <= 1 {
                                break 'number;
                            }
                            if digit(sc.ch_next, 10) {
                                num = 6;
                                break 'number;
                            }
                        } else if num == 4 {
                            if dots <= 1 && digit(sc.ch_next, 16) {
                                break 'number;
                            }
                            sc.set_state(OP);
                            break 'number;
                        } else if digit(sc.ch_next, 10) {
                            break 'number;
                        }
                    }
                } else if sc.ch == 95 {
                    break 'number;
                } else if num == 5 {
                    if member(sc.ch, b"Ee") {
                        num = 3;
                        if member(sc.ch_next, b"+-") {
                            sc.forward(1);
                        }
                        break 'number;
                    } else if digit(sc.ch, 10) {
                        break 'number;
                    }
                } else if num == 4 {
                    if member(sc.ch, b"Pp") {
                        num = 3;
                        if member(sc.ch_next, b"+-") {
                            sc.forward(1);
                        }
                        break 'number;
                    } else if digit(sc.ch, 16) {
                        break 'number;
                    }
                } else if num == 6 || num == 7 {
                    if digit(sc.ch, 10) {
                        break 'number;
                    }
                    if word(sc.ch) && dots == 0 {
                        sc.change_state(IDENT);
                        break 'number;
                    }
                } else if digit(sc.ch, 10) {
                    if num == 3 || (num == 2 && sc.ch <= 55) || (num == 1 && sc.ch <= 49) {
                        break 'number;
                    }
                    num = 8;
                    break 'number;
                }
                sc.change_state(num_style(num));
                sc.set_state(DEFAULT);
            }
            COMMENT => {
                if sc.at_line_start {
                    sc.set_state(DEFAULT);
                }
            }
            HERE_DELIM => {
                if here.state == 0 {
                    let mut delim = sc.ch_next;
                    let mut ws = 0;
                    here.state = 1;
                    here.quote = delim;
                    here.quoted = false;
                    here.strip_indent = false;
                    here.delimiter.clear();
                    if delim == 126 {
                        sc.forward(1);
                        here.strip_indent = true;
                        delim = sc.ch_next;
                        here.quote = delim;
                    }
                    if tab_space(delim) {
                        let mut i = sc.current_pos + 1;
                        while i < end && tab_space(delim) {
                            i += 1;
                            delim = s.byte(i as isize, 32) as i32;
                        }
                        ws = i - sc.current_pos - 1;
                    }
                    if member(delim, b"'\"`") {
                        sc.forward(ws as isize + 1);
                        here.quote = delim;
                        here.quoted = true;
                    } else if (ws == 0 && (digit(sc.ch_next, 10) || member(sc.ch_next, b"=$@")))
                        || ws > 0
                    {
                        sc.change_state(OP);
                        sc.forward_set_state(DEFAULT);
                        back_flag = 1;
                        back_pos = sc.current_pos;
                        here.state = 0;
                    } else if ws == 0 && here.quote == 92 {
                        sc.forward(1);
                    }
                } else if here.state == 1 {
                    back_flag = 0;
                    if here.quoted {
                        if sc.ch == here.quote {
                            sc.forward_set_state(DEFAULT);
                        } else if !sc.at_line_end {
                            if sc.ch == 92 && sc.ch_next == here.quote {
                                sc.forward(1);
                            }
                            if sc.ch != 13 {
                                for i in 0..sc.width {
                                    here.delimiter.push(s.byte(sc.current_pos as isize + i, 32));
                                }
                            }
                        }
                    } else if word(sc.ch) && sc.ch < 128 {
                        here.delimiter.push(sc.ch as u8);
                    } else {
                        sc.set_state(DEFAULT);
                    }
                    if here.delimiter.len() >= 251 {
                        sc.set_state(ERROR);
                        here.state = 0;
                    }
                }
            }
            HERE_Q | HERE_QQ | HERE_QX => 'here: {
                sc.complete();
                if here.strip_indent {
                    while tab_space(sc.ch) && !sc.at_line_end {
                        sc.forward(1);
                    }
                }
                if here.delimiter.is_empty() || sc.matches(&here.delimiter) {
                    let c = sc.relative(here.delimiter.len() as isize);
                    if c == 13 || c == 10 {
                        sc.forward_bytes(here.delimiter.len() as isize);
                        sc.set_state(DEFAULT);
                        back_flag = 0;
                        here.state = 0;
                        if !sc.at_line_end {
                            sc.forward(1);
                        }
                        break 'here;
                    }
                }
                if sc.state == HERE_Q {
                    while !sc.at_line_end {
                        sc.forward(1);
                    }
                    break 'here;
                }
                while !sc.at_line_end {
                    let mut n = 0;
                    let mut end_type = 0;
                    loop {
                        let c = sc.relative_character(n);
                        if c == 0 {
                            break;
                        }
                        if c == 92 {
                            end_type = 1;
                            break;
                        } else if c == 13 || c == 10 {
                            end_type = 2;
                            break;
                        }
                        n += 1;
                    }
                    if n > 0 {
                        interpolate(&mut sc, n, false);
                    }
                    if end_type == 1 {
                        sc.forward(1);
                        if sc.ch != 13 && sc.ch != 10 {
                            sc.forward(1);
                        }
                    } else if !sc.at_line_end {
                        sc.forward(1);
                    }
                }
            }
            POD | POD_VERB => 'pod: {
                let mut fw = sc.current_pos;
                let ln = s.line(fw as isize);
                if sc.at_line_start && sc.matches(b"=cut") {
                    sc.set_state(POD);
                    sc.forward(4);
                    sc.set_state(DEFAULT);
                    s.set_line_state(ln, POD);
                    break 'pod;
                }
                let mut pod = pod_scan(s, &mut fw, end);
                s.set_line_state(ln, pod);
                if pod == DEFAULT {
                    if sc.state == POD_VERB {
                        let mut fw2 = fw;
                        while fw2 < end.wrapping_sub(1) && pod == DEFAULT {
                            fw = fw2;
                            fw2 += 1;
                            pod = pod_scan(s, &mut fw2, end);
                            s.set_line_state(s.line(fw2 as isize), pod);
                        }
                        if pod == POD {
                            sc.set_state(POD);
                        } else {
                            fw = fw2;
                        }
                    }
                } else {
                    if (pod == POD_VERB && s.line_state(ln - 1) == POD)
                        || (pod == POD && s.line_state(ln - 1) == POD_VERB)
                    {
                        pod = if pod == POD_VERB { POD } else { POD_VERB };
                        s.set_line_state(ln, pod);
                    }
                    sc.set_state(pod);
                }
                sc.forward_bytes(fw.wrapping_sub(sc.current_pos) as isize);
            }
            REGEX | QR => {
                if quote.rep <= 0 {
                    if !alpha(sc.ch) {
                        sc.set_state(DEFAULT);
                    }
                } else if quote.up == 0 && !space(sc.ch) {
                    quote.open(sc.ch);
                } else {
                    let mut n = 0;
                    let mut end_type = 0;
                    loop {
                        let c = sc.relative_character(n);
                        if c == 0 || space(c) {
                            break;
                        }
                        if c == 92 && quote.up != 92 {
                            end_type = 1;
                            break;
                        } else if c == quote.down {
                            quote.count -= 1;
                            if quote.count == 0 {
                                quote.rep -= 1;
                                break;
                            }
                        } else if c == quote.up {
                            quote.count += 1;
                        }
                        n += 1;
                    }
                    if n > 0 {
                        if quote.up != 39 {
                            interpolate(&mut sc, n, true);
                        } else {
                            sc.forward(n);
                        }
                    }
                    if end_type == 1 {
                        sc.forward(1);
                    }
                }
            }
            REGSUBST | XLAT => {
                if quote.rep <= 0 {
                    if !alpha(sc.ch) {
                        sc.set_state(DEFAULT);
                    }
                } else if quote.up == 0 && !space(sc.ch) {
                    quote.open(sc.ch);
                } else {
                    let mut n = 0;
                    let mut end_type = 0;
                    let pattern = quote.rep == 2;
                    loop {
                        let c = sc.relative_character(n);
                        if c == 0 {
                            break;
                        }
                        if c == 92 && quote.up != 92 {
                            end_type = 2;
                            break;
                        } else if quote.count == 0 && quote.rep == 1 {
                            if space(c) {
                            } else if c == 35 && tab_space(sc.relative_character(n - 1)) {
                                end_type = 3;
                            } else {
                                quote.open(c);
                            }
                            break;
                        } else if c == quote.down {
                            quote.count -= 1;
                            if quote.count == 0 {
                                quote.rep -= 1;
                                end_type = 1;
                            }
                            if quote.up == quote.down {
                                quote.count += 1;
                            }
                            if end_type == 1 {
                                break;
                            }
                        } else if c == quote.up {
                            quote.count += 1;
                        } else if space(c) {
                            break;
                        }
                        n += 1;
                    }
                    if n > 0 {
                        if sc.state == REGSUBST && quote.up != 39 {
                            interpolate(&mut sc, n, pattern);
                        } else {
                            sc.forward(n);
                        }
                    }
                    if end_type == 2 {
                        sc.forward(1);
                    } else if end_type == 3 {
                        sc.set_state(DEFAULT);
                    }
                }
            }
            Q | QQ | QX | QW | STRING | CHARACTER | BACKTICKS => {
                if quote.down == 0 && !space(sc.ch) {
                    quote.open(sc.ch);
                } else {
                    let mut n = 0;
                    let mut end_type = 0;
                    loop {
                        let c = sc.relative_character(n);
                        if c == 0 || space(c) {
                            break;
                        }
                        if c == 92 && quote.up != 92 {
                            end_type = 2;
                            break;
                        } else if c == quote.down {
                            quote.count -= 1;
                            if quote.count == 0 {
                                end_type = 3;
                                break;
                            }
                        } else if c == quote.up {
                            quote.count += 1;
                        }
                        n += 1;
                    }
                    if n > 0 {
                        if matches!(sc.state, STRING | QQ | BACKTICKS)
                            || (sc.state == QX && quote.up != 39)
                        {
                            interpolate(&mut sc, n, false);
                        } else {
                            sc.forward(n);
                        }
                    }
                    if end_type == 2 {
                        sc.forward(1);
                    } else if end_type == 3 {
                        sc.forward_set_state(DEFAULT);
                    }
                }
            }
            PROTOTYPE => {
                let mut i = 0;
                while member(sc.relative(i), b"\\[$@%&*+];_ \t") {
                    i += 1;
                }
                if sc.relative(i) == 41 {
                    sc.forward_bytes(i);
                    sc.forward_set_state(DEFAULT);
                } else {
                    sc.change_state(OP);
                    sc.set_state(DEFAULT);
                }
            }
            FORMAT => {
                sc.complete();
                if sc.ch == 46 {
                    sc.forward(1);
                    if sc.at_line_end || (sc.ch == 13 && sc.ch_next == 10) {
                        sc.set_state(DEFAULT);
                    }
                }
                while !sc.at_line_end {
                    sc.forward(1);
                }
            }
            ERROR
                if sc.current_pos as isize == sc.line_end => {
                    sc.set_state(DEFAULT);
                }
            _ => {}
        }
        if sc.state == FORMAT_IDENT {
            if tab_space(sc.ch) {
                sc.change_state(DEFAULT);
                while tab_space(sc.ch) && !sc.at_line_end {
                    sc.forward(1);
                }
                sc.set_state(FORMAT_IDENT);
            }
            if alpha(sc.ch) || member(sc.ch, b"_=") {
                if sc.ch != 61 {
                    loop {
                        sc.forward(1);
                        if !(sc.ch < 128 && word(sc.ch)) {
                            break;
                        }
                    }
                }
                while tab_space(sc.ch) && !sc.at_line_end {
                    sc.forward(1);
                }
                if sc.ch == 61 {
                    sc.forward_set_state(DEFAULT);
                    here.state = 3;
                } else {
                    sc.change_state(IDENT);
                    sc.set_state(DEFAULT);
                }
            } else {
                sc.change_state(DEFAULT);
            }
            back_flag = 0;
        }
        if here.state == 1 && sc.current_pos as isize == sc.line_end {
            let mut next = HERE_QQ;
            here.state = 2;
            if here.quoted {
                if sc.state == HERE_DELIM {
                    sc.change_state(ERROR);
                }
                next = match here.quote {
                    39 => HERE_Q,
                    34 => HERE_QQ,
                    96 => HERE_QX,
                    _ => next,
                };
            } else if here.quote == 92 {
                next = HERE_Q;
            }
            sc.set_state(next);
        }
        if here.state == 3 && sc.current_pos as isize == sc.line_end {
            here.state = 0;
            sc.set_state(FORMAT);
        }
        if sc.state == DEFAULT {
            if digit(sc.ch, 10) || (digit(sc.ch_next, 10) && member(sc.ch, b".v")) {
                sc.set_state(NUMBER);
                back_flag = 0;
                num = 5;
                dots = 0;
                if sc.ch == 48 {
                    num = if member(sc.ch_next, b"xX") {
                        4
                    } else if member(sc.ch_next, b"bB") {
                        1
                    } else if digit(sc.ch_next, 10) {
                        2
                    } else {
                        5
                    };
                    if num != 5 {
                        sc.forward(1);
                    }
                } else if sc.ch == 118 {
                    num = 7;
                }
            } else if word(sc.ch) {
                sc.set_state(WORD);
                if sc.ch_prev == 58 && sc.relative(-2) == 58 {
                    sc.change_state(IDENT);
                }
                let bk = sc.current_pos;
                let mut fw = bk + 1;
                if sc.ch == 115 && !word(sc.ch_next) {
                    sc.change_state(REGSUBST);
                    quote = Quote::new(2);
                } else if sc.ch == 109 && !word(sc.ch_next) {
                    sc.change_state(REGEX);
                    quote = Quote::new(1);
                } else if sc.ch == 113 && !word(sc.ch_next) {
                    sc.change_state(Q);
                    quote = Quote::new(1);
                } else if sc.ch == 121 && !word(sc.ch_next) {
                    sc.change_state(XLAT);
                    quote = Quote::new(2);
                } else if sc.matches(b"tr") && !word(sc.relative(2)) {
                    sc.change_state(XLAT);
                    quote = Quote::new(2);
                    sc.forward(1);
                    fw += 1;
                } else if sc.ch == 113 && member(sc.ch_next, b"qrwx") && !word(sc.relative(2)) {
                    sc.change_state(match sc.ch_next {
                        113 => QQ,
                        120 => QX,
                        114 => QR,
                        _ => QW,
                    });
                    quote = Quote::new(1);
                    sc.forward(1);
                    fw += 1;
                } else if sc.ch == 120
                    && (sc.ch_next == 61
                        || !word(sc.ch_next)
                        || (member(sc.ch_prev, b")\"'") || digit(sc.ch_prev, 10))
                            && digit(sc.ch_next, 10))
                {
                    sc.change_state(OP);
                }
                if sc.state == WORD {
                    while word(s.byte(fw as isize, 32) as i32) {
                        fw += 1;
                    }
                    if !keyword(words, 0, &perl_token(s, s.segment(), fw)) {
                        sc.change_state(IDENT);
                    }
                }
                if sc.state != IDENT
                    && bk > 0
                    && disambiguate(s, bk, fw, back_flag, back_pos, end) != 0
                {
                    sc.change_state(IDENT);
                }
                back_flag = 0;
            } else if sc.ch == 35 {
                sc.set_state(COMMENT);
            } else if sc.ch == 34 || sc.ch == 39 || sc.ch == 96 {
                if sc.ch == 39 && sc.ch_prev == 38 && word_start(sc.ch_next) {
                    sc.set_state(IDENT);
                } else {
                    sc.set_state(match sc.ch {
                        34 => STRING,
                        39 => CHARACTER,
                        _ => BACKTICKS,
                    });
                    quote = Quote::new(1);
                    quote.open(sc.ch);
                }
                back_flag = 0;
            } else if sc.ch == 36 {
                sc.set_state(SCALAR);
                if sc.ch_next == 123 {
                    sc.forward_set_state(OP);
                } else if space(sc.ch_next) {
                    sc.forward_set_state(DEFAULT);
                } else {
                    sc.forward(1);
                    if sc.matches(b"``") || sc.matches(b"::") {
                        sc.forward(1);
                    }
                }
                back_flag = 0;
            } else if sc.ch == 64 {
                sc.set_state(ARRAY);
                if word_start(sc.ch_next) || member(sc.ch_next, b"#$_+-") {
                } else if sc.ch_next == 58 && sc.relative(2) == 58 {
                    sc.forward_bytes(2);
                } else if member(sc.ch_next, b"{[") {
                    sc.forward_set_state(OP);
                } else {
                    sc.change_state(OP);
                }
                back_flag = 0;
            } else if member(sc.ch, b"*/<%") {
                let mut prefer = false;
                let is_here = sc.matches(b"<<");
                let mut bk = sc.current_pos.saturating_sub(1);
                sc.complete();
                s.flush();
                let here_space = s.style(bk as isize) == DEFAULT;
                skip(s, &mut bk);
                if bk == 0 {
                    prefer = true;
                } else {
                    let style = s.style(bk as isize);
                    let ch = s.byte(bk as isize, 32) as i32;
                    match style {
                        OP => {
                            prefer = true;
                            if member(ch, b")]") {
                                prefer = false;
                            } else if ch == 125 {
                                if matches!(
                                    brace_before(s, bk),
                                    SCALAR | ARRAY | HASH | SYMBOL | OP
                                ) {
                                    prefer = false;
                                }
                            } else if member(ch, b"+-")
                                && ch == s.byte(bk as isize - 1, 32) as i32
                                && ch != s.byte(bk as isize - 2, 32) as i32
                            {
                                prefer = false;
                            }
                        }
                        IDENT => {
                            prefer = true;
                            match identifier_before(s, bk) {
                                1 | 2 => prefer = false,
                                3 => {
                                    if sc.ch == 47 {
                                        if space(sc.ch_next)
                                            || digit(sc.ch_next, 10)
                                            || sc.ch_next == 47
                                        {
                                            prefer = false;
                                        }
                                    } else if member(sc.ch, b"*%") {
                                        if space(sc.ch_next)
                                            || digit(sc.ch_next, 10)
                                            || sc.matches(b"**")
                                        {
                                            prefer = false;
                                        }
                                    } else if sc.ch == 60 && (space(sc.ch_next) || sc.ch_next == 61)
                                    {
                                        prefer = false;
                                    }
                                }
                                _ => {}
                            }
                        }
                        SCALAR => {
                            if is_here && here_space {
                                prefer = true;
                            }
                        }
                        WORD => {
                            prefer = true;
                            if sc.ch == 47 {
                                let bk_end = bk + 1;
                                while bk > 0 && s.style(bk as isize - 1) == WORD {
                                    bk -= 1;
                                }
                                let token = perl_token(s, bk, bk_end);
                                if ![b"elsif".as_slice(), b"if", b"split", b"while"]
                                    .contains(&token.as_slice())
                                    && (space(sc.ch_next)
                                        || digit(sc.ch_next, 10)
                                        || sc.ch_next == 47)
                                {
                                    prefer = false;
                                }
                            } else if member(sc.ch, b"*%") {
                                if space(sc.ch_next) || digit(sc.ch_next, 10) || sc.matches(b"**") {
                                    prefer = false;
                                }
                            } else if sc.ch == 60 && (space(sc.ch_next) || sc.ch_next == 61) {
                                prefer = false;
                            }
                        }
                        POD | HERE_Q | HERE_QQ | HERE_QX => prefer = true,
                        _ => {}
                    }
                }
                back_flag = 0;
                if is_here {
                    if sc.matches(b"<<>>") {
                        sc.set_state(OP);
                        sc.forward(3);
                    } else if prefer {
                        sc.set_state(HERE_DELIM);
                        here.state = 0;
                    } else {
                        sc.set_state(OP);
                        sc.forward(1);
                    }
                } else if sc.ch == 42 {
                    if prefer {
                        sc.set_state(SYMBOL);
                        if sc.ch_next == 58 && sc.relative(2) == 58 {
                            sc.forward_bytes(2);
                        } else if sc.ch_next == 123 {
                            sc.forward_set_state(OP);
                        } else {
                            sc.forward(1);
                        }
                    } else {
                        sc.set_state(OP);
                        if sc.ch_next == 42 {
                            sc.forward(1);
                        }
                    }
                } else if sc.ch == 37 {
                    if prefer {
                        sc.set_state(HASH);
                        if word_start(sc.ch_next) || member(sc.ch_next, b"#$_!^+-") {
                            sc.forward(1);
                        } else if sc.ch_next == 58 && sc.relative(2) == 58 {
                            sc.forward_bytes(2);
                        } else if sc.ch_next == 123 {
                            sc.forward_set_state(OP);
                        } else {
                            sc.change_state(OP);
                        }
                    } else {
                        sc.set_state(OP);
                    }
                } else if sc.ch == 60 {
                    if prefer {
                        let n = input_symbol(&sc);
                        if n > 0 {
                            sc.set_state(IDENT);
                            sc.forward(n);
                        } else {
                            sc.set_state(OP);
                        }
                    } else {
                        sc.set_state(OP);
                    }
                } else if prefer {
                    sc.set_state(REGEX);
                    quote = Quote::new(1);
                    quote.open(sc.ch);
                } else {
                    sc.set_state(OP);
                    if sc.ch_next == 47 {
                        sc.forward(1);
                    }
                }
            } else if sc.ch == 61 && alpha(sc.ch_next) && sc.at_line_start {
                sc.set_state(POD);
                back_flag = 0;
            } else if sc.ch == 45 && word_start(sc.ch_next) {
                let bk = sc.current_pos;
                let mut fw = 2;
                if member(sc.ch_next, b"rwxoRWXOezsfdlpSbctugkTBMAC") && !word(sc.relative(2)) {
                    sc.set_state(WORD);
                } else {
                    while word(sc.relative(fw)) {
                        fw += 1;
                    }
                    sc.set_state(OP);
                }
                if disambiguate(s, bk, bk + fw as usize, back_flag, back_pos, end) & 2 != 0 {
                    sc.change_state(IDENT);
                }
                back_flag = 0;
            } else if sc.ch == 40 && sc.current_pos > 0 {
                sc.complete();
                if sub_prototype(s, sc.current_pos - 1) {
                    sc.set_state(PROTOTYPE);
                    back_flag = 0;
                } else {
                    sc.set_state(OP);
                }
            } else if operator(sc.ch) {
                sc.set_state(OP);
                if sc.matches(b"..") {
                    sc.forward(1);
                    if sc.ch_next == 46 {
                        sc.forward(1);
                    }
                }
            } else if sc.ch == 4 || sc.ch == 26 {
                sc.set_state(DATA);
            } else {
                sc.complete();
            }
        }
        sc.forward(1);
    }
    sc.complete();
    if matches!(sc.state, HERE_Q | HERE_QQ | HERE_QX | FORMAT) {
        s.invalidate(sc.current_pos as isize, s.length() as isize);
    }
    sc.complete();
}
fn comment_line(s: Source, line: isize) -> bool {
    for i in s.line_start(line)..s.line_start(line + 1) - 1 {
        let ch = s.byte(i, 32);
        if ch == 35 && s.style(i) == COMMENT {
            return true;
        }
        if ch != 32 && ch != 9 {
            return false;
        }
    }
    false
}
fn package_line(s: Source, line: isize) -> bool {
    let pos = s.line_start(line);
    s.style(pos) == WORD && s.matches(pos, b"package")
}
unsafe fn notex_perl_fold(
    raw: *mut c_void,
    mut start: usize,
    length: usize,
    flags: u32,
) {
    if flags & 1 == 0 {
        return;
    }
    let s = Source(raw);
    let end = start + length;
    let mut visible = 0;
    let mut line = s.line(start as isize);
    if start > 0 && line > 0 {
        line -= 1;
        start = s.line_start(line) as usize;
    }
    let mut previous = if line > 0 {
        s.level(line - 1) >> 16
    } else {
        0x400
    };
    let mut current = previous;
    let mut ch_next = s.byte(start as isize, 0);
    let mut ch_prev = s.byte(start as isize - 1, 32) as i8 as i32;
    let mut style_next = s.style(start as isize);
    let mut is_package = false;
    let mut heading = 0;
    for i in start..end {
        let ch = ch_next as i8 as i32;
        ch_next = s.byte(i as isize + 1, 32);
        let style = style_next;
        style_next = s.style(i as isize + 1);
        let prev_style = if i > 0 { s.style(i as isize - 1) } else { 0 };
        let eol = (ch == 13 && ch_next != 10) || ch == 10;
        let at_start = ch_prev == 13 || ch_prev == 10 || i == 0;
        if flags & 2 != 0 && eol && comment_line(s, line) {
            if !comment_line(s, line - 1) && comment_line(s, line + 1) {
                current += 1;
            } else if comment_line(s, line - 1) && !comment_line(s, line + 1) {
                current -= 1;
            }
        }
        if style == OP {
            if ch == 123 || ch == 91 {
                if flags & 64 != 0 && current < previous {
                    previous -= 1;
                }
                current += 1;
            } else if ch == 125 || ch == 93 {
                current -= 1;
            }
        } else if style == QW {
            if prev_style != style {
                current += 1;
            } else if style_next != style {
                current -= 1;
            }
        }
        if flags & 8 != 0 && at_start {
            if style == POD {
                if prev_style != POD && prev_style != POD_VERB {
                    current += 1;
                } else if s.matches(i as isize, b"=cut") {
                    current = (current & !0xf0) - 1;
                } else if s.matches(i as isize, b"=head") {
                    let h = s.byte(i as isize + 5, 32);
                    heading = if (49..=52).contains(&h) {
                        (h - 48) as i32
                    } else {
                        0
                    };
                }
            } else if style == DATA {
                if ch == 61 && alpha(ch_next as i8 as i32) && current == 0x400 {
                    current += 1;
                } else if s.matches(i as isize, b"=cut") && current > 0x400 {
                    current = (current & !0xf0) - 1;
                } else if s.matches(i as isize, b"=head") {
                    let h = s.byte(i as isize + 5, 32);
                    heading = if (49..=52).contains(&h) {
                        (h - 48) as i32
                    } else {
                        0
                    };
                } else if prev_style != DATA {
                    current = 0x400;
                }
            }
        }
        if flags & 16 != 0 && at_start && package_line(s, line) && !package_line(s, line + 1) {
            is_package = true;
        }
        let here = matches!(style, HERE_Q | HERE_QQ | HERE_QX);
        let was_here = matches!(prev_style, HERE_Q | HERE_QQ | HERE_QX);
        if here && !was_here {
            current += 1;
        } else if !here && was_here {
            current -= 1;
        }
        if flags & 32 != 0 && style == COMMENT && ch == 35 {
            if ch_next == 123 {
                current += 1;
            } else if current > 0x400 && ch_next == 125 {
                current -= 1;
            }
        }
        if eol {
            let mut lev = previous;
            if heading > 0 {
                current = (lev & !0xf0) | (heading << 4);
                lev = (current - 1) | 0x2000;
                heading = 0;
            }
            if is_package {
                lev = 0x400 | 0x2000;
                current = 0x401;
                is_package = false;
            }
            lev |= current << 16;
            if visible == 0 && flags & 4 != 0 {
                lev |= 0x1000;
            }
            if previous < current && visible > 0 {
                lev |= 0x2000;
            }
            if s.level(line) != lev {
                s.set_level(line, lev);
            }
            line += 1;
            previous = current;
            visible = 0;
        }
        if !space(ch) {
            visible += 1;
        }
        ch_prev = ch;
    }
    s.set_level(line, previous | (s.level(line) & !0xfff));
}

use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule},
    option_set::OptionSet,
    word_list::WordList,
};
use std::ffi::{CStr, c_char};

const SCLEX_PERL: i32 = 6;

const WORD_LISTS: &[&CStr] = &[
    c"Keywords",
];

static LEXICAL_CLASSES: [LexicalClass; 67] = [
    LexicalClass::new(0, c"SCE_PL_DEFAULT", c"default", c"white space"),
    LexicalClass::new(1, c"SCE_PL_ERROR", c"error", c"error"),
    LexicalClass::new(2, c"SCE_PL_COMMENTLINE", c"comment line", c"comment"),
    LexicalClass::new(3, c"SCE_PL_POD", c"data", c"pod: = at beginning of line"),
    LexicalClass::new(4, c"SCE_PL_NUMBER", c"literal numeric", c"number"),
    LexicalClass::new(5, c"SCE_PL_WORD", c"keyword", c"keyword"),
    LexicalClass::new(6, c"SCE_PL_STRING", c"literal string interpolated", c"double quoted string"),
    LexicalClass::new(7, c"SCE_PL_CHARACTER", c"literal string", c"single quoted string"),
    LexicalClass::new(8, c"SCE_PL_PUNCTUATION", c"operator", c"symbols / punctuation. currently not used"),
    LexicalClass::new(9, c"SCE_PL_PREPROCESSOR", c"preprocessor unused", c"preprocessor. currently not used"),
    LexicalClass::new(10, c"SCE_PL_OPERATOR", c"operator", c"operators"),
    LexicalClass::new(11, c"SCE_PL_IDENTIFIER", c"identifier", c"identifiers (functions, etc.)"),
    LexicalClass::new(12, c"SCE_PL_SCALAR", c"identifier", c"scalars: $var"),
    LexicalClass::new(13, c"SCE_PL_ARRAY", c"identifier", c"array: @var"),
    LexicalClass::new(14, c"SCE_PL_HASH", c"identifier", c"hash: %var"),
    LexicalClass::new(15, c"SCE_PL_SYMBOLTABLE", c"identifier", c"symbol table: *var"),
    LexicalClass::new(16, c"SCE_PL_VARIABLE_INDEXER", c"identifier unused", c"sce_pl_variable_indexer allocated but unused"),
    LexicalClass::new(17, c"SCE_PL_REGEX", c"literal regex", c"regex: /re/ or m{re}"),
    LexicalClass::new(18, c"SCE_PL_REGSUBST", c"literal regex", c"substitution: s/re/ore/"),
    LexicalClass::new(19, c"SCE_PL_LONGQUOTE", c"literal string", c"long quote (qq, qr, qw, qx) -- obsolete: replaced by qq, qx, qr, qw"),
    LexicalClass::new(20, c"SCE_PL_BACKTICKS", c"literal string interpolated", c"back ticks"),
    LexicalClass::new(21, c"SCE_PL_DATASECTION", c"data", c"data section: __data__ or __end__ at beginning of line"),
    LexicalClass::new(22, c"SCE_PL_HERE_DELIM", c"here-doc literal string", c"here-doc (delimiter)"),
    LexicalClass::new(23, c"SCE_PL_HERE_Q", c"here-doc literal string", c"here-doc (single quoted, q)"),
    LexicalClass::new(24, c"SCE_PL_HERE_QQ", c"here-doc literal string interpolated", c"here-doc (double quoted, qq)"),
    LexicalClass::new(25, c"SCE_PL_HERE_QX", c"here-doc literal interpolated", c"here-doc (back ticks, qx)"),
    LexicalClass::new(26, c"SCE_PL_STRING_Q", c"literal string", c"single quoted string, generic"),
    LexicalClass::new(27, c"SCE_PL_STRING_QQ", c"literal string interpolated", c"qq = double quoted string"),
    LexicalClass::new(28, c"SCE_PL_STRING_QX", c"literal string interpolated", c"qx = back ticks"),
    LexicalClass::new(29, c"SCE_PL_STRING_QR", c"literal regex", c"qr = regex"),
    LexicalClass::new(30, c"SCE_PL_STRING_QW", c"literal string interpolated", c"qw = array"),
    LexicalClass::new(31, c"SCE_PL_POD_VERB", c"data", c"pod: verbatim paragraphs"),
    LexicalClass::new(32, c"", c"predefined", c""),
    LexicalClass::new(33, c"", c"predefined", c""),
    LexicalClass::new(34, c"", c"predefined", c""),
    LexicalClass::new(35, c"", c"predefined", c""),
    LexicalClass::new(36, c"", c"predefined", c""),
    LexicalClass::new(37, c"", c"predefined", c""),
    LexicalClass::new(38, c"", c"predefined", c""),
    LexicalClass::new(39, c"", c"predefined", c""),
    LexicalClass::new(40, c"SCE_PL_SUB_PROTOTYPE", c"identifier", c"subroutine prototype"),
    LexicalClass::new(41, c"SCE_PL_FORMAT_IDENT", c"identifier", c"format identifier"),
    LexicalClass::new(42, c"SCE_PL_FORMAT", c"literal string", c"format body"),
    LexicalClass::new(43, c"SCE_PL_STRING_VAR", c"identifier interpolated", c"double quoted string (interpolated variable)"),
    LexicalClass::new(44, c"SCE_PL_XLAT", c"literal string", c"translation: tr{}{} y{}{}"),
    LexicalClass::new(45, c"", c"unused", c""),
    LexicalClass::new(46, c"", c"unused", c""),
    LexicalClass::new(47, c"", c"unused", c""),
    LexicalClass::new(48, c"", c"unused", c""),
    LexicalClass::new(49, c"", c"unused", c""),
    LexicalClass::new(50, c"", c"unused", c""),
    LexicalClass::new(51, c"", c"unused", c""),
    LexicalClass::new(52, c"", c"unused", c""),
    LexicalClass::new(53, c"", c"unused", c""),
    LexicalClass::new(54, c"SCE_PL_REGEX_VAR", c"identifier interpolated", c"regex: /re/ or m{re} (interpolated variable)"),
    LexicalClass::new(55, c"SCE_PL_REGSUBST_VAR", c"identifier interpolated", c"substitution: s/re/ore/ (interpolated variable)"),
    LexicalClass::new(56, c"", c"unused", c""),
    LexicalClass::new(57, c"SCE_PL_BACKTICKS_VAR", c"identifier interpolated", c"back ticks (interpolated variable)"),
    LexicalClass::new(58, c"", c"unused", c""),
    LexicalClass::new(59, c"", c"unused", c""),
    LexicalClass::new(60, c"", c"unused", c""),
    LexicalClass::new(61, c"SCE_PL_HERE_QQ_VAR", c"identifier interpolated", c"here-doc (double quoted, qq) (interpolated variable)"),
    LexicalClass::new(62, c"SCE_PL_HERE_QX_VAR", c"identifier interpolated", c"here-doc (back ticks, qx) (interpolated variable)"),
    LexicalClass::new(63, c"", c"unused", c""),
    LexicalClass::new(64, c"SCE_PL_STRING_QQ_VAR", c"identifier interpolated", c"qq = double quoted string (interpolated variable)"),
    LexicalClass::new(65, c"SCE_PL_STRING_QX_VAR", c"identifier interpolated", c"qx = back ticks (interpolated variable)"),
    LexicalClass::new(66, c"SCE_PL_STRING_QR_VAR", c"identifier interpolated", c"qr = regex (interpolated variable)"),
];

struct Options {
    fold: bool,
    fold_comment: bool,
    fold_compact: bool,
    fold_pod: bool,
    fold_package: bool,
    fold_comment_explicit: bool,
    fold_at_else: bool,
}

/// Lexilla's `LexerPerl`.
struct LexerPerl {
    keywords: WordList,
    options: Options,
    option_set: OptionSet<Options>,
}

impl LexerPerl {
    fn new() -> Self {
        let mut option_set = OptionSet::new();
        option_set.define_bool("fold", |options: &mut Options| &mut options.fold, "");
        option_set.define_bool("fold.comment", |options: &mut Options| &mut options.fold_comment, "");
        option_set.define_bool("fold.compact", |options: &mut Options| &mut options.fold_compact, "");
        option_set.define_bool("fold.perl.pod", |options: &mut Options| &mut options.fold_pod, "Set to 0 to disable folding Pod blocks when using the Perl lexer.");
        option_set.define_bool("fold.perl.package", |options: &mut Options| &mut options.fold_package, "Set to 0 to disable folding packages when using the Perl lexer.");
        option_set.define_bool("fold.perl.comment.explicit", |options: &mut Options| &mut options.fold_comment_explicit, "Set to 0 to disable explicit folding.");
        option_set.define_bool("fold.perl.at.else", |options: &mut Options| &mut options.fold_at_else, "This option enables Perl folding on a \"} else {\" line of an if statement.");
        option_set.define_word_list_sets(WORD_LISTS);
        Self {
            keywords: WordList::default(),
            options: Options {
                fold: false,
                fold_comment: false,
                fold_compact: true,
                fold_pod: true,
                fold_package: true,
                fold_comment_explicit: true,
                fold_at_else: false,
            },
            option_set,
        }
    }
}

impl Lexer for LexerPerl {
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
        if n == 0 && self.keywords.set(list, false) { 0 } else { -1 }
    }
    fn lex(&mut self, start: usize, length: Position, init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let lists: [*const WordList; 1] = [&self.keywords];
        unsafe { notex_perl_lex(Source::of(&mut source).0, lists.as_ptr().cast(), start, length as usize, init_style) }
    }
    fn fold(&mut self, start: usize, length: Position, _init_style: i32, document: *mut IDocument) {
        let mut source = unsafe { Accessor::new(document, std::ptr::null()) };
        let options = &self.options;
        let flags = u32::from(options.fold)
            | (u32::from(options.fold_comment) << 1)
            | (u32::from(options.fold_compact) << 2)
            | (u32::from(options.fold_pod) << 3)
            | (u32::from(options.fold_package) << 4)
            | (u32::from(options.fold_comment_explicit) << 5)
            | (u32::from(options.fold_at_else) << 6);
        unsafe { notex_perl_fold(Source::of(&mut source).0, start, length as usize, flags) }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        &LEXICAL_CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"perl".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        SCLEX_PERL
    }
}

unsafe extern "C" fn factory() -> *mut c_void {
    into_raw(Box::new(LexerPerl::new()))
}

pub static MODULE: LexerModule = LexerModule {
    language: SCLEX_PERL,
    name: c"perl",
    create: Create::Factory(factory),
    word_list_descriptions: Some(WORD_LISTS),
};
