// Rust port of Scintilla's CaseFolder.h/.cxx: case folding for case-insensitive search.
// Copyright 1998-2013 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The Unicode folder uses the existing Rust port of CaseConvert's string conversion
// (`crate::scintilla_case::convert_string`), which is already compared with the original.

#![allow(dead_code, reason = "stage 3 document layer is not wired into the product yet")]

/// Conversion number of `CaseConversion::fold`.
const CASE_CONVERSION_FOLD: i32 = 0;

/// Folds text so that matching folded texts compare equal byte by byte.
pub(crate) trait CaseFolder {
    /// Writes the folded form of `mixed` to `folded` and returns its length, or 0 when
    /// `folded` is too small.
    fn fold(&self, folded: &mut [u8], mixed: &[u8]) -> usize;
}

/// Byte-to-byte folding table, standard ASCII lowering by default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CaseFolderTable {
    mapping: [u8; 256],
}

impl Default for CaseFolderTable {
    fn default() -> Self {
        Self::new()
    }
}

impl CaseFolderTable {
    pub(crate) fn new() -> Self {
        let mut table = Self { mapping: [0; 256] };
        table.standard_ascii();
        table
    }

    pub(crate) fn set_translation(&mut self, ch: u8, translation: u8) {
        self.mapping[usize::from(ch)] = translation;
    }

    pub(crate) fn standard_ascii(&mut self) {
        for (ch, mapped) in self.mapping.iter_mut().enumerate() {
            *mapped = (ch as u8).to_ascii_lowercase();
        }
    }

    pub(crate) fn translation(&self, ch: u8) -> u8 {
        self.mapping[usize::from(ch)]
    }
}

impl CaseFolder for CaseFolderTable {
    fn fold(&self, folded: &mut [u8], mixed: &[u8]) -> usize {
        if mixed.len() > folded.len() {
            return 0;
        }
        for (target, &ch) in folded.iter_mut().zip(mixed) {
            *target = self.mapping[usize::from(ch)];
        }
        mixed.len()
    }
}

/// UTF-8 folding: single bytes go through the table, longer text through Unicode case
/// folding.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CaseFolderUnicode {
    table: CaseFolderTable,
}

impl CaseFolderUnicode {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn set_translation(&mut self, ch: u8, translation: u8) {
        self.table.set_translation(ch, translation);
    }

    pub(crate) fn standard_ascii(&mut self) {
        self.table.standard_ascii();
    }
}

impl CaseFolder for CaseFolderUnicode {
    fn fold(&self, folded: &mut [u8], mixed: &[u8]) -> usize {
        if let ([ch], [target, ..]) = (mixed, &mut *folded) {
            *target = self.table.translation(*ch);
            return 1;
        }
        crate::scintilla_case::convert_string(folded, mixed, CASE_CONVERSION_FOLD)
    }
}
