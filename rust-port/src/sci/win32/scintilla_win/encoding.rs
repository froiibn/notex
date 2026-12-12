//! Conversions between the document's encoding and UTF-16: what `StringEncode` and its
//! neighbours do, the messages that give the document's text as UTF-16, and upper and
//! lower case.

use std::ffi::c_char;
use std::ptr;

use windows_sys::Win32::Globalization::{
    LCMapStringW, MultiByteToWideChar, WideCharToMultiByte, LCMAP_LINGUISTIC_CASING, LCMAP_LOWERCASE, LCMAP_UPPERCASE, LOCALE_SYSTEM_DEFAULT,
};

use super::ScintillaWin;
use crate::scintilla_unicode::{notex_scintilla_utf16_from_utf8, notex_scintilla_utf16_length, notex_scintilla_utf8_from_utf16, notex_scintilla_utf8_length};
use crate::sci::case_convert::{case_convert_string_owned, CaseConversion};
use crate::sci::document::{DocumentError, Status, CP_UTF8};
use crate::sci::editor::{CaseMapping, EditorResult};
use crate::sci::view_style::STYLE_DEFAULT;
use crate::sci::win32::text::code_page_from_char_set;
use crate::sci::Position;

/// `CpUtf8` as a code page of Windows.
pub(super) const UTF8: u32 = CP_UTF8 as u32;

/// `MultiByteFromWideChar`: into a buffer, or only the length needed for an empty one.
pub(super) fn multi_byte_from_wide_char(code_page: u32, wide: &[u16], buffer: &mut [u8]) -> usize {
    let length = unsafe {
        WideCharToMultiByte(
            code_page,
            0,
            wide.as_ptr(),
            wide.len() as i32,
            if buffer.is_empty() { ptr::null_mut() } else { buffer.as_mut_ptr() },
            buffer.len() as i32,
            ptr::null(),
            ptr::null_mut(),
        )
    };
    usize::try_from(length).unwrap_or(0)
}

/// `WideCharFromMultiByte`: into a buffer, or only the length needed for an empty one.
pub(super) fn wide_char_from_multi_byte(code_page: u32, text: &[u8], buffer: &mut [u16]) -> usize {
    let length = unsafe {
        MultiByteToWideChar(
            code_page,
            0,
            text.as_ptr(),
            text.len() as i32,
            if buffer.is_empty() { ptr::null_mut() } else { buffer.as_mut_ptr() },
            buffer.len() as i32,
        )
    };
    usize::try_from(length).unwrap_or(0)
}

/// `StringEncode`.
pub(super) fn string_encode(wide: &[u16], code_page: u32) -> Vec<u8> {
    if wide.is_empty() {
        return Vec::new();
    }
    let mut text = vec![0; multi_byte_from_wide_char(code_page, wide, &mut [])];
    if !text.is_empty() {
        multi_byte_from_wide_char(code_page, wide, &mut text);
    }
    text
}

/// `StringDecode`.
pub(super) fn string_decode(text: &[u8], code_page: u32) -> Vec<u16> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut wide = vec![0; wide_char_from_multi_byte(code_page, text, &mut [])];
    if !wide.is_empty() {
        wide_char_from_multi_byte(code_page, text, &mut wide);
    }
    wide
}

/// `StringMapCase`.
fn string_map_case(wide: &[u16], map_flags: u32) -> Vec<u16> {
    let map = |buffer: &mut [u16]| {
        let destination = if buffer.is_empty() { ptr::null_mut() } else { buffer.as_mut_ptr() };
        unsafe { LCMapStringW(LOCALE_SYSTEM_DEFAULT, map_flags, wide.as_ptr(), wide.len() as i32, destination, buffer.len() as i32) }
    };
    let mut converted = vec![0; usize::try_from(map(&mut [])).unwrap_or(0)];
    if !converted.is_empty() {
        map(&mut converted);
    }
    converted
}

/// `UTF16Length`.
pub(super) fn utf16_length(text: &[u8]) -> usize {
    unsafe { notex_scintilla_utf16_length(text.as_ptr(), text.len()) }
}

/// `UTF16FromUTF8`: the units written. The error is the exception the original throws when
/// the buffer is too small, after filling it as far as it goes.
pub(super) fn utf16_from_utf8(text: &[u8], buffer: &mut [u16]) -> EditorResult<usize> {
    let written = unsafe { notex_scintilla_utf16_from_utf8(text.as_ptr(), text.len(), buffer.as_mut_ptr(), buffer.len()) };
    if written > buffer.len() { Err(DocumentError::Failure(Status::FAILURE)) } else { Ok(written) }
}

/// `UTF8Length` and `UTF8FromUTF16`, which stop at a NUL.
pub(super) fn utf8_from_utf16(wide: &[u16]) -> Vec<u8> {
    unsafe {
        let mut text = vec![0; notex_scintilla_utf8_length(wide.as_ptr(), wide.len())];
        notex_scintilla_utf8_from_utf16(wide.as_ptr(), wide.len(), text.as_mut_ptr(), text.len());
        text
    }
}

/// `UTF16CharLength`: the units of the character that starts with `unit`.
pub(super) const fn utf16_char_length(unit: u16) -> usize {
    if matches!(unit, 0xD800..=0xDBFF) { 2 } else { 1 }
}

/// Each character of a UTF-16 text as units. One that is cut off at the end is shorter.
pub(super) fn utf16_characters(mut wide: &[u16]) -> impl Iterator<Item = &[u16]> {
    std::iter::from_fn(move || {
        let width = utf16_char_length(*wide.first()?).min(wide.len());
        let (character, rest) = wide.split_at(width);
        wide = rest;
        Some(character)
    })
}

/// The text of an application up to its NUL. Null is empty.
///
/// # Safety
/// `text` is null or ends at a NUL.
unsafe fn c_text<'a>(text: *const c_char) -> &'a [u8] {
    unsafe { crate::sci::editor::params::c_text(text) }
}

impl ScintillaWin {
    pub(super) fn is_unicode_mode(&self) -> bool {
        self.base.doc().dbcs_code_page == CP_UTF8
    }

    /// `CodePageOfDocument`.
    pub(super) fn code_page_of_document(&self) -> u32 {
        let character_set = self.base.vs().styles[STYLE_DEFAULT].spec.character_set;
        code_page_from_char_set(character_set, self.base.doc().dbcs_code_page as u32)
    }

    /// `TargetAsUTF8`: the target converted to UTF-8. Returns its length in bytes. In a
    /// Unicode document there is no NUL after it.
    ///
    /// # Safety
    /// `text` is null or has room for the target and, unless the document is Unicode, a NUL.
    pub(super) unsafe fn target_as_utf8(&self, text: *mut u8) -> Position {
        let target = self.base.target_range.get();
        if self.is_unicode_mode() {
            if !text.is_null() && target.length() > 0 {
                // A target outside the document, whose end was deleted, writes nothing.
                // SAFETY: the caller's promise.
                let room = unsafe { std::slice::from_raw_parts_mut(text, target.length() as usize) };
                self.base.doc().get_char_range(room, target.start.position());
            }
            return target.length();
        }
        // Need to convert
        let s = self.base.range_text(target.start.position(), target.end.position());
        let utf8 = string_encode(&string_decode(&s, self.code_page_of_document()), UTF8);
        // SAFETY: the caller's promise.
        unsafe { write_text(text, &utf8) };
        utf8.len() as Position
    }

    /// `EncodedFromUTF8`: translates UTF-8 text into the document's encoding. Returns the
    /// length of the result in bytes. In a Unicode document there is no NUL after it.
    ///
    /// # Safety
    /// `utf8` is null, has as many bytes as `SetLengthForEncode` said, or else ends at a
    /// NUL. `encoded` is null or has room for the result and, unless the document is
    /// Unicode, a NUL.
    pub(super) unsafe fn encoded_from_utf8_message(&self, utf8: *const c_char, encoded: *mut u8) -> Position {
        let utf8 = match usize::try_from(self.base.length_for_encode()) {
            Ok(length) if !utf8.is_null() => unsafe { std::slice::from_raw_parts(utf8.cast(), length) },
            _ => unsafe { c_text(utf8) },
        };
        if self.is_unicode_mode() {
            if !encoded.is_null() {
                // SAFETY: the caller's promise.
                unsafe { ptr::copy_nonoverlapping(utf8.as_ptr(), encoded, utf8.len()) };
            }
            return utf8.len() as Position;
        }
        // Need to convert
        let text = string_encode(&string_decode(utf8, UTF8), self.code_page_of_document());
        // SAFETY: the caller's promise.
        unsafe { write_text(encoded, &text) };
        text.len() as Position
    }

    /// `EncodeWString`.
    pub(super) fn encode_wide(&self, wide: &[u16]) -> Vec<u8> {
        if self.is_unicode_mode() {
            return utf8_from_utf16(wide);
        }
        // Not in Unicode mode so convert from Unicode to current Scintilla code page
        string_encode(wide, self.code_page_of_document())
    }

    /// The bytes of a line with its line end.
    fn line_bytes(&self, line: crate::sci::Line) -> Vec<u8> {
        let doc = self.base.doc();
        let start = doc.line_start(line);
        let mut bytes = vec![0; usize::try_from(doc.line_start(line + 1) - start).unwrap_or(0)];
        doc.get_char_range(&mut bytes, start);
        bytes
    }

    /// `GetTextLength`: WM_GETTEXTLENGTH.
    pub(super) fn get_text_length(&self) -> isize {
        let doc = self.base.doc();
        if doc.dbcs_code_page == 0 || doc.dbcs_code_page == CP_UTF8 {
            return doc.count_utf16(0, doc.length());
        }
        // Count the number of UTF-16 code units line by line
        let cp_src = self.code_page_of_document();
        (0..doc.lines_total()).map(|line| wide_char_from_multi_byte(cp_src, &self.line_bytes(line), &mut []) as isize).sum()
    }

    /// `GetText`: WM_GETTEXT.
    ///
    /// # Safety
    /// `l_param` is null or has room for `w_param` units.
    pub(super) unsafe fn get_text(&self, w_param: usize, l_param: isize) -> EditorResult<isize> {
        if l_param == 0 {
            return Ok(self.get_text_length());
        }
        if w_param == 0 {
            return Ok(0);
        }
        let text = self.text_in_utf16(w_param - 1);
        if text.is_err() {
            // The length asked for ends within a surrogate pair. The original has then
            // written the text up to there without a NUL.
            // SAFETY: the caller's promise.
            unsafe { (l_param as *mut u16).write_unaligned(0) };
        }
        let mut text = text?;
        let length = text.len();
        text.push(0);
        // SAFETY: the caller's promise; there are no more units than asked for.
        unsafe { ptr::copy_nonoverlapping(text.as_ptr(), l_param as *mut u16, text.len()) };
        Ok(length as isize)
    }

    /// As many units from the start of the document as there are, up to `length_wanted`.
    fn text_in_utf16(&self, length_wanted: usize) -> EditorResult<Vec<u16>> {
        let doc = self.base.doc();
        // No document has more units than bytes
        let length_wanted = length_wanted.min(usize::try_from(doc.length()).unwrap_or(0));
        if length_wanted == 0 {
            return Ok(Vec::new());
        }
        if self.is_unicode_mode() {
            let mut size_requested_range = doc.get_relative_position_utf16(0, length_wanted as Position);
            if size_requested_range < 0 {
                // Requested more text than there is in the document.
                size_requested_range = doc.length();
            }
            let mut doc_bytes = vec![0; size_requested_range as usize];
            doc.get_char_range(&mut doc_bytes, 0);
            let mut text = vec![0; length_wanted];
            let length = utf16_from_utf8(&doc_bytes, &mut text)?;
            text.truncate(length);
            return Ok(text);
        }
        // Not Unicode mode
        // Convert to Unicode using the current Scintilla code page
        // Retrieve as UTF-16 line by line
        let cp_src = self.code_page_of_document();
        let mut text = Vec::new();
        for line in 0..doc.lines_total() {
            if text.len() >= length_wanted {
                break;
            }
            text.extend(string_decode(&self.line_bytes(line), cp_src));
        }
        text.truncate(length_wanted);
        Ok(text)
    }

    /// The override of `UTF8FromEncoded`.
    pub(super) fn utf8_from_document(&self, encoded: &[u8]) -> Vec<u8> {
        if self.is_unicode_mode() {
            return encoded.to_vec();
        }
        // Pivot through wide string
        string_encode(&string_decode(encoded, self.code_page_of_document()), UTF8)
    }

    /// The override of `EncodedFromUTF8`.
    pub(super) fn document_from_utf8(&self, utf8: &[u8]) -> Vec<u8> {
        if self.is_unicode_mode() {
            return utf8.to_vec();
        }
        // Pivot through wide string
        string_encode(&string_decode(utf8, UTF8), self.code_page_of_document())
    }

    /// The override of `CaseMapString`.
    pub(super) fn map_case(&self, s: &[u8], case_mapping: CaseMapping) -> Vec<u8> {
        if s.is_empty() || case_mapping == CaseMapping::Same {
            return s.to_vec();
        }
        let upper = case_mapping == CaseMapping::Upper;

        let cp_doc = self.code_page_of_document();
        if cp_doc == UTF8 {
            return case_convert_string_owned(s, if upper { CaseConversion::Upper } else { CaseConversion::Lower });
        }

        // Change text to UTF-16, change case, and change back to document encoding
        let map_flags = LCMAP_LINGUISTIC_CASING | if upper { LCMAP_UPPERCASE } else { LCMAP_LOWERCASE };
        string_encode(&string_map_case(&string_decode(s, cp_doc), map_flags), cp_doc)
    }
}

/// Writes text and a NUL where an application wants it.
///
/// # Safety
/// `destination` is null or has room for both.
unsafe fn write_text(destination: *mut u8, text: &[u8]) {
    if !destination.is_null() {
        unsafe {
            ptr::copy_nonoverlapping(text.as_ptr(), destination, text.len());
            destination.add(text.len()).write(0);
        }
    }
}
