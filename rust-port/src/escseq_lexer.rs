//! Terminal escape-sequence lexer ported from Lexilla's LexEscSeq.cxx.
//! Copyright Neil Hodgson. See ../../lexilla/License.txt.

use std::ffi::c_void;

use crate::lexlib::support;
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

unsafe fn notex_escseq_lex(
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

// Lexilla's `LexerEscSeq` (options and metadata), formerly the generated native
// adapter.
use crate::lexlib::{
    accessor::Accessor,
    document::{IDocument, Position},
    lexer::{Lexer, LexicalClass, into_raw},
    module::{Create, LexerModule, valid_range},
    option_set::OptionSet,
};
use std::ffi::c_char;

#[derive(Default)]
struct OptionsEscSeq {
    colour_text: bool,
}

fn option_set() -> OptionSet<OptionsEscSeq> {
    let mut set = OptionSet::<OptionsEscSeq>::new();
    set.define_bool("lexer.escseq.colour.text", |options| &mut options.colour_text,
        "Set to 1 to colour text following the escape sequences.");
    set.define_word_list_sets(&[]);
    set
}

static CLASSES: &[LexicalClass] = &[
    LexicalClass { value: 0, name: c"SCE_ESCSEQ_DEFAULT", tags: c"default", description: c"Default" },
    LexicalClass { value: 1, name: c"SCE_ESCSEQ_BLACK_DEFAULT", tags: c"default", description: c"Black Default" },
    LexicalClass { value: 2, name: c"SCE_ESCSEQ_RED_DEFAULT", tags: c"default", description: c"Red Default" },
    LexicalClass { value: 3, name: c"SCE_ESCSEQ_GREEN_DEFAULT", tags: c"default", description: c"Green Default" },
    LexicalClass { value: 4, name: c"SCE_ESCSEQ_YELLOW_DEFAULT", tags: c"default", description: c"Yellow Default" },
    LexicalClass { value: 5, name: c"SCE_ESCSEQ_BLUE_DEFAULT", tags: c"default", description: c"Blue Default" },
    LexicalClass { value: 6, name: c"SCE_ESCSEQ_MAGENTA_DEFAULT", tags: c"default", description: c"Magenta Default" },
    LexicalClass { value: 7, name: c"SCE_ESCSEQ_CYAN_DEFAULT", tags: c"default", description: c"Cyan Default" },
    LexicalClass { value: 8, name: c"SCE_ESCSEQ_WHITE_DEFAULT", tags: c"default", description: c"White Default" },
    LexicalClass { value: 9, name: c"SCE_ESCSEQ_DEFAULT_BLACK", tags: c"default", description: c"Default Black" },
    LexicalClass { value: 10, name: c"SCE_ESCSEQ_BLACK_BLACK", tags: c"default", description: c"Black Black" },
    LexicalClass { value: 11, name: c"SCE_ESCSEQ_RED_BLACK", tags: c"default", description: c"Red Black" },
    LexicalClass { value: 12, name: c"SCE_ESCSEQ_GREEN_BLACK", tags: c"default", description: c"Green Black" },
    LexicalClass { value: 13, name: c"SCE_ESCSEQ_YELLOW_BLACK", tags: c"default", description: c"Yellow Black" },
    LexicalClass { value: 14, name: c"SCE_ESCSEQ_BLUE_BLACK", tags: c"default", description: c"Blue Black" },
    LexicalClass { value: 15, name: c"SCE_ESCSEQ_MAGENTA_BLACK", tags: c"default", description: c"Magenta Black" },
    LexicalClass { value: 16, name: c"SCE_ESCSEQ_CYAN_BLACK", tags: c"default", description: c"Cyan Black" },
    LexicalClass { value: 17, name: c"SCE_ESCSEQ_WHITE_BLACK", tags: c"default", description: c"White Black" },
    LexicalClass { value: 18, name: c"SCE_ESCSEQ_DEFAULT_RED", tags: c"default", description: c"Default Red" },
    LexicalClass { value: 19, name: c"SCE_ESCSEQ_BLACK_RED", tags: c"default", description: c"Black Red" },
    LexicalClass { value: 20, name: c"SCE_ESCSEQ_RED_RED", tags: c"default", description: c"Red Red" },
    LexicalClass { value: 21, name: c"SCE_ESCSEQ_GREEN_RED", tags: c"default", description: c"Green Red" },
    LexicalClass { value: 22, name: c"SCE_ESCSEQ_YELLOW_RED", tags: c"default", description: c"Yellow Red" },
    LexicalClass { value: 23, name: c"SCE_ESCSEQ_BLUE_RED", tags: c"default", description: c"Blue Red" },
    LexicalClass { value: 24, name: c"SCE_ESCSEQ_MAGENTA_RED", tags: c"default", description: c"Magenta Red" },
    LexicalClass { value: 25, name: c"SCE_ESCSEQ_CYAN_RED", tags: c"default", description: c"Cyan Red" },
    LexicalClass { value: 26, name: c"SCE_ESCSEQ_WHITE_RED", tags: c"default", description: c"White Red" },
    LexicalClass { value: 27, name: c"SCE_ESCSEQ_DEFAULT_GREEN", tags: c"default", description: c"Default Green" },
    LexicalClass { value: 28, name: c"SCE_ESCSEQ_BLACK_GREEN", tags: c"default", description: c"Black Green" },
    LexicalClass { value: 29, name: c"SCE_ESCSEQ_RED_GREEN", tags: c"default", description: c"Red Green" },
    LexicalClass { value: 30, name: c"SCE_ESCSEQ_GREEN_GREEN", tags: c"default", description: c"Green Green" },
    LexicalClass { value: 31, name: c"", tags: c"unused", description: c"" },
    LexicalClass { value: 32, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 33, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 34, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 35, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 36, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 37, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 38, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 39, name: c"", tags: c"predefined", description: c"" },
    LexicalClass { value: 40, name: c"SCE_ESCSEQ_YELLOW_GREEN", tags: c"default", description: c"Yellow Green" },
    LexicalClass { value: 41, name: c"SCE_ESCSEQ_BLUE_GREEN", tags: c"default", description: c"Blue Green" },
    LexicalClass { value: 42, name: c"SCE_ESCSEQ_MAGENTA_GREEN", tags: c"default", description: c"Magenta Green" },
    LexicalClass { value: 43, name: c"SCE_ESCSEQ_CYAN_GREEN", tags: c"default", description: c"Cyan Green" },
    LexicalClass { value: 44, name: c"SCE_ESCSEQ_WHITE_GREEN", tags: c"default", description: c"White Green" },
    LexicalClass { value: 45, name: c"SCE_ESCSEQ_DEFAULT_YELLOW", tags: c"default", description: c"Default Yellow" },
    LexicalClass { value: 46, name: c"SCE_ESCSEQ_BLACK_YELLOW", tags: c"default", description: c"Black Yellow" },
    LexicalClass { value: 47, name: c"SCE_ESCSEQ_RED_YELLOW", tags: c"default", description: c"Red Yellow" },
    LexicalClass { value: 48, name: c"SCE_ESCSEQ_GREEN_YELLOW", tags: c"default", description: c"Green Yellow" },
    LexicalClass { value: 49, name: c"SCE_ESCSEQ_YELLOW_YELLOW", tags: c"default", description: c"Yellow Yellow" },
    LexicalClass { value: 50, name: c"SCE_ESCSEQ_BLUE_YELLOW", tags: c"default", description: c"Blue Yellow" },
    LexicalClass { value: 51, name: c"SCE_ESCSEQ_MAGENTA_YELLOW", tags: c"default", description: c"Magenta Yellow" },
    LexicalClass { value: 52, name: c"SCE_ESCSEQ_CYAN_YELLOW", tags: c"default", description: c"Cyan Yellow" },
    LexicalClass { value: 53, name: c"SCE_ESCSEQ_WHITE_YELLOW", tags: c"default", description: c"White Yellow" },
    LexicalClass { value: 54, name: c"SCE_ESCSEQ_DEFAULT_BLUE", tags: c"default", description: c"Default Blue" },
    LexicalClass { value: 55, name: c"SCE_ESCSEQ_BLACK_BLUE", tags: c"default", description: c"Black Blue" },
    LexicalClass { value: 56, name: c"SCE_ESCSEQ_RED_BLUE", tags: c"default", description: c"Red Blue" },
    LexicalClass { value: 57, name: c"SCE_ESCSEQ_GREEN_BLUE", tags: c"default", description: c"Green Blue" },
    LexicalClass { value: 58, name: c"SCE_ESCSEQ_YELLOW_BLUE", tags: c"default", description: c"Yellow Blue" },
    LexicalClass { value: 59, name: c"SCE_ESCSEQ_BLUE_BLUE", tags: c"default", description: c"Blue Blue" },
    LexicalClass { value: 60, name: c"SCE_ESCSEQ_MAGENTA_BLUE", tags: c"default", description: c"Magenta Blue" },
    LexicalClass { value: 61, name: c"SCE_ESCSEQ_CYAN_BLUE", tags: c"default", description: c"Cyan Blue" },
    LexicalClass { value: 62, name: c"SCE_ESCSEQ_WHITE_BLUE", tags: c"default", description: c"White Blue" },
    LexicalClass { value: 63, name: c"SCE_ESCSEQ_DEFAULT_MAGENTA", tags: c"default", description: c"Default Magenta" },
    LexicalClass { value: 64, name: c"SCE_ESCSEQ_BLACK_MAGENTA", tags: c"default", description: c"Black Magenta" },
    LexicalClass { value: 65, name: c"SCE_ESCSEQ_RED_MAGENTA", tags: c"default", description: c"Red Magenta" },
    LexicalClass { value: 66, name: c"SCE_ESCSEQ_GREEN_MAGENTA", tags: c"default", description: c"Green Magenta" },
    LexicalClass { value: 67, name: c"SCE_ESCSEQ_YELLOW_MAGENTA", tags: c"default", description: c"Yellow Magenta" },
    LexicalClass { value: 68, name: c"SCE_ESCSEQ_BLUE_MAGENTA", tags: c"default", description: c"Blue Magenta" },
    LexicalClass { value: 69, name: c"SCE_ESCSEQ_MAGENTA_MAGENTA", tags: c"default", description: c"Magenta Magenta" },
    LexicalClass { value: 70, name: c"SCE_ESCSEQ_CYAN_MAGENTA", tags: c"default", description: c"Cyan Magenta" },
    LexicalClass { value: 71, name: c"SCE_ESCSEQ_WHITE_MAGENTA", tags: c"default", description: c"White Magenta" },
    LexicalClass { value: 72, name: c"SCE_ESCSEQ_DEFAULT_CYAN", tags: c"default", description: c"Default Cyan" },
    LexicalClass { value: 73, name: c"SCE_ESCSEQ_BLACK_CYAN", tags: c"default", description: c"Black Cyan" },
    LexicalClass { value: 74, name: c"SCE_ESCSEQ_RED_CYAN", tags: c"default", description: c"Red Cyan" },
    LexicalClass { value: 75, name: c"SCE_ESCSEQ_GREEN_CYAN", tags: c"default", description: c"Green Cyan" },
    LexicalClass { value: 76, name: c"SCE_ESCSEQ_YELLOW_CYAN", tags: c"default", description: c"Yellow Cyan" },
    LexicalClass { value: 77, name: c"SCE_ESCSEQ_BLUE_CYAN", tags: c"default", description: c"Blue Cyan" },
    LexicalClass { value: 78, name: c"SCE_ESCSEQ_MAGENTA_CYAN", tags: c"default", description: c"Magenta Cyan" },
    LexicalClass { value: 79, name: c"SCE_ESCSEQ_CYAN_CYAN", tags: c"default", description: c"Cyan Cyan" },
    LexicalClass { value: 80, name: c"SCE_ESCSEQ_WHITE_CYAN", tags: c"default", description: c"White Cyan" },
    LexicalClass { value: 81, name: c"SCE_ESCSEQ_DEFAULT_WHITE", tags: c"default", description: c"Default White" },
    LexicalClass { value: 82, name: c"SCE_ESCSEQ_BLACK_WHITE", tags: c"default", description: c"Black White" },
    LexicalClass { value: 83, name: c"SCE_ESCSEQ_RED_WHITE", tags: c"default", description: c"Red White" },
    LexicalClass { value: 84, name: c"SCE_ESCSEQ_GREEN_WHITE", tags: c"default", description: c"Green White" },
    LexicalClass { value: 85, name: c"SCE_ESCSEQ_YELLOW_WHITE", tags: c"default", description: c"Yellow White" },
    LexicalClass { value: 86, name: c"SCE_ESCSEQ_BLUE_WHITE", tags: c"default", description: c"Blue White" },
    LexicalClass { value: 87, name: c"SCE_ESCSEQ_MAGENTA_WHITE", tags: c"default", description: c"Magenta White" },
    LexicalClass { value: 88, name: c"SCE_ESCSEQ_CYAN_WHITE", tags: c"default", description: c"Cyan White" },
    LexicalClass { value: 89, name: c"SCE_ESCSEQ_WHITE_WHITE", tags: c"default", description: c"White White" },
    LexicalClass { value: 90, name: c"SCE_ESCSEQ_BOLD_DEFAULT", tags: c"default", description: c"Bold Default" },
    LexicalClass { value: 91, name: c"SCE_ESCSEQ_BOLD_BLACK_DEFAULT", tags: c"default", description: c"Bold Black Default" },
    LexicalClass { value: 92, name: c"SCE_ESCSEQ_BOLD_RED_DEFAULT", tags: c"default", description: c"Bold Red Default" },
    LexicalClass { value: 93, name: c"SCE_ESCSEQ_BOLD_GREEN_DEFAULT", tags: c"default", description: c"Bold Green Default" },
    LexicalClass { value: 94, name: c"SCE_ESCSEQ_BOLD_YELLOW_DEFAULT", tags: c"default", description: c"Bold Yellow Default" },
    LexicalClass { value: 95, name: c"SCE_ESCSEQ_BOLD_BLUE_DEFAULT", tags: c"default", description: c"Bold Blue Default" },
    LexicalClass { value: 96, name: c"SCE_ESCSEQ_BOLD_MAGENTA_DEFAULT", tags: c"default", description: c"Bold Magenta Default" },
    LexicalClass { value: 97, name: c"SCE_ESCSEQ_BOLD_CYAN_DEFAULT", tags: c"default", description: c"Bold Cyan Default" },
    LexicalClass { value: 98, name: c"SCE_ESCSEQ_BOLD_WHITE_DEFAULT", tags: c"default", description: c"Bold White Default" },
    LexicalClass { value: 99, name: c"SCE_ESCSEQ_BOLD_DEFAULT_BLACK", tags: c"default", description: c"Bold Default Black" },
    LexicalClass { value: 100, name: c"SCE_ESCSEQ_BOLD_BLACK_BLACK", tags: c"default", description: c"Bold Black Black" },
    LexicalClass { value: 101, name: c"SCE_ESCSEQ_BOLD_RED_BLACK", tags: c"default", description: c"Bold Red Black" },
    LexicalClass { value: 102, name: c"SCE_ESCSEQ_BOLD_GREEN_BLACK", tags: c"default", description: c"Bold Green Black" },
    LexicalClass { value: 103, name: c"SCE_ESCSEQ_BOLD_YELLOW_BLACK", tags: c"default", description: c"Bold Yellow Black" },
    LexicalClass { value: 104, name: c"SCE_ESCSEQ_BOLD_BLUE_BLACK", tags: c"default", description: c"Bold Blue Black" },
    LexicalClass { value: 105, name: c"SCE_ESCSEQ_BOLD_MAGENTA_BLACK", tags: c"default", description: c"Bold Magenta Black" },
    LexicalClass { value: 106, name: c"SCE_ESCSEQ_BOLD_CYAN_BLACK", tags: c"default", description: c"Bold Cyan Black" },
    LexicalClass { value: 107, name: c"SCE_ESCSEQ_BOLD_WHITE_BLACK", tags: c"default", description: c"Bold White Black" },
    LexicalClass { value: 108, name: c"SCE_ESCSEQ_BOLD_DEFAULT_RED", tags: c"default", description: c"Bold Default Red" },
    LexicalClass { value: 109, name: c"SCE_ESCSEQ_BOLD_BLACK_RED", tags: c"default", description: c"Bold Black Red" },
    LexicalClass { value: 110, name: c"SCE_ESCSEQ_BOLD_RED_RED", tags: c"default", description: c"Bold Red Red" },
    LexicalClass { value: 111, name: c"SCE_ESCSEQ_BOLD_GREEN_RED", tags: c"default", description: c"Bold Green Red" },
    LexicalClass { value: 112, name: c"SCE_ESCSEQ_BOLD_YELLOW_RED", tags: c"default", description: c"Bold Yellow Red" },
    LexicalClass { value: 113, name: c"SCE_ESCSEQ_BOLD_BLUE_RED", tags: c"default", description: c"Bold Blue Red" },
    LexicalClass { value: 114, name: c"SCE_ESCSEQ_BOLD_MAGENTA_RED", tags: c"default", description: c"Bold Magenta Red" },
    LexicalClass { value: 115, name: c"SCE_ESCSEQ_BOLD_CYAN_RED", tags: c"default", description: c"Bold Cyan Red" },
    LexicalClass { value: 116, name: c"SCE_ESCSEQ_BOLD_WHITE_RED", tags: c"default", description: c"Bold White Red" },
    LexicalClass { value: 117, name: c"SCE_ESCSEQ_BOLD_DEFAULT_GREEN", tags: c"default", description: c"Bold Default Green" },
    LexicalClass { value: 118, name: c"SCE_ESCSEQ_BOLD_BLACK_GREEN", tags: c"default", description: c"Bold Black Green" },
    LexicalClass { value: 119, name: c"SCE_ESCSEQ_BOLD_RED_GREEN", tags: c"default", description: c"Bold Red Green" },
    LexicalClass { value: 120, name: c"SCE_ESCSEQ_BOLD_GREEN_GREEN", tags: c"default", description: c"Bold Green Green" },
    LexicalClass { value: 121, name: c"SCE_ESCSEQ_BOLD_YELLOW_GREEN", tags: c"default", description: c"Bold Yellow Green" },
    LexicalClass { value: 122, name: c"SCE_ESCSEQ_BOLD_BLUE_GREEN", tags: c"default", description: c"Bold Blue Green" },
    LexicalClass { value: 123, name: c"SCE_ESCSEQ_BOLD_MAGENTA_GREEN", tags: c"default", description: c"Bold Magenta Green" },
    LexicalClass { value: 124, name: c"SCE_ESCSEQ_BOLD_CYAN_GREEN", tags: c"default", description: c"Bold Cyan Green" },
    LexicalClass { value: 125, name: c"SCE_ESCSEQ_BOLD_WHITE_GREEN", tags: c"default", description: c"Bold White Green" },
    LexicalClass { value: 126, name: c"SCE_ESCSEQ_BOLD_DEFAULT_YELLOW", tags: c"default", description: c"Bold Default Yellow" },
    LexicalClass { value: 127, name: c"SCE_ESCSEQ_BOLD_BLACK_YELLOW", tags: c"default", description: c"Bold Black Yellow" },
    LexicalClass { value: 128, name: c"SCE_ESCSEQ_BOLD_RED_YELLOW", tags: c"default", description: c"Bold Red Yellow" },
    LexicalClass { value: 129, name: c"SCE_ESCSEQ_BOLD_GREEN_YELLOW", tags: c"default", description: c"Bold Green Yellow" },
    LexicalClass { value: 130, name: c"SCE_ESCSEQ_BOLD_YELLOW_YELLOW", tags: c"default", description: c"Bold Yellow Yellow" },
    LexicalClass { value: 131, name: c"SCE_ESCSEQ_BOLD_BLUE_YELLOW", tags: c"default", description: c"Bold Blue Yellow" },
    LexicalClass { value: 132, name: c"SCE_ESCSEQ_BOLD_MAGENTA_YELLOW", tags: c"default", description: c"Bold Magenta Yellow" },
    LexicalClass { value: 133, name: c"SCE_ESCSEQ_BOLD_CYAN_YELLOW", tags: c"default", description: c"Bold Cyan Yellow" },
    LexicalClass { value: 134, name: c"SCE_ESCSEQ_BOLD_WHITE_YELLOW", tags: c"default", description: c"Bold White Yellow" },
    LexicalClass { value: 135, name: c"SCE_ESCSEQ_BOLD_DEFAULT_BLUE", tags: c"default", description: c"Bold Default Blue" },
    LexicalClass { value: 136, name: c"SCE_ESCSEQ_BOLD_BLACK_BLUE", tags: c"default", description: c"Bold Black Blue" },
    LexicalClass { value: 137, name: c"SCE_ESCSEQ_BOLD_RED_BLUE", tags: c"default", description: c"Bold Red Blue" },
    LexicalClass { value: 138, name: c"SCE_ESCSEQ_BOLD_GREEN_BLUE", tags: c"default", description: c"Bold Green Blue" },
    LexicalClass { value: 139, name: c"SCE_ESCSEQ_BOLD_YELLOW_BLUE", tags: c"default", description: c"Bold Yellow Blue" },
    LexicalClass { value: 140, name: c"SCE_ESCSEQ_BOLD_BLUE_BLUE", tags: c"default", description: c"Bold Blue Blue" },
    LexicalClass { value: 141, name: c"SCE_ESCSEQ_BOLD_MAGENTA_BLUE", tags: c"default", description: c"Bold Magenta Blue" },
    LexicalClass { value: 142, name: c"SCE_ESCSEQ_BOLD_CYAN_BLUE", tags: c"default", description: c"Bold Cyan Blue" },
    LexicalClass { value: 143, name: c"SCE_ESCSEQ_BOLD_WHITE_BLUE", tags: c"default", description: c"Bold White Blue" },
    LexicalClass { value: 144, name: c"SCE_ESCSEQ_BOLD_DEFAULT_MAGENTA", tags: c"default", description: c"Bold Default Magenta" },
    LexicalClass { value: 145, name: c"SCE_ESCSEQ_BOLD_BLACK_MAGENTA", tags: c"default", description: c"Bold Black Magenta" },
    LexicalClass { value: 146, name: c"SCE_ESCSEQ_BOLD_RED_MAGENTA", tags: c"default", description: c"Bold Red Magenta" },
    LexicalClass { value: 147, name: c"SCE_ESCSEQ_BOLD_GREEN_MAGENTA", tags: c"default", description: c"Bold Green Magenta" },
    LexicalClass { value: 148, name: c"SCE_ESCSEQ_BOLD_YELLOW_MAGENTA", tags: c"default", description: c"Bold Yellow Magenta" },
    LexicalClass { value: 149, name: c"SCE_ESCSEQ_BOLD_BLUE_MAGENTA", tags: c"default", description: c"Bold Blue Magenta" },
    LexicalClass { value: 150, name: c"SCE_ESCSEQ_BOLD_MAGENTA_MAGENTA", tags: c"default", description: c"Bold Magenta Magenta" },
    LexicalClass { value: 151, name: c"SCE_ESCSEQ_BOLD_CYAN_MAGENTA", tags: c"default", description: c"Bold Cyan Magenta" },
    LexicalClass { value: 152, name: c"SCE_ESCSEQ_BOLD_WHITE_MAGENTA", tags: c"default", description: c"Bold White Magenta" },
    LexicalClass { value: 153, name: c"SCE_ESCSEQ_BOLD_DEFAULT_CYAN", tags: c"default", description: c"Bold Default Cyan" },
    LexicalClass { value: 154, name: c"SCE_ESCSEQ_BOLD_BLACK_CYAN", tags: c"default", description: c"Bold Black Cyan" },
    LexicalClass { value: 155, name: c"SCE_ESCSEQ_BOLD_RED_CYAN", tags: c"default", description: c"Bold Red Cyan" },
    LexicalClass { value: 156, name: c"SCE_ESCSEQ_BOLD_GREEN_CYAN", tags: c"default", description: c"Bold Green Cyan" },
    LexicalClass { value: 157, name: c"SCE_ESCSEQ_BOLD_YELLOW_CYAN", tags: c"default", description: c"Bold Yellow Cyan" },
    LexicalClass { value: 158, name: c"SCE_ESCSEQ_BOLD_BLUE_CYAN", tags: c"default", description: c"Bold Blue Cyan" },
    LexicalClass { value: 159, name: c"SCE_ESCSEQ_BOLD_MAGENTA_CYAN", tags: c"default", description: c"Bold Magenta Cyan" },
    LexicalClass { value: 160, name: c"SCE_ESCSEQ_BOLD_CYAN_CYAN", tags: c"default", description: c"Bold Cyan Cyan" },
    LexicalClass { value: 161, name: c"SCE_ESCSEQ_BOLD_WHITE_CYAN", tags: c"default", description: c"Bold White Cyan" },
    LexicalClass { value: 162, name: c"SCE_ESCSEQ_BOLD_DEFAULT_WHITE", tags: c"default", description: c"Bold Default White" },
    LexicalClass { value: 163, name: c"SCE_ESCSEQ_BOLD_BLACK_WHITE", tags: c"default", description: c"Bold Black White" },
    LexicalClass { value: 164, name: c"SCE_ESCSEQ_BOLD_RED_WHITE", tags: c"default", description: c"Bold Red White" },
    LexicalClass { value: 165, name: c"SCE_ESCSEQ_BOLD_GREEN_WHITE", tags: c"default", description: c"Bold Green White" },
    LexicalClass { value: 166, name: c"SCE_ESCSEQ_BOLD_YELLOW_WHITE", tags: c"default", description: c"Bold Yellow White" },
    LexicalClass { value: 167, name: c"SCE_ESCSEQ_BOLD_BLUE_WHITE", tags: c"default", description: c"Bold Blue White" },
    LexicalClass { value: 168, name: c"SCE_ESCSEQ_BOLD_MAGENTA_WHITE", tags: c"default", description: c"Bold Magenta White" },
    LexicalClass { value: 169, name: c"SCE_ESCSEQ_BOLD_CYAN_WHITE", tags: c"default", description: c"Bold Cyan White" },
    LexicalClass { value: 170, name: c"SCE_ESCSEQ_BOLD_WHITE_WHITE", tags: c"default", description: c"Bold White White" },
    LexicalClass { value: 171, name: c"SCE_ESCSEQ_IDENTIFIER", tags: c"default", description: c"Sequence Identifier" },
    LexicalClass { value: 172, name: c"SCE_ESCSEQ_UNKNOWN", tags: c"default", description: c"Sequence Unknown" },
];

struct LexerEscSeq {
    options: OptionsEscSeq,
    option_set: OptionSet<OptionsEscSeq>,
}

impl Lexer for LexerEscSeq {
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
    fn lex(&mut self, start: usize, length: Position, _: i32, document: *mut IDocument) {
        let mut accessor = unsafe { Accessor::new(document, std::ptr::null()) };
        if valid_range(start, length, accessor.length()) {
            unsafe { notex_escseq_lex(support::Source::of(&mut accessor).0, start, length as usize, self.options.colour_text) }
        }
    }
    fn lexical_classes(&self) -> &'static [LexicalClass] {
        CLASSES
    }
    fn get_name(&mut self) -> *const c_char {
        c"escseq".as_ptr()
    }
    fn get_identifier(&mut self) -> i32 {
        142 // SCLEX_ESCSEQ
    }
}

unsafe extern "C" fn factory() -> *mut std::ffi::c_void {
    into_raw(Box::new(LexerEscSeq { options: OptionsEscSeq::default(), option_set: option_set() }))
}

pub static MODULE: LexerModule = LexerModule {
    language: 142, // SCLEX_ESCSEQ
    name: c"escseq",
    create: Create::Factory(factory),
    word_list_descriptions: Some(&[]),
};
