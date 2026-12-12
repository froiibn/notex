// Rust port of the parts of Scintilla's UniConversion.h and UniConversion.cxx that
// the document layer needs: UTF-8 classification and multi-byte line ends.
// Copyright 1998-2001 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file describes the conditions under which this software may be distributed.

pub const UTF8_MAX_BYTES: usize = 4;

pub const UTF8_MASK_WIDTH: i32 = 0x7;
pub const UTF8_MASK_INVALID: i32 = 0x8;

const FIRST_NON_ASCII: u8 = 0x80;
const LAST_TRAIL: u8 = 0xBF;

// NEL=\xC2\x85 LS=\xE2\x80\xA8 PS=\xE2\x80\xA9
pub const FIRST_NEL: u8 = 0xC2;
pub const LAST_NEL: u8 = 0x85;
pub const FIRST_LSPS: u8 = 0xE2;
pub const MID_LSPS: u8 = 0x80;
pub const LAST_LS: u8 = 0xA8;
pub const LAST_PS: u8 = 0xA9;

/// Line separator is U+2028 \xe2\x80\xa8, paragraph separator is U+2029 \xe2\x80\xa9.
pub const UTF8_SEPARATOR_LENGTH: usize = 3;
/// NEL is U+0085 \xc2\x85.
pub const UTF8_NEL_LENGTH: usize = 2;

/// `UTF8BytesOfLead`: the byte count a lead byte announces (1 for invalid leads).
pub const fn utf8_bytes_of_lead(byte: u8) -> usize {
    match byte {
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => 1,
    }
}

pub const fn utf8_is_trail_byte(ch: u8) -> bool {
    ch >= FIRST_NON_ASCII && ch <= LAST_TRAIL
}

pub const fn utf8_is_ascii(ch: u8) -> bool {
    ch < FIRST_NON_ASCII
}

/// The first three bytes are a line or paragraph separator.
pub fn utf8_is_separator(us: &[u8]) -> bool {
    us[0] == FIRST_LSPS && us[1] == MID_LSPS && (us[2] == LAST_LS || us[2] == LAST_PS)
}

/// The first two bytes are NEL.
pub fn utf8_is_nel(us: &[u8]) -> bool {
    us[0] == FIRST_NEL && us[1] == LAST_NEL
}

/// Is the sequence of 3 bytes a UTF-8 line end? Only the last two are tested for a NEL.
pub const fn utf8_is_multibyte_line_end(ch0: u8, ch1: u8, ch2: u8) -> bool {
    (ch0 == FIRST_LSPS && ch1 == MID_LSPS && (ch2 == LAST_LS || ch2 == LAST_PS)) || (ch1 == FIRST_NEL && ch2 == LAST_NEL)
}

/// Return both the width of the first character in the text and a status saying
/// whether it is valid or invalid (`UTF8Classify`). Most invalid sequences return
/// a width of 1 so are treated as isolated bytes but the non-characters *FFFE,
/// *FFFF and FDD0 .. FDEF return 3 or 4 as they can be reasonably treated as code
/// points in some circumstances. Empty text, which the original never receives,
/// is classified as one invalid byte.
pub fn utf8_classify(us: &[u8]) -> i32 {
    let Some(&lead) = us.first() else {
        return UTF8_MASK_INVALID | 1;
    };
    if lead < 0x80 {
        // ASCII
        return 1;
    }
    let byte_count = utf8_bytes_of_lead(lead);
    if byte_count == 1 || byte_count > us.len() {
        // Invalid lead byte
        return UTF8_MASK_INVALID | 1;
    }
    if !utf8_is_trail_byte(us[1]) {
        // Invalid trail byte
        return UTF8_MASK_INVALID | 1;
    }
    match byte_count {
        2 => 2,
        3 => {
            if utf8_is_trail_byte(us[2]) {
                if lead == 0xE0 && (us[1] & 0xE0) == 0x80 {
                    // Overlong
                    return UTF8_MASK_INVALID | 1;
                }
                if lead == 0xED && (us[1] & 0xE0) == 0xA0 {
                    // Surrogate
                    return UTF8_MASK_INVALID | 1;
                }
                if lead == 0xEF && us[1] == 0xBF && (us[2] == 0xBE || us[2] == 0xBF) {
                    // U+FFFE or U+FFFF non-character - 3 bytes long
                    return UTF8_MASK_INVALID | 3;
                }
                if lead == 0xEF && us[1] == 0xB7 && ((us[2] & 0xF0) == 0x90 || (us[2] & 0xF0) == 0xA0) {
                    // U+FDD0 .. U+FDEF
                    return UTF8_MASK_INVALID | 3;
                }
                return 3;
            }
            UTF8_MASK_INVALID | 1
        }
        _ => {
            if utf8_is_trail_byte(us[2]) && utf8_is_trail_byte(us[3]) {
                if (us[1] & 0xF) == 0xF && us[2] == 0xBF && (us[3] == 0xBE || us[3] == 0xBF) {
                    // *FFFE or *FFFF non-character
                    return UTF8_MASK_INVALID | 4;
                }
                if lead == 0xF4 {
                    // Check if encoding a value beyond the last Unicode character 10FFFF
                    if us[1] > 0x8F {
                        return UTF8_MASK_INVALID | 1;
                    }
                } else if lead == 0xF0 && (us[1] & 0xF0) == 0x80 {
                    // Overlong
                    return UTF8_MASK_INVALID | 1;
                }
                return 4;
            }
            UTF8_MASK_INVALID | 1
        }
    }
}

/// `unicodeReplacementChar`.
pub const UNICODE_REPLACEMENT_CHAR: u32 = 0xFFFD;

const START_FIRST: u8 = 0xC2;
const START_LAST: u8 = 0xF4;
const SUPPLEMENTAL_PLANE_FIRST: u32 = 0x10000;

pub const fn utf8_is_first_byte(ch: u8) -> bool {
    ch >= START_FIRST && ch <= START_LAST
}

/// `UnicodeFromUTF8(const unsigned char *)`: decodes the character the lead byte
/// announces without validating it. Bytes the slice does not hold read as 0.
pub fn unicode_from_utf8(us: &[u8]) -> u32 {
    let at = |index: usize| u32::from(us.get(index).copied().unwrap_or(0));
    match utf8_bytes_of_lead(at(0) as u8) {
        1 => at(0),
        2 => ((at(0) & 0x1F) << 6) + (at(1) & 0x3F),
        3 => ((at(0) & 0x0F) << 12) + ((at(1) & 0x3F) << 6) + (at(2) & 0x3F),
        _ => ((at(0) & 0x07) << 18) + ((at(1) & 0x3F) << 12) + ((at(2) & 0x3F) << 6) + (at(3) & 0x3F),
    }
}

/// `UnicodeFromUTF8(std::string_view)`: the replacement character when the text is
/// empty or shorter than its lead byte announces.
pub fn unicode_from_utf8_view(sv: &[u8]) -> u32 {
    if let Some(&lead) = sv.first()
        && sv.len() >= utf8_bytes_of_lead(lead)
    {
        return unicode_from_utf8(sv);
    }
    UNICODE_REPLACEMENT_CHAR
}

/// `UTF16FromUTF32Character`: the UTF-16 code units of a code point and their count.
pub fn utf16_from_utf32_character(val: u32) -> ([u16; 2], usize) {
    if val < SUPPLEMENTAL_PLANE_FIRST {
        return ([val as u16, 0], 1);
    }
    let lead = (((val - SUPPLEMENTAL_PLANE_FIRST) >> 10) + 0xD800) as u16;
    let trail = ((val & 0x3FF) + 0xDC00) as u16;
    ([lead, trail], 2)
}

/// `UTF8FromUTF32Character`: the UTF-8 bytes of a code point, NUL terminated, and their
/// count without the NUL. Values beyond the Unicode range keep the original's
/// truncation of the lead byte.
pub fn utf8_from_utf32_character(uch: i32) -> ([u8; UTF8_MAX_BYTES + 1], usize) {
    let lead = |length_value: u32, value: i32| (length_value | value as u32) as u8;
    let trail = |value: i32| (0x80 | (value as u32 & 0x3F)) as u8;
    let mut putf = [0u8; UTF8_MAX_BYTES + 1];
    let k = if uch < 0x80 {
        putf[0] = lead(0, uch);
        1
    } else if uch < 0x800 {
        putf[0] = lead(0xC0, uch >> 6);
        putf[1] = trail(uch);
        2
    } else if uch < SUPPLEMENTAL_PLANE_FIRST as i32 {
        putf[0] = lead(0xE0, uch >> 12);
        putf[1] = trail(uch >> 6);
        putf[2] = trail(uch);
        3
    } else {
        putf[0] = lead(0xF0, uch >> 18);
        putf[1] = trail(uch >> 12);
        putf[2] = trail(uch >> 6);
        putf[3] = trail(uch);
        4
    };
    (putf, k)
}

/// `UTF8DrawBytes`: how many bytes to draw as one character; invalid bytes are drawn
/// one at a time.
pub fn utf8_draw_bytes(s: &[u8]) -> usize {
    let utf8_status_next = utf8_classify(s);
    if utf8_status_next & UTF8_MASK_INVALID != 0 { 1 } else { (utf8_status_next & UTF8_MASK_WIDTH) as usize }
}

/// `UTF8IsValid`: every character of the text is valid UTF-8.
pub fn utf8_is_valid(mut text: &[u8]) -> bool {
    while !text.is_empty() {
        let utf8_status = utf8_classify(text);
        if utf8_status & UTF8_MASK_INVALID != 0 {
            return false;
        }
        let len_char = (utf8_status & UTF8_MASK_WIDTH) as usize;
        text = &text[len_char..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_like_scintilla() {
        assert_eq!(utf8_classify(b"a"), 1);
        assert_eq!(utf8_classify("é".as_bytes()), 2);
        assert_eq!(utf8_classify("한".as_bytes()), 3);
        assert_eq!(utf8_classify("😀".as_bytes()), 4);
        assert_eq!(utf8_classify(&[0xC3]), UTF8_MASK_INVALID | 1);
        assert_eq!(utf8_classify(&[0xE0, 0x80, 0x80]), UTF8_MASK_INVALID | 1);
        assert_eq!(utf8_classify(&[0xED, 0xA0, 0x80]), UTF8_MASK_INVALID | 1);
        assert_eq!(utf8_classify(&[0xEF, 0xBF, 0xBE]), UTF8_MASK_INVALID | 3);
        assert_eq!(utf8_classify(&[0xEF, 0xB7, 0x90]), UTF8_MASK_INVALID | 3);
        assert_eq!(utf8_classify(&[0xF4, 0x90, 0x80, 0x80]), UTF8_MASK_INVALID | 1);
        assert_eq!(utf8_classify(&[0xF1, 0xBF, 0xBF, 0xBF]), UTF8_MASK_INVALID | 4);
        assert!(utf8_is_valid("aé한😀".as_bytes()));
        assert!(!utf8_is_valid(&[b'a', 0x80]));
        assert!(utf8_is_multibyte_line_end(0xE2, 0x80, 0xA9));
        assert!(utf8_is_multibyte_line_end(b'x', 0xC2, 0x85));
        assert!(!utf8_is_multibyte_line_end(0xE2, 0x81, 0xA8));
    }

    // The product's existing UTF-8 classifier (used by the C++ UniConversion
    // adapter) and this port must agree on every 1 to 4 byte sequence prefix.
    #[cfg(not(feature = "native-lexer-reference-tests"))]
    #[test]
    fn agrees_with_product_classifier() {
        let interesting = [0x00u8, 0x41, 0x7F, 0x80, 0x85, 0x8F, 0x90, 0x9F, 0xA0, 0xA8, 0xBE, 0xBF, 0xC0, 0xC2, 0xDF, 0xE0, 0xE2, 0xED, 0xEF, 0xF0, 0xF4, 0xF5, 0xFF];
        for &a in &interesting {
            for &b in &interesting {
                for &c in &interesting {
                    for &d in &interesting {
                        let text = [a, b, c, d];
                        for len in 1..=4 {
                            assert_eq!(utf8_classify(&text[..len]), crate::scintilla_unicode::classify(&text[..len]), "{text:02x?}");
                        }
                    }
                }
            }
        }
    }
}
