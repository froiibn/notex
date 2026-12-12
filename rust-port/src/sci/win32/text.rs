//! Code pages and conversion to UTF-16: `CodePageFromCharSet` and `TextWide` of
//! PlatWin.h.

use windows_sys::Win32::Globalization::MultiByteToWideChar;

use super::super::document::CP_UTF8;
use super::super::scintilla_types::CharacterSet;
use crate::scintilla_unicode::notex_scintilla_utf16_from_utf8;
use crate::scintilla_windows_input_tables::notex_windows_code_page;

/// `codePageWindowsLatin`.
pub const CODE_PAGE_WINDOWS_LATIN: u32 = 1252;

/// `CodePageFromCharSet`: the code page of text in a character set, unless the document
/// is UTF-8.
pub fn code_page_from_char_set(character_set: CharacterSet, document_code_page: u32) -> u32 {
    notex_windows_code_page(character_set.0, document_code_page)
}

/// `TextWide`: text for the wide functions of Windows. Text that is not valid in its code
/// page becomes what the system makes of it.
pub fn text_wide(text: &[u8], code_page: i32) -> Vec<u16> {
    let mut buffer = vec![0u16; text.len()];
    let length = if code_page == CP_UTF8 {
        // Never more units than bytes, so the buffer is always long enough.
        unsafe { notex_scintilla_utf16_from_utf8(text.as_ptr(), text.len(), buffer.as_mut_ptr(), buffer.len()) }
    } else if text.is_empty() {
        0
    } else {
        // Support Asian string display in 9x English
        let length = i32::try_from(text.len()).unwrap_or(i32::MAX);
        let written = unsafe { MultiByteToWideChar(code_page as u32, 0, text.as_ptr(), length, buffer.as_mut_ptr(), length) };
        usize::try_from(written).unwrap_or(0)
    };
    buffer.truncate(length);
    buffer
}
