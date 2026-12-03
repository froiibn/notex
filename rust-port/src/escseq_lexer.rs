//! Terminal escape-sequence lexer ported from Lexilla's LexEscSeq.cxx.
//! Copyright Neil Hodgson. See ../../lexilla/License.txt.

use std::ffi::c_void;

use crate::lexer_support as support;
use support::Source;

const DEFAULT: i32 = 0;
const IDENTIFIER: i32 = 171;
const UNKNOWN: i32 = 172;

fn sequence_end(ch: u8) -> bool {
    ch == 0 || (b'@'..=b'~').contains(&ch)
}

fn sequence_style(sequence: &[u8]) -> i32 {
    let mut foreground = 0;
    let mut background = 0;
    let mut bold = false;
    let mut index = 0;
    while index < sequence.len() && !sequence_end(sequence[index]) {
        if sequence[index].is_ascii_digit() {
            let mut base = (sequence[index] - b'0') as i32;
            for _ in 0..2 {
                if !sequence.get(index + 1).is_some_and(u8::is_ascii_digit) {
                    break;
                }
                index += 1;
                base = base * 10 + (sequence[index] - b'0') as i32;
            }
            match base {
                0 => {
                    foreground = 0;
                    background = 0;
                    bold = false;
                }
                1 => bold = true,
                22 => bold = false,
                30..=37 => foreground = base - 29,
                90..=97 => {
                    foreground = base - 89;
                    bold = true;
                }
                40..=47 => background = base - 39,
                100..=107 => background = base - 99,
                _ => {}
            }
        }
        index += 1;
    }
    if bold {
        foreground += 81;
    }
    let style = foreground + background * 9;
    if style >= 31 { style + 9 } else { style }
}

fn colour_line(source: Source, line: &[u8], end: usize, colour_text: bool) {
    let c_length = line.iter().position(|&ch| ch == 0).unwrap_or(line.len());
    let line_text = &line[..c_length];
    let mut portion = 0;
    let mut style = DEFAULT;
    let origin = end as isize - line.len() as isize;
    let mut found = false;
    while let Some(offset) = line_text[portion..]
        .windows(2)
        .position(|pair| pair == b"\x1b[")
    {
        found = true;
        let start = portion + offset;
        if offset != 0 {
            source.colour_to(origin + start as isize, style);
        }
        let mut finish = start + 2;
        while finish < line_text.len() && !sequence_end(line_text[finish]) {
            finish += 1;
        }
        let Some(&final_byte) = line_text.get(finish) else {
            source.colour_to(end as isize, UNKNOWN);
            return;
        };
        let end_position = origin + finish as isize + 1;
        match final_byte {
            b'm' => {
                source.colour_to(end_position, IDENTIFIER);
                style = if colour_text {
                    sequence_style(&line_text[start + 2..])
                } else {
                    DEFAULT
                };
            }
            b'K' => source.colour_to(end_position, IDENTIFIER),
            _ => {
                source.colour_to(end_position, UNKNOWN);
                style = DEFAULT;
            }
        }
        portion = finish + 1;
    }
    if found {
        source.colour_to(end as isize, style);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C-unwind" fn notex_escseq_lex(
    accessor: *mut c_void,
    start: usize,
    length: usize,
    colour_text: bool,
) {
    let source = Source(accessor);
    source.start_at(start);
    source.start_segment(start);
    let mut line = Vec::new();
    for position in start..start + length {
        let ch = source.byte(position as isize, 0);
        line.push(ch);
        if ch == b'\n' || (ch == b'\r' && source.byte(position as isize + 1, 0) != b'\n') {
            colour_line(source, &line, position, colour_text);
            line.clear();
        }
    }
    if !line.is_empty() {
        colour_line(source, &line, start + length - 1, colour_text);
    }
    source.flush();
}
