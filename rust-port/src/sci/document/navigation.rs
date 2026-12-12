// Rust port of the character, word and position movement of Scintilla's Document.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{CharacterExtracted, Document, EncodingFamily, CP_UTF8};
use crate::sci::char_classify::CharacterClass;
use crate::sci::character_type::{
    category, categorise_character, is_a_digit, is_a_space, is_ascii, is_break_space, is_eol_character, is_lower_case,
    is_punctuation, is_space_or_tab, is_upper_case, signed,
};
use crate::sci::dbcs::{dbcs_is_lead_byte, dbcs_is_trail_byte};
use crate::sci::uni_conversion::{
    unicode_from_utf8, unicode_from_utf8_view, utf8_bytes_of_lead, utf8_classify, utf8_is_ascii, utf8_is_first_byte,
    utf8_is_trail_byte, utf8_is_valid, UNICODE_REPLACEMENT_CHAR, UTF8_MASK_INVALID, UTF8_MASK_WIDTH, UTF8_MAX_BYTES,
};
use crate::sci::{Position, INVALID_POSITION};

const FIRST_NON_ASCII: u32 = 0x80;

pub(super) const CHARACTER_EMPTY: CharacterExtracted = CharacterExtracted { character: UNICODE_REPLACEMENT_CHAR, width_bytes: 0 };
pub(super) const CHARACTER_BAD_BYTE: CharacterExtracted = CharacterExtracted { character: UNICODE_REPLACEMENT_CHAR, width_bytes: 1 };

impl CharacterExtracted {
    pub const fn new(character: u32, width_bytes: u32) -> Self {
        Self { character, width_bytes }
    }

    /// For UTF-8: `char_bytes` holds `width_char_bytes` bytes of the character.
    pub fn from_utf8(char_bytes: &[u8]) -> Self {
        let utf8_status = utf8_classify(char_bytes);
        if utf8_status & UTF8_MASK_INVALID != 0 {
            // Treat as invalid and use up just one byte
            return CHARACTER_BAD_BYTE;
        }
        Self { character: unicode_from_utf8(char_bytes), width_bytes: (utf8_status & UTF8_MASK_WIDTH) as u32 }
    }

    /// For DBCS characters turn 2 bytes into an int.
    pub const fn dbcs(lead: u8, trail: u8) -> Self {
        Self { character: ((lead as u32) << 8) | trail as u32, width_bytes: 2 }
    }
}

/// Remove any extra bytes after the last valid character.
///
/// The original bounds the backward walk with `max(3, length)` where `min` is meant, so
/// for a one byte text of a trail byte it reads before the text and then throws from
/// `substr` inside a `noexcept` function. Here the walk stops at the start of the text.
fn discard_end_fragment(text: &mut &[u8]) {
    let Some(&back) = text.last() else {
        return;
    };
    if utf8_is_first_byte(back) {
        // Ending with start of character byte is invalid
        *text = &text[..text.len() - 1];
    } else if utf8_is_trail_byte(back) {
        // go back to the start of last character.
        const UTF8_MAX_TRAIL: usize = UTF8_MAX_BYTES - 1;
        let max_trail = UTF8_MAX_TRAIL.max(text.len());
        let mut trail = 1;
        while trail < max_trail && trail <= text.len() && utf8_is_trail_byte(text[text.len() - trail]) {
            trail += 1;
        }
        let trail = trail.min(text.len());
        let end_portion = &text[text.len() - trail..];
        if !utf8_is_valid(end_portion) {
            *text = &text[..text.len() - trail];
        }
    }
}

const fn is_base_of_grapheme(cc: u8) -> bool {
    use category::*;
    // \p{L}\p{N}\p{P}\p{Sm}\p{Sc}\p{So}\p{Zs} and Control
    matches!(cc, LU | LL | LT | LM | LO | ND | NL | NO | PC | PD | PS | PE | PI | PF | PO | SM | SC | SO | ZS | CC | CS | CO)
}

fn last_character(text: &[u8]) -> CharacterExtracted {
    if text.is_empty() {
        return CHARACTER_EMPTY;
    }
    let length = text.len();
    let mut trail = length;
    while trail > 0 && length - trail < UTF8_MAX_BYTES && utf8_is_trail_byte(text[trail - 1]) {
        trail -= 1;
    }
    let start = if trail > 0 { trail - 1 } else { trail };
    let utf8_status = utf8_classify(&text[start..]);
    if utf8_status & UTF8_MASK_INVALID != 0 {
        return CHARACTER_BAD_BYTE;
    }
    CharacterExtracted::new(unicode_from_utf8_view(&text[start..]), (utf8_status & UTF8_MASK_WIDTH) as u32)
}

/// Handle the simple common case where a base character may be followed by accents
/// and similar marks by discarding until start of base character. Returns whether
/// `text` was shortened.
pub fn discard_last_combined_character(text: &mut &[u8]) -> bool {
    // combining character sequence = ccs-base? ccs-extend+
    // ccs-base := [\p{L}\p{N}\p{P}\p{S}\p{Zs}]
    // ccs-extend := [\p{M}\p{Join_Control}]
    // Modified to move Sk (Symbol Modifier) from ccs-base to ccs-extend to preserve modified emoji
    let mut truncated = *text;
    while truncated.len() > UTF8_MAX_BYTES {
        // Give up when short
        let ce = last_character(truncated);
        let cc = categorise_character(ce.character as i32);
        truncated = &truncated[..truncated.len() - ce.width_bytes as usize];
        if is_base_of_grapheme(cc) {
            *text = truncated;
            return true;
        }
    }
    // No base character found so just leave as is
    false
}

fn char_bytes_at(doc: &Document, position: Position, lead_byte: u8, width: usize) -> [u8; UTF8_MAX_BYTES] {
    let mut char_bytes = [0u8; UTF8_MAX_BYTES];
    char_bytes[0] = lead_byte;
    for (b, byte) in char_bytes.iter_mut().enumerate().take(width).skip(1) {
        *byte = doc.cb.u_char_at(position + b as Position);
    }
    char_bytes
}

impl Document {
    pub fn clamp_position_into_document(&self, pos: Position) -> Position {
        pos.clamp(0, self.length())
    }

    pub fn is_crlf(&self, pos: Position) -> bool {
        if pos < 0 || pos >= self.length() - 1 {
            return false;
        }
        self.cb.char_at(pos) == b'\r' && self.cb.char_at(pos + 1) == b'\n'
    }

    pub fn len_char(&self, pos: Position) -> i32 {
        if pos < 0 || pos >= self.length() {
            // Returning 1 instead of 0 to defend against hanging with a loop that goes (or starts) out of bounds.
            return 1;
        }
        if self.is_crlf(pos) {
            return 2;
        }
        let lead_byte = self.cb.u_char_at(pos);
        if self.dbcs_code_page == 0 || utf8_is_ascii(lead_byte) {
            // Common case: ASCII character
            return 1;
        }
        if CP_UTF8 == self.dbcs_code_page {
            let width_char_bytes = utf8_bytes_of_lead(lead_byte);
            let char_bytes = char_bytes_at(self, pos, lead_byte, width_char_bytes);
            let utf8_status = utf8_classify(&char_bytes[..width_char_bytes]);
            if utf8_status & UTF8_MASK_INVALID != 0 {
                // Treat as invalid and use up just one byte
                return 1;
            }
            return utf8_status & UTF8_MASK_WIDTH;
        }
        if self.is_dbcs_lead_byte_no_except(lead_byte) && self.is_dbcs_trail_byte_no_except(self.cb.char_at(pos + 1)) {
            return 2;
        }
        1
    }

    /// Whether `pos` is inside a valid UTF-8 character; if so its `(start, end)`.
    pub fn in_good_utf8(&self, pos: Position) -> Option<(Position, Position)> {
        let mut trail = pos;
        while trail > 0 && pos - trail < UTF8_MAX_BYTES as Position && utf8_is_trail_byte(self.cb.u_char_at(trail - 1)) {
            trail -= 1;
        }
        let start = if trail > 0 { trail - 1 } else { trail };

        let lead_byte = self.cb.u_char_at(start);
        let width_char_bytes = utf8_bytes_of_lead(lead_byte);
        if width_char_bytes == 1 {
            return None;
        }
        let trail_bytes = width_char_bytes as Position - 1;
        let len = pos - start;
        if len > trail_bytes {
            // pos too far from lead
            return None;
        }
        let mut char_bytes = [0u8; UTF8_MAX_BYTES];
        char_bytes[0] = lead_byte;
        let mut b = 1;
        while b < width_char_bytes && start + (b as Position) < self.cb.length() {
            char_bytes[b] = self.cb.char_at(start + b as Position);
            b += 1;
        }
        let utf8_status = utf8_classify(&char_bytes[..width_char_bytes]);
        if utf8_status & UTF8_MASK_INVALID != 0 {
            return None;
        }
        Some((start, start + width_char_bytes as Position))
    }

    /// Normalise a position so that it is not part way through a multi-byte character.
    /// This can occur in two situations -
    /// When lines are terminated with \r\n pairs which should be treated as one character.
    /// When displaying DBCS text such as Japanese.
    /// If moving, move the position in the indicated direction.
    pub fn move_position_outside_char(&self, mut pos: Position, move_dir: Position, check_line_end: bool) -> Position {
        // If out of range, just return minimum/maximum value.
        if pos <= 0 {
            return 0;
        }
        if pos >= self.length() {
            return self.length();
        }

        if check_line_end && self.is_crlf(pos - 1) {
            if move_dir > 0 {
                return pos + 1;
            }
            return pos - 1;
        }

        if self.dbcs_code_page != 0 {
            if CP_UTF8 == self.dbcs_code_page {
                let ch = self.cb.u_char_at(pos);
                // If ch is not a trail byte then pos is valid intercharacter position
                if utf8_is_trail_byte(ch)
                    && let Some((start_utf, end_utf)) = self.in_good_utf8(pos)
                {
                    // ch is a trail byte within a UTF-8 character
                    pos = if move_dir > 0 { end_utf } else { start_utf };
                }
                // Else invalid UTF-8 so return position of isolated trail byte
            } else {
                // Step back until a non-lead-byte is found.
                let mut pos_check = pos;
                while pos_check > 0 && self.is_dbcs_lead_byte_no_except(self.cb.char_at(pos_check - 1)) {
                    pos_check -= 1;
                }

                // Check from known start of character.
                while pos_check < pos {
                    let mbsize = if self.is_dbcs_dual_byte_at(pos_check) { 2 } else { 1 };
                    if pos_check + mbsize == pos {
                        return pos;
                    }
                    if pos_check + mbsize > pos {
                        if move_dir > 0 {
                            return pos_check + mbsize;
                        }
                        return pos_check;
                    }
                    pos_check += mbsize;
                }
            }
        }

        pos
    }

    /// `NextPosition` moves between valid positions - it can not handle a position in
    /// the middle of a multi-byte character. A \r\n pair is treated as two characters.
    pub fn next_position(&self, mut pos: Position, move_dir: i32) -> Position {
        // If out of range, just return minimum/maximum value.
        let increment: Position = if move_dir > 0 { 1 } else { -1 };
        if pos + increment <= 0 {
            return 0;
        }
        let length = self.length();
        if pos + increment >= length {
            return length;
        }

        if self.dbcs_code_page != 0 {
            if CP_UTF8 == self.dbcs_code_page {
                if increment == 1 {
                    // Simple forward movement case so can avoid some checks
                    let lead_byte = self.cb.u_char_at(pos);
                    if utf8_is_ascii(lead_byte) {
                        // Single byte character or invalid
                        pos += 1;
                    } else {
                        let width_char_bytes = utf8_bytes_of_lead(lead_byte);
                        let char_bytes = char_bytes_at(self, pos, lead_byte, width_char_bytes);
                        let utf8_status = utf8_classify(&char_bytes[..width_char_bytes]);
                        if utf8_status & UTF8_MASK_INVALID != 0 {
                            pos += 1;
                        } else {
                            pos += (utf8_status & UTF8_MASK_WIDTH) as Position;
                        }
                    }
                } else {
                    // Examine byte before position
                    pos -= 1;
                    let ch = self.cb.u_char_at(pos);
                    // If ch is not a trail byte then pos is valid intercharacter position
                    if utf8_is_trail_byte(ch)
                        && let Some((start_utf, _)) = self.in_good_utf8(pos)
                    {
                        // If ch is a trail byte in a valid UTF-8 character then return start of character
                        pos = start_utf;
                    }
                    // Else invalid UTF-8 so return position of isolated trail byte
                }
            } else if move_dir > 0 {
                let mbsize = if self.is_dbcs_dual_byte_at(pos) { 2 } else { 1 };
                pos = (pos + mbsize).min(length);
            } else {
                // How to Go Backward in a DBCS String
                if self.is_dbcs_lead_byte_no_except(self.cb.char_at(pos - 1)) {
                    // Should actually be trail byte
                    if self.is_dbcs_dual_byte_at(pos - 2) {
                        return pos - 2;
                    }
                    // Invalid byte pair so treat as one byte wide
                    return pos - 1;
                }
                // Otherwise, step back until a non-lead-byte is found.
                let mut pos_temp = pos - 1;
                loop {
                    pos_temp -= 1;
                    if !(pos_temp >= 0 && self.is_dbcs_lead_byte_no_except(self.cb.char_at(pos_temp))) {
                        break;
                    }
                }
                // Now pos_temp+1 must point to the beginning of a character,
                // so figure out whether we went back an even or an odd
                // number of bytes and go back 1 or 2 bytes, respectively.
                let width_last = ((pos - pos_temp) & 1) + 1;
                if width_last == 2 && self.is_dbcs_dual_byte_at(pos - width_last) {
                    return pos - width_last;
                }
                // Byte before pos may be valid character or may be an invalid second byte
                return pos - 1;
            }
        } else {
            pos += increment;
        }

        pos
    }

    /// Returns true if pos changed.
    pub fn next_character(&self, pos: &mut Position, move_dir: i32) -> bool {
        let pos_next = self.next_position(*pos, move_dir);
        if pos_next == *pos {
            return false;
        }
        *pos = pos_next;
        true
    }

    pub fn character_after(&self, position: Position) -> CharacterExtracted {
        if position >= self.length() {
            return CHARACTER_EMPTY;
        }
        let lead_byte = self.cb.u_char_at(position);
        if self.dbcs_code_page == 0 || utf8_is_ascii(lead_byte) {
            // Common case: ASCII character
            return CharacterExtracted::new(u32::from(lead_byte), 1);
        }
        if CP_UTF8 == self.dbcs_code_page {
            let width_char_bytes = utf8_bytes_of_lead(lead_byte);
            let char_bytes = char_bytes_at(self, position, lead_byte, width_char_bytes);
            return CharacterExtracted::from_utf8(&char_bytes[..width_char_bytes]);
        }
        if self.is_dbcs_lead_byte_no_except(lead_byte) {
            let trail_byte = self.cb.u_char_at(position + 1);
            if self.is_dbcs_trail_byte_no_except(trail_byte) {
                return CharacterExtracted::dbcs(lead_byte, trail_byte);
            }
        }
        CharacterExtracted::new(u32::from(lead_byte), 1)
    }

    pub fn character_before(&self, mut position: Position) -> CharacterExtracted {
        if position <= 0 {
            return CHARACTER_EMPTY;
        }
        let previous_byte = self.cb.u_char_at(position - 1);
        if 0 == self.dbcs_code_page {
            return CharacterExtracted::new(u32::from(previous_byte), 1);
        }
        if CP_UTF8 == self.dbcs_code_page {
            if utf8_is_ascii(previous_byte) {
                return CharacterExtracted::new(u32::from(previous_byte), 1);
            }
            position -= 1;
            // If previousByte is not a trail byte then its invalid
            if utf8_is_trail_byte(previous_byte)
                && let Some((start_utf, end_utf)) = self.in_good_utf8(position)
            {
                // If previousByte is a trail byte in a valid UTF-8 character then find start of character
                let width_char_bytes = (end_utf - start_utf) as usize;
                let mut char_bytes = [0u8; UTF8_MAX_BYTES];
                for (b, byte) in char_bytes.iter_mut().enumerate().take(width_char_bytes) {
                    *byte = self.cb.u_char_at(start_utf + b as Position);
                }
                return CharacterExtracted::from_utf8(&char_bytes[..width_char_bytes]);
            }
            // Else invalid UTF-8 so return position of isolated trail byte
            return CHARACTER_BAD_BYTE;
        }
        // Moving backwards in DBCS is complex so use NextPosition
        let pos_start_character = self.next_position(position, -1);
        self.character_after(pos_start_character)
    }

    /// Returns `INVALID_POSITION` on out-of-bounds.
    pub fn get_relative_position(&self, position_start: Position, mut character_offset: Position) -> Position {
        let mut pos = position_start;
        if self.dbcs_code_page != 0 {
            let increment: i32 = if character_offset > 0 { 1 } else { -1 };
            while character_offset != 0 {
                let pos_next = self.next_position(pos, increment);
                if pos_next == pos {
                    return INVALID_POSITION;
                }
                pos = pos_next;
                character_offset -= increment as Position;
            }
        } else {
            pos = position_start + character_offset;
            if pos < 0 || pos > self.length() {
                return INVALID_POSITION;
            }
        }
        pos
    }

    pub fn get_relative_position_utf16(&self, position_start: Position, mut character_offset: Position) -> Position {
        let mut pos = position_start;
        if self.dbcs_code_page != 0 {
            let increment: i32 = if character_offset > 0 { 1 } else { -1 };
            while character_offset != 0 {
                let pos_next = self.next_position(pos, increment);
                if pos_next == pos {
                    return INVALID_POSITION;
                }
                if (pos - pos_next).abs() > 3 {
                    // 4 byte character = 2*UTF16.
                    character_offset -= increment as Position;
                }
                pos = pos_next;
                character_offset -= increment as Position;
            }
        } else {
            pos = position_start + character_offset;
            if pos < 0 || pos > self.length() {
                return INVALID_POSITION;
            }
        }
        pos
    }

    /// The character at `position` and its width in bytes.
    pub fn get_character_and_width(&self, position: Position) -> (i32, Position) {
        let mut bytes_in_character = 1;
        let lead_byte = self.cb.u_char_at(position);
        let mut character = i32::from(lead_byte);
        if self.dbcs_code_page != 0 && !utf8_is_ascii(lead_byte) {
            if CP_UTF8 == self.dbcs_code_page {
                let width_char_bytes = utf8_bytes_of_lead(lead_byte);
                let char_bytes = char_bytes_at(self, position, lead_byte, width_char_bytes);
                let utf8_status = utf8_classify(&char_bytes[..width_char_bytes]);
                if utf8_status & UTF8_MASK_INVALID != 0 {
                    // Report as singleton surrogate values which are invalid Unicode
                    const SINGLETON_INVALID_START: i32 = 0xDC80;
                    character = SINGLETON_INVALID_START + i32::from(lead_byte);
                } else {
                    bytes_in_character = (utf8_status & UTF8_MASK_WIDTH) as Position;
                    character = unicode_from_utf8(&char_bytes) as i32;
                }
            } else if self.is_dbcs_lead_byte_no_except(lead_byte) {
                let trail_byte = self.cb.u_char_at(position + 1);
                if self.is_dbcs_trail_byte_no_except(trail_byte) {
                    bytes_in_character = 2;
                    character = (i32::from(lead_byte) << 8) | i32::from(trail_byte);
                }
            }
        }
        (character, bytes_in_character)
    }

    pub fn code_page(&self) -> i32 {
        self.dbcs_code_page
    }

    /// Used by lexers so must match `IDocument` method exactly.
    pub fn is_dbcs_lead_byte(&self, ch: u8) -> bool {
        self.is_dbcs_lead_byte_no_except(ch)
    }

    pub fn is_dbcs_lead_byte_no_except(&self, ch: u8) -> bool {
        dbcs_is_lead_byte(self.dbcs_code_page, ch)
    }

    pub fn is_dbcs_trail_byte_no_except(&self, ch: u8) -> bool {
        dbcs_is_trail_byte(self.dbcs_code_page, ch)
    }

    pub fn dbcs_min_trail_byte(&self) -> u8 {
        match self.dbcs_code_page {
            932 | 936 | 950 => 0x40, // Shift_jis, GBK, Big5
            949 => 0x41,             // Korean Wansung KS C-5601-1987
            1361 => 0x31,            // Korean Johab KS C-5601-1992
            // UTF-8 or single byte, should not occur as not DBCS
            _ => 0,
        }
    }

    pub fn dbcs_draw_bytes(&self, text: &[u8]) -> i32 {
        if text.len() <= 1 {
            return text.len() as i32;
        }
        if self.is_dbcs_lead_byte_no_except(text[0]) {
            return if self.is_dbcs_trail_byte_no_except(text[1]) { 2 } else { 1 };
        }
        1
    }

    pub fn is_dbcs_dual_byte_at(&self, pos: Position) -> bool {
        self.is_dbcs_lead_byte_no_except(self.cb.char_at(pos)) && self.is_dbcs_trail_byte_no_except(self.cb.char_at(pos + 1))
    }

    /// Need to break text into segments near end but taking into account the encoding
    /// to not break inside a UTF-8 or DBCS character and also trying to avoid breaking
    /// inside a pair of combining characters, or inside ligatures.
    ///
    /// The original requires more than one byte of text (it steps before the start of
    /// shorter text); here empty and one byte texts give 0.
    pub fn safe_segment(&self, mut text: &[u8]) -> usize {
        if text.len() <= 1 {
            return 0;
        }
        // check space first as most written language use spaces.
        for index in (1..text.len()).rev() {
            if is_break_space(signed(text[index])) {
                return index;
            }
        }

        if self.dbcs_code_page == 0 || self.dbcs_code_page == CP_UTF8 {
            if self.dbcs_code_page != 0 {
                // UTF-8
                discard_end_fragment(&mut text);
                if discard_last_combined_character(&mut text) {
                    return text.len();
                }
            }
            if text.len() <= 1 {
                return 0;
            }
            // backward iterate for UTF-8 and single byte encoding to find word and punctuation boundary.
            let mut it = text.len() - 1;
            let punctuation = is_punctuation(signed(text[it]));
            loop {
                it -= 1;
                if punctuation != is_punctuation(signed(text[it])) {
                    return it + 1;
                }
                if it == 0 {
                    break;
                }
            }
            return text.len() - 1;
        }

        // forward iterate for DBCS to find word and punctuation boundary.
        let mut last_punctuation_break = 0;
        let mut last_encoding_allowed_break = 0;
        let mut cc_prev = CharacterClass::Space;
        let mut j = 0;
        while j < text.len() {
            let ch = text[j];
            last_encoding_allowed_break = j;
            j += 1;

            let mut cc = CharacterClass::Word;
            if utf8_is_ascii(ch) {
                if is_punctuation(i32::from(ch)) {
                    cc = CharacterClass::Punctuation;
                }
            } else {
                j += usize::from(self.is_dbcs_lead_byte_no_except(ch));
            }
            if cc != cc_prev {
                cc_prev = cc;
                last_punctuation_break = last_encoding_allowed_break;
            }
        }
        if last_punctuation_break != 0 { last_punctuation_break } else { last_encoding_allowed_break }
    }

    pub fn code_page_family(&self) -> EncodingFamily {
        if CP_UTF8 == self.dbcs_code_page {
            return EncodingFamily::Unicode;
        }
        if self.dbcs_code_page != 0 {
            return EncodingFamily::Dbcs;
        }
        EncodingFamily::EightBit
    }

    pub fn word_character_class(&self, ch: u32) -> CharacterClass {
        if self.dbcs_code_page != 0 && ch >= FIRST_NON_ASCII {
            if CP_UTF8 == self.dbcs_code_page {
                // Use hard coded Unicode class
                use category::*;
                return match self.char_map.category_for(ch as i32) {
                    // Separator, Line/Paragraph
                    ZL | ZP => CharacterClass::NewLine,
                    // Separator, Space; Other
                    ZS | CC | CF | CS | CO | CN => CharacterClass::Space,
                    // Letter; Number; Mark - includes combining diacritics
                    LU | LL | LT | LM | LO | ND | NL | NO | MN | MC | ME => CharacterClass::Word,
                    // Punctuation; Symbol
                    _ => CharacterClass::Punctuation,
                };
            }
            // Asian DBCS
            return CharacterClass::Word;
        }
        self.char_class.class(ch as u8)
    }

    /// The character before `pos` for a search that goes back over it. Behind the end of a
    /// DBCS document, where a selection can be, `character_before` has no width. The
    /// original searches there for ever; this goes back to the text.
    fn step_before(&self, pos: Position) -> CharacterExtracted {
        let ce = self.character_before(pos);
        CharacterExtracted::new(ce.character, ce.width_bytes.max(1))
    }

    /// Used by commands that want to select whole words. Finds the start of word at
    /// pos when delta < 0 or the end of the word when delta >= 0.
    pub fn extend_word_select(&self, mut pos: Position, delta: i32, only_word_characters: bool) -> Position {
        let mut cc_start = CharacterClass::Word;
        if delta < 0 {
            if !only_word_characters {
                let ce = self.step_before(pos);
                cc_start = self.word_character_class(ce.character);
            }
            while pos > 0 {
                let ce = self.step_before(pos);
                if self.word_character_class(ce.character) != cc_start {
                    break;
                }
                pos -= ce.width_bytes as Position;
            }
        } else {
            if !only_word_characters && pos < self.length() {
                let ce = self.character_after(pos);
                cc_start = self.word_character_class(ce.character);
            }
            while pos < self.length() {
                let ce = self.character_after(pos);
                if self.word_character_class(ce.character) != cc_start {
                    break;
                }
                pos += ce.width_bytes as Position;
            }
        }
        self.move_position_outside_char(pos, delta as Position, true)
    }

    /// Find the start of the next word in either a forward (delta >= 0) or backwards
    /// direction (delta < 0). Used by cursor movement by word commands.
    pub fn next_word_start(&self, mut pos: Position, delta: i32) -> Position {
        if delta < 0 {
            while pos > 0 {
                let ce = self.step_before(pos);
                if self.word_character_class(ce.character) != CharacterClass::Space {
                    break;
                }
                pos -= ce.width_bytes as Position;
            }
            if pos > 0 {
                let ce = self.step_before(pos);
                let cc_start = self.word_character_class(ce.character);
                while pos > 0 {
                    let ce = self.step_before(pos);
                    if self.word_character_class(ce.character) != cc_start {
                        break;
                    }
                    pos -= ce.width_bytes as Position;
                }
            }
        } else {
            let ce = self.character_after(pos);
            let cc_start = self.word_character_class(ce.character);
            while pos < self.length() {
                let ce = self.character_after(pos);
                if self.word_character_class(ce.character) != cc_start {
                    break;
                }
                pos += ce.width_bytes as Position;
            }
            while pos < self.length() {
                let ce = self.character_after(pos);
                if self.word_character_class(ce.character) != CharacterClass::Space {
                    break;
                }
                pos += ce.width_bytes as Position;
            }
        }
        pos
    }

    /// Find the end of the next word in either a forward (delta >= 0) or backwards
    /// direction (delta < 0). Used by cursor movement by word commands.
    pub fn next_word_end(&self, mut pos: Position, delta: i32) -> Position {
        if delta < 0 {
            if pos > 0 {
                let ce = self.step_before(pos);
                let cc_start = self.word_character_class(ce.character);
                if cc_start != CharacterClass::Space {
                    while pos > 0 {
                        let ce = self.step_before(pos);
                        if self.word_character_class(ce.character) != cc_start {
                            break;
                        }
                        pos -= ce.width_bytes as Position;
                    }
                }
                while pos > 0 {
                    let ce = self.step_before(pos);
                    if self.word_character_class(ce.character) != CharacterClass::Space {
                        break;
                    }
                    pos -= ce.width_bytes as Position;
                }
            }
        } else {
            while pos < self.length() {
                let ce = self.character_after(pos);
                if self.word_character_class(ce.character) != CharacterClass::Space {
                    break;
                }
                pos += ce.width_bytes as Position;
            }
            if pos < self.length() {
                let ce = self.character_after(pos);
                let cc_start = self.word_character_class(ce.character);
                while pos < self.length() {
                    let ce = self.character_after(pos);
                    if self.word_character_class(ce.character) != cc_start {
                        break;
                    }
                    pos += ce.width_bytes as Position;
                }
            }
        }
        pos
    }

    /// Check that the character at the given position is a word or punctuation
    /// character and that the previous character is of a different character class.
    pub fn is_word_start_at(&self, pos: Position) -> bool {
        if pos >= self.length() {
            return false;
        }
        if pos >= 0 {
            let ce_pos = self.character_after(pos);
            // At start of document, treat as if space before so can be word start
            let ce_prev = if pos > 0 { self.character_before(pos) } else { CharacterExtracted::new(u32::from(b' '), 1) };
            return is_word_edge(self.word_character_class(ce_pos.character), self.word_character_class(ce_prev.character));
        }
        true
    }

    /// Check that the character before the given position is a word or punctuation
    /// character and that the next character is of a different character class.
    pub fn is_word_end_at(&self, pos: Position) -> bool {
        if pos <= 0 {
            return false;
        }
        if pos <= self.length() {
            // At end of document, treat as if space after so can be word end
            let ce_pos = if pos < self.length() { self.character_after(pos) } else { CharacterExtracted::new(u32::from(b' '), 1) };
            let ce_prev = self.character_before(pos);
            return is_word_edge(self.word_character_class(ce_prev.character), self.word_character_class(ce_pos.character));
        }
        true
    }

    /// Check that the given range is has transitions between character classes at both
    /// ends and where the characters on the inside are word or punctuation characters.
    pub fn is_word_at(&self, start: Position, end: Position) -> bool {
        start < end && self.is_word_start_at(start) && self.is_word_end_at(end)
    }

    pub fn matches_word_options(&self, word: bool, word_start: bool, pos: Position, length: Position) -> bool {
        (!word && !word_start) || (word && self.is_word_at(pos, pos + length)) || (word_start && self.is_word_start_at(pos))
    }

    pub fn extract_character(&self, position: Position) -> CharacterExtracted {
        let lead_byte = self.cb.u_char_at(position);
        if utf8_is_ascii(lead_byte) {
            // Common case: ASCII character
            return CharacterExtracted::new(u32::from(lead_byte), 1);
        }
        let width_char_bytes = utf8_bytes_of_lead(lead_byte);
        let char_bytes = char_bytes_at(self, position, lead_byte, width_char_bytes);
        CharacterExtracted::from_utf8(&char_bytes[..width_char_bytes])
    }

    pub fn is_word_part_separator(&self, ch: u32) -> bool {
        self.word_character_class(ch) == CharacterClass::Word && is_punctuation(ch as i32)
    }

    pub fn word_part_left(&self, mut pos: Position) -> Position {
        let before = |pos: Position| self.step_before(pos).width_bytes as Position;
        let after = |pos: Position| self.character_after(pos);
        if pos > 0 {
            pos -= before(pos);
            let mut ce_start = after(pos);
            if self.is_word_part_separator(ce_start.character) {
                while pos > 0 && self.is_word_part_separator(after(pos).character) {
                    pos -= before(pos);
                }
            }
            if pos > 0 {
                ce_start = after(pos);
                pos -= before(pos);
                let start = ce_start.character as i32;
                let at = |pos: Position| after(pos).character as i32;
                if is_lower_case(start) {
                    while pos > 0 && is_lower_case(at(pos)) {
                        pos -= before(pos);
                    }
                    if !is_upper_case(at(pos)) && !is_lower_case(at(pos)) {
                        pos += after(pos).width_bytes as Position;
                    }
                } else if is_upper_case(start) {
                    while pos > 0 && is_upper_case(at(pos)) {
                        pos -= before(pos);
                    }
                    if !is_upper_case(at(pos)) {
                        pos += after(pos).width_bytes as Position;
                    }
                } else if is_a_digit(start) {
                    while pos > 0 && is_a_digit(at(pos)) {
                        pos -= before(pos);
                    }
                    if !is_a_digit(at(pos)) {
                        pos += after(pos).width_bytes as Position;
                    }
                } else if is_punctuation(start) {
                    while pos > 0 && is_punctuation(at(pos)) {
                        pos -= before(pos);
                    }
                    if !is_punctuation(at(pos)) {
                        pos += after(pos).width_bytes as Position;
                    }
                } else if is_a_space(start) {
                    while pos > 0 && is_a_space(at(pos)) {
                        pos -= before(pos);
                    }
                    if !is_a_space(at(pos)) {
                        pos += after(pos).width_bytes as Position;
                    }
                } else if !is_ascii(start) {
                    while pos > 0 && !is_ascii(at(pos)) {
                        pos -= before(pos);
                    }
                    if is_ascii(at(pos)) {
                        pos += after(pos).width_bytes as Position;
                    }
                } else {
                    pos += after(pos).width_bytes as Position;
                }
            }
        }
        pos
    }

    pub fn word_part_right(&self, mut pos: Position) -> Position {
        let after = |pos: Position| self.character_after(pos);
        let at = |pos: Position| after(pos).character as i32;
        let width = |pos: Position| after(pos).width_bytes as Position;
        let mut ce_start = after(pos);
        let length = self.length();
        if self.is_word_part_separator(ce_start.character) {
            while pos < length && self.is_word_part_separator(after(pos).character) {
                pos += width(pos);
            }
            ce_start = after(pos);
        }
        let start = ce_start.character as i32;
        if !is_ascii(start) {
            while pos < length && !is_ascii(at(pos)) {
                pos += width(pos);
            }
        } else if is_lower_case(start) {
            while pos < length && is_lower_case(at(pos)) {
                pos += width(pos);
            }
        } else if is_upper_case(start) {
            if is_lower_case(at(pos + ce_start.width_bytes as Position)) {
                pos += width(pos);
                while pos < length && is_lower_case(at(pos)) {
                    pos += width(pos);
                }
            } else {
                while pos < length && is_upper_case(at(pos)) {
                    pos += width(pos);
                }
            }
            if is_lower_case(at(pos)) && is_upper_case(self.character_before(pos).character as i32) {
                pos -= self.character_before(pos).width_bytes as Position;
            }
        } else if is_a_digit(start) {
            while pos < length && is_a_digit(at(pos)) {
                pos += width(pos);
            }
        } else if is_punctuation(start) {
            while pos < length && is_punctuation(at(pos)) {
                pos += width(pos);
            }
        } else if is_a_space(start) {
            while pos < length && is_a_space(at(pos)) {
                pos += width(pos);
            }
        } else {
            pos += width(pos);
        }
        pos
    }

    pub fn extend_style_range(&self, mut pos: Position, delta: i32, single_line: bool) -> Position {
        let s_start = self.cb.style_at(pos);
        if delta < 0 {
            while pos > 0 && self.cb.style_at(pos) == s_start && (!single_line || !is_eol_character(i32::from(self.cb.char_at(pos)))) {
                pos -= 1;
            }
            pos += 1;
        } else {
            while pos < self.length()
                && self.cb.style_at(pos) == s_start
                && (!single_line || !is_eol_character(i32::from(self.cb.char_at(pos))))
            {
                pos += 1;
            }
        }
        pos
    }

    pub fn is_white_line(&self, line: crate::sci::Line) -> bool {
        let mut current_char = self.line_start(line);
        let end_line = self.line_end(line);
        while current_char < end_line {
            if !is_space_or_tab(i32::from(self.cb.char_at(current_char))) {
                return false;
            }
            current_char += 1;
        }
        true
    }

    pub fn para_up(&self, pos: Position) -> Position {
        let mut line = self.sci_line_from_position(pos);
        let start = self.line_start(line);
        if pos == start {
            line -= 1;
        }
        while line >= 0 && self.is_white_line(line) {
            // skip empty lines
            line -= 1;
        }
        while line >= 0 && !self.is_white_line(line) {
            // skip non-empty lines
            line -= 1;
        }
        line += 1;
        self.line_start(line)
    }

    pub fn para_down(&self, pos: Position) -> Position {
        let mut line = self.sci_line_from_position(pos);
        while line < self.lines_total() && !self.is_white_line(line) {
            // skip non-empty lines
            line += 1;
        }
        while line < self.lines_total() && self.is_white_line(line) {
            // skip empty lines
            line += 1;
        }
        if line < self.lines_total() {
            return self.line_start(line);
        }
        // end of a document
        self.line_end(line - 1)
    }

    pub fn brace_match(&self, mut position: Position, _max_re_style: Position, start_pos: Position, use_start_pos: bool) -> Position {
        let ch_brace = self.char_at(position);
        let ch_seek = brace_opposite(ch_brace);
        if ch_seek == 0 {
            return -1;
        }
        let sty_brace = self.style_index_at(position);
        let direction: Position = if matches!(ch_brace, b'(' | b'[' | b'{' | b'<') { 1 } else { -1 };
        let mut depth = 1;
        position = if use_start_pos { start_pos } else { position + direction };

        // Avoid using MovePositionOutsideChar to check DBCS trail byte
        let mut max_safe_char = u8::MAX;
        if self.dbcs_code_page != 0 && self.dbcs_code_page != CP_UTF8 {
            max_safe_char = self.dbcs_min_trail_byte().max(1) - 1;
        }

        while position >= 0 && position < self.length() {
            let ch_at_pos = self.char_at(position);
            if (ch_at_pos == ch_brace || ch_at_pos == ch_seek)
                && (position > self.get_end_styled() || self.style_index_at(position) == sty_brace)
                && (ch_at_pos <= max_safe_char || position == self.move_position_outside_char(position, direction, false))
            {
                depth += if ch_at_pos == ch_brace { 1 } else { -1 };
                if depth == 0 {
                    return position;
                }
            }
            position += direction;
        }
        -1
    }
}

fn is_word_edge(cc: CharacterClass, cc_next: CharacterClass) -> bool {
    cc != cc_next && matches!(cc, CharacterClass::Word | CharacterClass::Punctuation)
}

const fn brace_opposite(ch: u8) -> u8 {
    match ch {
        b'(' => b')',
        b')' => b'(',
        b'[' => b']',
        b']' => b'[',
        b'{' => b'}',
        b'}' => b'{',
        b'<' => b'>',
        b'>' => b'<',
        _ => 0,
    }
}
