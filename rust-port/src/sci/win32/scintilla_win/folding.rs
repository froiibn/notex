//! Case folding for searches in documents that are not Unicode: `CaseFolderForEncoding`
//! and `CaseFolderDBCS`.

use super::encoding::{multi_byte_from_wide_char, utf16_from_utf8, wide_char_from_multi_byte, UTF8};
use super::ScintillaWin;
use crate::sci::case_convert::{case_convert, CaseConversion};
use crate::sci::case_folder::{CaseFolder, CaseFolderTable, CaseFolderUnicode};
use crate::sci::dbcs::{dbcs_create_fold_map, dbcs_get_fold_map, dbcs_index, dbcs_is_lead_byte, dbcs_is_trail_byte, DbcsPair, FoldMap};
use std::sync::Arc;

const SAFE_FOLDING_SIZE: usize = 20;
const HIGH_BYTE_FIRST: u8 = 0x80;
const HIGH_BYTE_LAST: u8 = 0xFF;
const MIN_TRAIL_BYTE: u8 = 0x30;

/// The case folded form of a character in a code page, when it has one. The result is
/// what `room` bytes hold.
fn fold_in_code_page(code_page: u32, unit: u16, folded_units: impl Fn(usize) -> bool) -> Option<Vec<u8>> {
    let folded_utf8 = case_convert(i32::from(unit), CaseConversion::Fold)?;
    let mut folded = [0u16; SAFE_FOLDING_SIZE];
    let units = utf16_from_utf8(folded_utf8, &mut folded).ok()?;
    if !folded_units(units) {
        return None;
    }
    let mut back = [0u8; SAFE_FOLDING_SIZE];
    let length = multi_byte_from_wide_char(code_page, &folded[..units], &mut back);
    Some(back[..length].to_vec())
}

/// `CreateFoldMap`: creates a fold map by calling platform functions so will differ between
/// platforms.
fn create_fold_map(code_page: i32, folding_map: &mut FoldMap) {
    for ch1 in (HIGH_BYTE_FIRST..=HIGH_BYTE_LAST).rev().filter(|&ch1| dbcs_is_lead_byte(code_page, ch1)) {
        for ch2 in (MIN_TRAIL_BYTE..=HIGH_BYTE_LAST).rev() {
            let pair = DbcsPair { chars: [ch1, ch2] };
            let entry = &mut folding_map[usize::from(dbcs_index(ch1, ch2))];
            *entry = pair;
            if !dbcs_is_trail_byte(code_page, ch2) {
                continue;
            }
            // DBCS pair must produce a single Unicode BMP code point
            let mut code_point = [0u16; 2];
            if wide_char_from_multi_byte(code_page as u32, &pair.chars, &mut []) != 1
                || wide_char_from_multi_byte(code_page as u32, &pair.chars, &mut code_point[..1]) != 1
                || code_point[0] == 0
            {
                continue;
            }
            // Could create a DBCS -> Unicode conversion map here
            if let Some(back) = fold_in_code_page(code_page as u32, code_point[0], |_| true)
                && let [back1, back2] = back[..]
            {
                // Only allow cases where input length and folded length are both 2
                *entry = DbcsPair { chars: [back1, back2] };
            }
        }
    }
}

/// `CaseFolderDBCS`.
struct CaseFolderDbcs {
    table: CaseFolderTable,
    folding_map: Arc<FoldMap>,
    code_page: i32,
}

impl CaseFolderDbcs {
    fn new(code_page: i32) -> Self {
        let folding_map = dbcs_get_fold_map(code_page).unwrap_or_else(|| dbcs_create_fold_map(code_page, |map| create_fold_map(code_page, map)));
        Self { table: CaseFolderTable::new(), folding_map, code_page }
    }
}

impl CaseFolder for CaseFolderDbcs {
    /// Outputs the same length as input as each character is as long as its folded form.
    fn fold(&self, folded: &mut [u8], mixed: &[u8]) -> usize {
        if mixed.len() > folded.len() {
            return 0;
        }
        let mut i = 0;
        while i < mixed.len() {
            let ch = mixed[i];
            if let Some(&ch2) = mixed.get(i + 1)
                && dbcs_is_lead_byte(self.code_page, ch)
            {
                folded[i..i + 2].copy_from_slice(&self.folding_map[usize::from(dbcs_index(ch, ch2))].chars);
                i += 2;
            } else {
                folded[i] = self.table.translation(ch);
                i += 1;
            }
        }
        mixed.len()
    }
}

/// The table for a single byte encoding.
fn single_byte_folder(code_page: u32) -> CaseFolderTable {
    let mut table = CaseFolderTable::new();
    for ch in HIGH_BYTE_FIRST..=HIGH_BYTE_LAST {
        let mut wide = [0u16; SAFE_FOLDING_SIZE];
        if wide_char_from_multi_byte(code_page, &[ch], &mut wide) == 1
            && let Some(lowered) = fold_in_code_page(code_page, wide[0], |units| units == 1)
            && let [lowered] = lowered[..]
            && lowered != ch
        {
            table.set_translation(ch, lowered);
        }
    }
    table
}

impl ScintillaWin {
    /// The override of `CaseFolderForEncoding`.
    pub(super) fn case_folder(&self) -> Box<dyn CaseFolder> {
        let cp_dest = self.code_page_of_document();
        if cp_dest == UTF8 {
            Box::new(CaseFolderUnicode::new())
        } else if self.base.doc().dbcs_code_page != 0 {
            Box::new(CaseFolderDbcs::new(cp_dest as i32))
        } else {
            Box::new(single_byte_folder(cp_dest))
        }
    }
}
