// Byte-oriented Scintilla character classes and ASCII folding.
// Copyright 1998-2013 by Neil Hodgson. See ../../scintilla/License.txt.


const SPACE: u8 = 0;
const NEWLINE: u8 = 1;
const WORD: u8 = 2;
const PUNCTUATION: u8 = 3;

pub(crate) const fn default_byte_class(ch: u8, include_word: bool) -> u8 {
    match ch {
        b'\r' | b'\n' => NEWLINE,
        0..=b' ' | 0x7f => SPACE,
        b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'_' | 0x80..=0xff if include_word => WORD,
        _ => PUNCTUATION,
    }
}
