// Rust port of Scintilla's CharClassify.h/.cxx: character classes used by the document
// and regular expression search.
// Copyright 2006-2009 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

#![allow(dead_code, reason = "stage 3 document layer is not wired into the product yet")]

/// Class of a byte; the discriminants match Scintilla's `CharacterClass`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum CharacterClass {
    Space = 0,
    NewLine = 1,
    Word = 2,
    Punctuation = 3,
}

impl CharacterClass {
    /// The class with Scintilla's numeric value (`SC_CHARCLASS_*`).
    pub(crate) fn from_value(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Space),
            1 => Some(Self::NewLine),
            2 => Some(Self::Word),
            3 => Some(Self::Punctuation),
            _ => None,
        }
    }
}

const MAX_CHAR: usize = 256;

/// Class of every byte value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CharClassify {
    char_class: [CharacterClass; MAX_CHAR],
}

impl Default for CharClassify {
    fn default() -> Self {
        Self::new()
    }
}

impl CharClassify {
    pub(crate) fn new() -> Self {
        let mut classify = Self { char_class: [CharacterClass::Space; MAX_CHAR] };
        classify.set_default_char_classes(true);
        classify
    }

    /// Restores the default classes. Without `include_word_class` the bytes that would
    /// be word characters are punctuation.
    pub(crate) fn set_default_char_classes(&mut self, include_word_class: bool) {
        for (ch, class) in self.char_class.iter_mut().enumerate() {
            let byte = ch as u8;
            *class = if byte == b'\r' || byte == b'\n' {
                CharacterClass::NewLine
            } else if byte < 0x20 || byte == 0x7F || byte == b' ' {
                CharacterClass::Space
            } else if include_word_class && (byte >= 0x80 || byte.is_ascii_alphanumeric() || byte == b'_') {
                CharacterClass::Word
            } else {
                CharacterClass::Punctuation
            };
        }
    }

    /// Gives each byte of `chars` up to the first NUL the new class.
    pub(crate) fn set_char_classes(&mut self, chars: &[u8], new_char_class: CharacterClass) {
        for &ch in chars.iter().take_while(|&&ch| ch != 0) {
            self.char_class[usize::from(ch)] = new_char_class;
        }
    }

    /// The bytes of a class, from the highest value down as the original lists them.
    pub(crate) fn chars_of_class(&self, character_class: CharacterClass) -> Vec<u8> {
        (0..MAX_CHAR).rev().filter(|&ch| self.char_class[ch] == character_class).map(|ch| ch as u8).collect()
    }

    pub(crate) fn count_of_class(&self, character_class: CharacterClass) -> usize {
        self.char_class.iter().filter(|&&class| class == character_class).count()
    }

    pub(crate) fn class(&self, ch: u8) -> CharacterClass {
        self.char_class[usize::from(ch)]
    }

    pub(crate) fn is_word(&self, ch: u8) -> bool {
        self.class(ch) == CharacterClass::Word
    }
}
