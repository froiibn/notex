// Rust port of Scintilla's CaseConvert.h and CaseConvert.cxx: Unicode case conversions.
// Does not handle locale-sensitive case conversion.
// Copyright 2013 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The conversion tables and the string conversion already exist in Rust:
// `crate::scintilla_case` holds the three tables the build generates from the original
// CaseConvert.cxx (symmetric ranges, symmetric singletons and complex conversions, in
// the original's precedence) and the string conversion that walks UTF-8 as the
// original `CaseConverter::CaseConvertString` does. That code serves the product today
// and is compared with the original by `scintilla_case_matches_original`. This module
// gives it the API of CaseConvert.h for the Rust editor.
//
// Difference: with a zero sized output buffer the original writes one byte past it
// before reporting that it is too small; here nothing is written.

use crate::scintilla_case;

/// `CaseConversion`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaseConversion {
    Fold = 0,
    Upper = 1,
    Lower = 2,
}

impl CaseConversion {
    fn table(self) -> &'static [(u32, &'static std::ffi::CStr)] {
        match self {
            Self::Fold => scintilla_case::FOLD,
            Self::Upper => scintilla_case::UPPER,
            Self::Lower => scintilla_case::LOWER,
        }
    }
}

/// When performing `case_convert_string`, the converted value may be up to 3 times
/// longer than the input. Ligatures are often decomposed into multiple characters and
/// long cases include: ΐ "\xce\x90" folds to ΐ "\xce\xb9\xcc\x88\xcc\x81".
pub const MAX_EXPANSION_CASE_CONVERSION: usize = 3;

/// `ICaseConverter`: converts mixed case text into `converted` and returns the
/// converted length, or 0 if there is not enough space.
pub trait ICaseConverter {
    fn case_convert_string(&self, converted: &mut [u8], mixed: &[u8]) -> usize;
}

/// The converter for one conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaseConverter {
    conversion: CaseConversion,
}

impl CaseConverter {
    /// The UTF-8 conversion of one character, `None` when it has none.
    pub fn find(&self, character: i32) -> Option<&'static [u8]> {
        // A negative character is not in the table, as in the original's search.
        u32::try_from(character).ok().and_then(|value| scintilla_case::find(self.conversion.table(), value)).map(|value| value.to_bytes())
    }
}

impl ICaseConverter for CaseConverter {
    fn case_convert_string(&self, converted: &mut [u8], mixed: &[u8]) -> usize {
        scintilla_case::convert_string(converted, mixed, self.conversion as i32)
    }
}

static CONVERTERS: [CaseConverter; 3] = [
    CaseConverter { conversion: CaseConversion::Fold },
    CaseConverter { conversion: CaseConversion::Upper },
    CaseConverter { conversion: CaseConversion::Lower },
];

/// `ConverterFor`: the shared converter for a conversion.
pub fn converter_for(conversion: CaseConversion) -> &'static CaseConverter {
    &CONVERTERS[conversion as usize]
}

/// `CaseConvert`: the UTF-8 conversion of a character, `None` when there is no
/// conversion (the original returns a null pointer).
pub fn case_convert(character: i32, conversion: CaseConversion) -> Option<&'static [u8]> {
    converter_for(conversion).find(character)
}

/// Converts a mixed case string using a particular conversion. Result may be a
/// different length to input and the length is the return value. If there is not
/// enough space then 0 is returned; as in the original that includes a result that
/// exactly fills `converted`.
pub fn case_convert_string(converted: &mut [u8], mixed: &[u8], conversion: CaseConversion) -> usize {
    converter_for(conversion).case_convert_string(converted, mixed)
}

/// Converts a mixed case string using a particular conversion into a buffer three
/// times its length. As in the original, a text whose conversion is exactly three
/// times as long (for example "ΐ" folded or upper cased) does not fit and gives an
/// empty result.
pub fn case_convert_string_owned(s: &[u8], conversion: CaseConversion) -> Vec<u8> {
    let mut ret_mapped = vec![0; s.len() * MAX_EXPANSION_CASE_CONVERSION];
    let len_mapped = case_convert_string(&mut ret_mapped, s, conversion);
    ret_mapped.truncate(len_mapped);
    ret_mapped
}
