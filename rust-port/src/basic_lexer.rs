//! BlitzBasic, PureBasic and FreeBasic lexical/folding logic from LexBasic.cxx.
//! Copyright Neil Hodgson, Elias and Udo Lechner. See ../../lexilla/License.txt.
use std::ffi::{CStr, c_char, c_void};
use crate::lexer_support as support;
use support::{Context, Source, keyword};
const DEFAULT: i32 = 0;
const COMMENT: i32 = 1;
const NUMBER: i32 = 2;
const STRING: i32 = 4;
const PREPROC: i32 = 5;
const OPERATOR: i32 = 6;
const ID: i32 = 7;
const CONSTANT: i32 = 13;
const LABEL: i32 = 15;
const ERROR: i32 = 16;
const HEX: i32 = 17;
const BIN: i32 = 18;
const BLOCK: i32 = 19;
const DOC_LINE: i32 = 20;
const DOC_BLOCK: i32 = 21;
const DOC_KEY: i32 = 22;
const CLASSES: [u8; 128] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 2, 0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 10, 2, 60, 60, 28, 28, 28, 28, 28, 28, 28, 28, 2, 2,
    2, 2, 2, 2, 2, 84, 84, 84, 84, 84, 84, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68,
    68, 68, 68, 68, 68, 68, 2, 2, 2, 2, 68, 2, 84, 84, 84, 84, 84, 84, 68, 68, 68, 68, 68, 68, 68,
    68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 68, 2, 2, 2, 2, 0,
];
fn class(ch: i32, flag: u8) -> bool {
    (0..128).contains(&ch) && CLASSES[ch as usize] & flag != 0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_basic_lex(
    raw: *mut c_void,
    words: *const c_void,
    start: usize,
    length: usize,
    initial: i32,
    comment: u8,
) {
    let source = Source(raw);
    let mut was_first = true;
    let mut first = true;
    source.start_at(start);
    let mut before = DEFAULT;
    let mut sc = Context::new(source, start, length, initial);
    loop {
        match sc.state {
            ID => {
                if !class(sc.ch, 4) {
                    if was_first && sc.ch == 58 {
                        sc.change_state(LABEL);
                        sc.forward_set_state(DEFAULT)
                    } else {
                        let text = sc.current(100, true);
                        for (slot, style) in [(0, 3), (1, 10), (2, 11), (3, 12)] {
                            if keyword(words, slot, &text) {
                                sc.change_state(style)
                            }
                        }
                        sc.set_state(if matches!(sc.ch, 46 | 36 | 37 | 35) {
                            OPERATOR
                        } else {
                            DEFAULT
                        })
                    }
                }
            }
            OPERATOR => {
                if !class(sc.ch, 2) || sc.ch == 35 {
                    sc.set_state(DEFAULT)
                }
            }
            LABEL | CONSTANT => {
                if !class(sc.ch, 4) {
                    sc.set_state(DEFAULT)
                }
            }
            NUMBER => {
                if !class(sc.ch, 8) {
                    sc.set_state(DEFAULT)
                }
            }
            HEX => {
                if !class(sc.ch, 16) {
                    sc.set_state(DEFAULT)
                }
            }
            BIN => {
                if !class(sc.ch, 32) {
                    sc.set_state(DEFAULT)
                }
            }
            STRING => {
                if sc.ch == 34 {
                    sc.forward_set_state(DEFAULT)
                }
                if sc.at_line_end {
                    sc.change_state(ERROR);
                    sc.set_state(DEFAULT)
                }
            }
            COMMENT | PREPROC => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT)
                }
            }
            DOC_LINE => {
                if sc.at_line_end {
                    sc.set_state(DEFAULT)
                } else if matches!(sc.ch, 92 | 64) && class(sc.ch_next, 64) && sc.ch_prev != 92 {
                    before = sc.state;
                    sc.set_state(DOC_KEY)
                }
            }
            DOC_KEY => {
                if class(sc.ch, 1) {
                    sc.set_state(before)
                } else if sc.at_line_end && before == DOC_LINE {
                    sc.set_state(DEFAULT)
                }
            }
            BLOCK => {
                if sc.matches(b"'/") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT)
                }
            }
            DOC_BLOCK => {
                if sc.matches(b"'/") {
                    sc.forward(1);
                    sc.forward_set_state(DEFAULT)
                } else if matches!(sc.ch, 92 | 64) && class(sc.ch_next, 64) && sc.ch_prev != 92 {
                    before = sc.state;
                    sc.set_state(DOC_KEY)
                }
            }
            _ => {}
        }
        if sc.at_line_start {
            first = true
        }
        if matches!(sc.state, DEFAULT | ERROR) {
            if first && sc.ch == 46 && comment != b'\'' {
                sc.set_state(LABEL)
            } else if first && sc.ch == 35 {
                was_first = first;
                sc.set_state(ID)
            } else if sc.ch == i32::from(comment) {
                if comment == b'\'' && sc.ch_next == 36 {
                    sc.set_state(PREPROC)
                } else if sc.matches(b"'*") || sc.matches(b"'!") {
                    sc.set_state(DOC_LINE)
                } else {
                    sc.set_state(COMMENT)
                }
            } else if sc.matches(b"/'") {
                sc.set_state(if sc.matches(b"/'*") || sc.matches(b"/'!") {
                    DOC_BLOCK
                } else {
                    BLOCK
                });
                sc.forward(1)
            } else if sc.ch == 34 {
                sc.set_state(STRING)
            } else if class(sc.ch, 8) {
                sc.set_state(NUMBER)
            } else if sc.ch == 36
                || sc.matches(b"&h")
                || sc.matches(b"&H")
                || sc.matches(b"&o")
                || sc.matches(b"&O")
            {
                sc.set_state(HEX)
            } else if sc.ch == 37 || sc.matches(b"&b") || sc.matches(b"&B") {
                sc.set_state(BIN)
            } else if sc.ch == 35 {
                sc.set_state(CONSTANT)
            } else if class(sc.ch, 2) {
                sc.set_state(OPERATOR)
            } else if class(sc.ch, 4) {
                was_first = first;
                sc.set_state(ID)
            } else if !class(sc.ch, 1) {
                sc.set_state(ERROR)
            }
        }
        if !class(sc.ch, 1) {
            first = false
        }
        if !sc.more {
            break;
        }
        sc.forward(1)
    }
    sc.complete();
}
fn fold_point(text: &[u8], family: i32, level: &mut i32) -> i32 {
    let (open, close) = match family {
        0 => (
            matches!(text, b"function" | b"type"),
            matches!(text, b"end function" | b"end type"),
        ),
        1 => (
            matches!(
                text,
                b"procedure" | b"enumeration" | b"interface" | b"structure"
            ),
            matches!(
                text,
                b"endprocedure" | b"endenumeration" | b"endinterface" | b"endstructure"
            ),
        ),
        _ => (
            matches!(
                text,
                b"function"
                    | b"sub"
                    | b"enum"
                    | b"type"
                    | b"union"
                    | b"property"
                    | b"destructor"
                    | b"constructor"
            ),
            matches!(
                text,
                b"end function"
                    | b"end sub"
                    | b"end enum"
                    | b"end type"
                    | b"end union"
                    | b"end property"
                    | b"end destructor"
                    | b"end constructor"
            ),
        ),
    };
    if open {
        *level |= 0x2000;
        1
    } else if close {
        -1
    } else {
        0
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_basic_fold(
    raw: *mut c_void,
    start: usize,
    length: usize,
    comment: u8,
    family: i32,
    flags: u32,
    marker_start: *const c_char,
    marker_end: *const c_char,
) {
    let source = Source(raw);
    let mut line = source.line(start as isize);
    let mut level = source.level(line);
    let mut go = 0;
    let mut done = false;
    let mut text = [0u8; 256];
    let mut size = 0;
    let marker_start = unsafe { CStr::from_ptr(marker_start) }.to_bytes();
    let marker_end = unsafe { CStr::from_ptr(marker_end) }.to_bytes();
    let custom = !marker_start.is_empty() && !marker_end.is_empty();
    for i in start..start + length {
        let pos = i as isize;
        let ch = source.byte(pos, b' ');
        let following = source.byte(pos + 1, b' ');
        let eol = ch == b'\r' && following != b'\n' || ch == b'\n';
        if flags & 1 != 0 && !done && go == 0 {
            if size != 0 {
                text[size] = ch.to_ascii_lowercase();
                if !class(i32::from(ch), 4) {
                    text[size] = 0;
                    go = fold_point(&text[..size], family, &mut level);
                    if go == 0 {
                        if class(i32::from(ch), 1) && class(i32::from(text[size - 1]), 4) {
                            text[size] = b' ';
                            if size < 255 {
                                size += 1
                            }
                        } else {
                            done = true
                        }
                    }
                } else if size < 255 {
                    size += 1
                }
            } else if !class(i32::from(ch), 1) {
                if class(i32::from(ch), 4) {
                    text[0] = ch.to_ascii_lowercase();
                    size = 1
                } else {
                    done = true
                }
            }
        }
        if flags & 2 != 0 && (source.style(pos) == COMMENT || flags & 4 != 0) {
            if custom {
                if source.matches(pos, marker_start) {
                    level |= 0x2000;
                    go = 1
                } else if source.matches(pos, marker_end) {
                    go = -1
                }
            } else if ch == comment {
                if following == b'{' {
                    level |= 0x2000;
                    go = 1
                } else if following == b'}' {
                    go = -1
                }
            }
        }
        if eol {
            if !done && size == 0 && flags & 8 != 0 {
                level |= 0x1000
            }
            if level != source.level(line) {
                source.set_level(line, level)
            }
            level += go;
            line += 1;
            size = 0;
            level &= !(0x2000 | 0x1000);
            go = 0;
            done = false
        }
    }
}
