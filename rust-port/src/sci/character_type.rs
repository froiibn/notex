// Rust port of Scintilla's CharacterType.h (tests for character type) and of the
// CharacterCategoryMap.h interface the document uses.
// Copyright 2007 and 2013 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The Unicode general category table is the product's existing Rust port of
// CharacterCategoryMap.cxx (`crate::scintilla_character::categorise`), which the
// reference tests already compare with the original.

/// `CharacterCategory`: Unicode general categories in Scintilla's order.
pub mod category {
    pub const LU: u8 = 0;
    pub const LL: u8 = 1;
    pub const LT: u8 = 2;
    pub const LM: u8 = 3;
    pub const LO: u8 = 4;
    pub const MN: u8 = 5;
    pub const MC: u8 = 6;
    pub const ME: u8 = 7;
    pub const ND: u8 = 8;
    pub const NL: u8 = 9;
    pub const NO: u8 = 10;
    pub const PC: u8 = 11;
    pub const PD: u8 = 12;
    pub const PS: u8 = 13;
    pub const PE: u8 = 14;
    pub const PI: u8 = 15;
    pub const PF: u8 = 16;
    pub const PO: u8 = 17;
    pub const SM: u8 = 18;
    pub const SC: u8 = 19;
    pub const SK: u8 = 20;
    pub const SO: u8 = 21;
    pub const ZS: u8 = 22;
    pub const ZL: u8 = 23;
    pub const ZP: u8 = 24;
    pub const CC: u8 = 25;
    pub const CF: u8 = 26;
    pub const CS: u8 = 27;
    pub const CO: u8 = 28;
    pub const CN: u8 = 29;
}

/// `CategoriseCharacter`. Values outside 0..=0x10FFFF are unassigned (`ccCn`).
pub fn categorise_character(character: i32) -> u8 {
    crate::scintilla_character::categorise(character)
}

const MAX_UNICODE: i32 = 0x10FFFF;
const DENSE_SIZE: i32 = 0x100;

/// `CharacterCategoryMap`. The original keeps a dense table of the first `size`
/// characters; every lookup gives the same category as the range search, so only
/// the size is state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterCategoryMap {
    size: i32,
}

impl Default for CharacterCategoryMap {
    fn default() -> Self {
        Self { size: DENSE_SIZE }
    }
}

impl CharacterCategoryMap {
    pub fn category_for(&self, character: i32) -> u8 {
        categorise_character(character)
    }

    pub fn size(&self) -> i32 {
        self.size
    }

    pub fn optimize(&mut self, count_characters: i32) {
        self.size = count_characters.clamp(256, MAX_UNICODE + 1);
    }
}

pub const fn is_a_space(ch: i32) -> bool {
    ch == b' ' as i32 || (ch >= 0x09 && ch <= 0x0D)
}

pub const fn is_space_or_tab(ch: i32) -> bool {
    ch == b' ' as i32 || ch == b'\t' as i32
}

pub const fn is_eol_character(ch: i32) -> bool {
    ch == b'\r' as i32 || ch == b'\n' as i32
}

/// Used for text breaking: C0 control characters count as spaces.
pub const fn is_break_space(ch: i32) -> bool {
    ch >= 0 && ch <= b' ' as i32
}

pub const fn is_a_digit(ch: i32) -> bool {
    ch >= b'0' as i32 && ch <= b'9' as i32
}

pub const fn is_ascii(ch: i32) -> bool {
    ch >= 0 && ch <= 0x7F
}

pub const fn is_lower_case(ch: i32) -> bool {
    ch >= b'a' as i32 && ch <= b'z' as i32
}

pub const fn is_upper_case(ch: i32) -> bool {
    ch >= b'A' as i32 && ch <= b'Z' as i32
}

pub const fn is_punctuation(ch: i32) -> bool {
    matches!(ch, 0x21..=0x2F | 0x3A..=0x40 | 0x5B..=0x60 | 0x7B..=0x7E)
}

/// `MakeLowerCase` for one byte.
pub const fn make_lower_case(ch: u8) -> u8 {
    ch.to_ascii_lowercase()
}

/// A `char` of the original as the `int` its predicates receive: bytes from 0x80
/// are negative.
pub const fn signed(ch: u8) -> i32 {
    ch as i8 as i32
}
