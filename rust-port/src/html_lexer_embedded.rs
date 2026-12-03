//! JavaScript, VBScript and Python states of the HTML lexer.
//! Based on lexilla/lexers/LexHTML.cxx. See ../lexilla/License.txt.

use super::*;

fn ascii(character: i32) -> u8 {
    u8::try_from(character)
        .ok()
        .filter(u8::is_ascii)
        .unwrap_or_default()
}

fn word_start(ch: i32) -> bool {
    let ch = ascii(ch);
    ch.is_ascii_alphanumeric() || ch == b'_'
}

fn word_continue(ch: i32) -> bool {
    word_start(ch) || ascii(ch) == b'.'
}

fn html_comment_open(lx: &Lexer, c: &Cursor) -> bool {
    matches!(
        (ascii(c.ch), ascii(c.next), ascii(c.next2)),
        (b'<', b'!', b'-')
    ) && ascii(lx.byte(c.i + 3)) == b'-'
}

fn html_comment_close(c: &Cursor) -> bool {
    matches!(
        (ascii(c.ch), ascii(c.next), ascii(c.next2)),
        (b'-', b'-', b'>')
    )
}

fn regex_closed(lx: &Lexer, i: isize) -> bool {
    let mut position = i + 1;
    loop {
        let ch = lx.byte_or(position, i32::from(b'\n'));
        if ascii(ch) == b'/' {
            return true;
        }
        if line_end(ch) {
            return false;
        }
        position += 1;
    }
}

fn script_start(lx: &mut Lexer, c: &mut Cursor, start: i32, default: i32) {
    if c.ch > i32::from(b' ') || (c.state == start && matches!(ascii(c.ch), b' ' | b'\t')) {
        lx.colour(c.i - 1, c.print);
        c.state = default;
    }
}

fn string_eol(lx: &mut Lexer, c: &mut Cursor, default: i32) {
    if !line_end(c.ch) {
        lx.colour(c.i - 1, c.print);
        c.state = default;
    } else if !line_end(c.next) {
        lx.colour(c.i, c.print);
        c.state = default;
    }
}

fn advance_next(lx: &Lexer, c: &mut Cursor) {
    c.i += 1;
    c.ch = c.next;
    c.next = lx.byte(c.i + 1);
}

fn js_end(lx: &mut Lexer, c: &mut Cursor) -> bool {
    let ch = ascii(c.ch);
    let next = ascii(c.next);
    match c.state {
        SCE_HJ_DEFAULT | SCE_HJ_START | SCE_HJ_SYMBOLS => {
            script_start(lx, c, SCE_HJ_START, SCE_HJ_DEFAULT);
        }
        SCE_HJ_WORD if !word_continue(c.ch) && ch != b'$' && c.ch <= 0x7f => {
            lx.finish_word(c.state, c.i - 1);
            c.state = SCE_HJ_DEFAULT;
        }
        SCE_HJ_COMMENT | SCE_HJ_COMMENTDOC if ch == b'/' && ascii(c.prev) == b'*' => {
            lx.colour(c.i, c.print);
            c.state = SCE_HJ_DEFAULT;
            c.ch = i32::from(b' ');
        }
        SCE_HJ_COMMENTLINE if line_end(c.ch) => {
            lx.colour(c.i - 1, lx.print_style(SCE_HJ_COMMENTLINE));
            c.state = SCE_HJ_DEFAULT;
            c.ch = i32::from(b' ');
        }
        style @ (SCE_HJ_DOUBLESTRING | SCE_HJ_SINGLESTRING) => {
            let delimiter = if style == SCE_HJ_DOUBLESTRING {
                b'"'
            } else {
                b'\''
            };
            if ch == b'\\' {
                if matches!(next, b'"' | b'\'' | b'\\') {
                    c.i += 1;
                }
            } else if ch == delimiter {
                lx.colour(c.i, lx.print_style(style));
                c.state = SCE_HJ_DEFAULT;
                return true;
            } else if line_end(c.ch) {
                lx.colour(c.i - 1, c.print);
                let continued = ascii(c.prev) == b'\\'
                    || (ascii(c.prev2) == b'\\' && ascii(c.prev) == b'\r' && ch == b'\n');
                if !continued {
                    c.state = SCE_HJ_STRINGEOL;
                }
            }
        }
        SCE_HJ_TEMPLATELITERAL => match (ch, next) {
            (b'\\', b'$' | b'`' | b'\\') => c.i += 1,
            (b'$', b'{') => {
                lx.colour(c.i - 1, c.print);
                lx.colour(c.i, lx.print_style(SCE_HJ_SYMBOLS));
                lx.interpolation.push(Interpolation {
                    kind: if lx.mode == SCRIPT {
                        CLIENT_JS
                    } else {
                        SERVER_JS
                    },
                    braces: 0,
                });
                lx.level += 1;
                c.i += 1;
                c.ch = c.next;
                c.state = SCE_HJ_DEFAULT;
            }
            (b'`', _) => {
                lx.colour(c.i, lx.print_style(SCE_HJ_TEMPLATELITERAL));
                c.state = SCE_HJ_DEFAULT;
                return true;
            }
            _ => {}
        },
        SCE_HJ_STRINGEOL => string_eol(lx, c, SCE_HJ_DEFAULT),
        SCE_HJ_REGEX => {
            if line_end(c.ch) || (ch == b'/' && !lx.regex_class) {
                if ch == b'/' {
                    while ascii(c.next).is_ascii_lowercase() {
                        advance_next(lx, c);
                    }
                }
                lx.colour(c.i, c.print);
                c.state = SCE_HJ_DEFAULT;
                return true;
            } else if ch == b'\\' && matches!(next, b'\\' | b'/' | b'[' | b']') {
                advance_next(lx, c);
            } else if matches!(ch, b'[' | b']') {
                lx.regex_class = ch == b'[';
            }
        }
        _ => {}
    }
    false
}

fn js_start(lx: &mut Lexer, c: &mut Cursor) {
    let (ch, next, next2) = (ascii(c.ch), ascii(c.next), ascii(c.next2));
    match (ch, next) {
        (b'/', b'*') => {
            c.i += 1;
            c.state = if next2 == b'*' {
                SCE_HJ_COMMENTDOC
            } else {
                SCE_HJ_COMMENT
            };
        }
        (b'/', b'/') => c.state = SCE_HJ_COMMENTLINE,
        (b'/', _)
            if b"([{=,:;!%^&*|?~> ".contains(&ascii(c.prev_nonwhite)) && regex_closed(lx, c.i) =>
        {
            lx.regex_class = false;
            c.state = SCE_HJ_REGEX;
        }
        (b'"', _) => c.state = SCE_HJ_DOUBLESTRING,
        (b'\'', _) => c.state = SCE_HJ_SINGLESTRING,
        (b'`', _) => c.state = SCE_HJ_TEMPLATELITERAL,
        _ if word_start(c.ch) || matches!(ch, b'$' | b'#') || c.ch > 0x7f => {
            c.state = SCE_HJ_WORD;
        }
        _ if html_comment_open(lx, c) || html_comment_close(c) => c.state = SCE_HJ_COMMENTLINE,
        _ if operator(c.ch) => {
            if let Some(entry) = lx.interpolation.last_mut() {
                if ch == b'{' {
                    entry.braces += 1;
                } else if ch == b'}' {
                    entry.braces -= 1;
                    if entry.braces == 0 {
                        lx.interpolation.pop();
                        c.state = SCE_HJ_TEMPLATELITERAL;
                    }
                }
            }
            lx.colour(c.i, lx.print_style(SCE_HJ_SYMBOLS));
        }
        _ => {}
    }
}

fn vb_end(lx: &mut Lexer, c: &mut Cursor) -> bool {
    match c.state {
        SCE_HB_START | SCE_HB_DEFAULT => script_start(lx, c, SCE_HB_START, SCE_HB_DEFAULT),
        SCE_HB_WORD if !word_continue(c.ch) => c.state = lx.finish_word(c.state, c.i - 1),
        SCE_HB_STRING => {
            if ascii(c.ch) == b'"' {
                lx.colour(c.i, c.print);
                c.state = SCE_HB_DEFAULT;
                return true;
            } else if line_end(c.ch) {
                lx.colour(c.i - 1, c.print);
                c.state = SCE_HB_STRINGEOL;
            }
        }
        SCE_HB_COMMENTLINE if line_end(c.ch) => {
            lx.colour(c.i - 1, c.print);
            c.state = SCE_HB_DEFAULT;
        }
        SCE_HB_STRINGEOL => string_eol(lx, c, SCE_HB_DEFAULT),
        _ => {}
    }
    false
}

fn vb_start(lx: &mut Lexer, c: &mut Cursor) {
    match ascii(c.ch) {
        b'"' => c.state = SCE_HB_STRING,
        b'\'' => c.state = SCE_HB_COMMENTLINE,
        _ if word_start(c.ch) => c.state = SCE_HB_WORD,
        _ if html_comment_open(lx, c) || html_comment_close(c) => c.state = SCE_HB_COMMENTLINE,
        _ if operator(c.ch) => lx.colour(c.i, lx.print_style(SCE_HB_DEFAULT)),
        _ => {}
    }
}

fn py_string_start(lx: &Lexer, c: &mut Cursor) {
    let quote = ascii(c.ch);
    let triple = c.ch == c.next && c.ch == c.next2;
    c.state = match (quote, triple) {
        (b'"', true) => SCE_HP_TRIPLEDOUBLE,
        (b'"', false) => SCE_HP_STRING,
        (_, true) => SCE_HP_TRIPLE,
        (_, false) => SCE_HP_CHARACTER,
    };
    if triple {
        c.i += 2;
        c.ch = i32::from(b' ');
        c.prev = i32::from(b' ');
        c.next = lx.byte(c.i + 1);
    }
}

fn py_step(lx: &mut Lexer, c: &mut Cursor) {
    let ch = ascii(c.ch);
    match c.state {
        SCE_HP_DEFAULT | SCE_HP_START => {
            if word_start(c.ch) {
                lx.colour(c.i - 1, c.print);
                c.state = SCE_HP_WORD;
            } else if ch == b'#' || html_comment_open(lx, c) {
                lx.colour(c.i - 1, c.print);
                c.state = SCE_HP_COMMENTLINE;
            } else if matches!(ch, b'"' | b'\'') {
                lx.colour(c.i - 1, c.print);
                py_string_start(lx, c);
            } else if operator(c.ch) {
                lx.colour(c.i - 1, c.print);
                lx.colour(c.i, lx.print_style(SCE_HP_OPERATOR));
            } else if c.state == SCE_HP_START && matches!(ch, b' ' | b'\t') {
                lx.colour(c.i - 1, c.print);
                c.state = SCE_HP_DEFAULT;
            }
        }
        SCE_HP_WORD if !word_continue(c.ch) => {
            lx.finish_word(c.state, c.i - 1);
            c.state = SCE_HP_DEFAULT;
            if ch == b'#' {
                c.state = SCE_HP_COMMENTLINE;
            } else if matches!(ch, b'"' | b'\'') {
                py_string_start(lx, c);
            } else if operator(c.ch) {
                lx.colour(c.i, lx.print_style(SCE_HP_OPERATOR));
            }
        }
        SCE_HP_COMMENTLINE if line_end(c.ch) => {
            lx.colour(c.i - 1, c.print);
            c.state = SCE_HP_DEFAULT;
        }
        style @ (SCE_HP_STRING | SCE_HP_CHARACTER) => {
            let quote = if style == SCE_HP_STRING { b'"' } else { b'\'' };
            if ch == b'\\' && matches!(ascii(c.next), b'"' | b'\'' | b'\\') {
                advance_next(lx, c);
            } else if ch == quote {
                lx.colour(c.i, c.print);
                c.state = SCE_HP_DEFAULT;
            }
        }
        style @ (SCE_HP_TRIPLE | SCE_HP_TRIPLEDOUBLE) => {
            let quote = if style == SCE_HP_TRIPLEDOUBLE {
                b'"'
            } else {
                b'\''
            };
            if ch == quote && c.ch == c.prev && c.ch == c.prev2 {
                lx.colour(c.i, c.print);
                c.state = SCE_HP_DEFAULT;
            }
        }
        _ => {}
    }
}

pub(super) fn step(lx: &mut Lexer, c: &mut Cursor, state_before_markup: i32) -> bool {
    // An opening tag can select a script style after it consumes the current byte.
    let skip_start = match state_before_markup {
        SCE_HJ_START..=SCE_HJ_TEMPLATELITERAL => js_end(lx, c),
        SCE_HB_START..=SCE_HB_STRINGEOL => vb_end(lx, c),
        SCE_HP_START..=SCE_HP_IDENTIFIER => {
            py_step(lx, c);
            false
        }
        _ => false,
    };
    if skip_start {
        return true;
    }
    match c.state {
        SCE_HJ_DEFAULT => js_start(lx, c),
        SCE_HB_DEFAULT => vb_start(lx, c),
        _ => {}
    }
    false
}
