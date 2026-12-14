// Rust port of Scintilla's UniqueString.h and UniqueString.cxx: a set of strings that
// always hands out the same shared string for equal text, used to avoid holding many
// copies of font names.
// Copyright 2017 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The original stores NUL terminated copies and returns their addresses; a string here
// is a shared byte slice without the NUL, so two names from one set are the same
// string exactly when they are the same `Arc`.

use std::sync::Arc;

/// A saved string (`UniqueString`).
pub type UniqueString = Arc<[u8]>;

/// `IsNullOrEmpty`.
pub fn is_null_or_empty(text: Option<&[u8]>) -> bool {
    text.is_none_or(<[u8]>::is_empty)
}

/// `UniqueStringCopy`.
pub fn unique_string_copy(text: Option<&[u8]>) -> Option<UniqueString> {
    text.map(Arc::from)
}

/// A set of strings that always returns the same string for each text.
#[derive(Debug, Default)]
pub struct UniqueStringSet {
    strings: Vec<UniqueString>,
}

impl UniqueStringSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.strings.clear();
    }

    /// The saved copy of `text`, saving it first if it is new. The original reads its
    /// argument as a C string, so the text ends at a NUL.
    pub fn save(&mut self, text: Option<&[u8]>) -> Option<UniqueString> {
        let text = text?;
        let text = text.iter().position(|&byte| byte == 0).map_or(text, |nul| &text[..nul]);
        if let Some(existing) = self.strings.iter().find(|us| us.as_ref() == text) {
            return Some(existing.clone());
        }
        let saved: UniqueString = Arc::from(text);
        self.strings.push(saved.clone());
        Some(saved)
    }

    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }
}
