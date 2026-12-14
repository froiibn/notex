// Rust port of the searching of Scintilla's Document.cxx: plain and case-folded search.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Regular expressions: `RegexSearchBase` is the seam the original has for
// `SCI_OWNREGEX`, and `Document::set_regex_search` installs an engine in it. The product
// searches with the Rust engine in `boost_regex_engine`, which `native_regex_controller`
// drives through `RustRegexSearch` in `regex.rs`. The engines that the original has
// without `SCI_OWNREGEX` (RESearch and `std::regex`) are not ported.

use super::{find_option, Document, DocumentError};
use crate::sci::case_folder::{CaseFolder, CaseFolderTable, CaseFolderUnicode};
use crate::sci::cell_buffer::SplitView;
use crate::sci::character_type::make_lower_case;
use crate::sci::uni_conversion::{utf8_bytes_of_lead, utf8_classify, utf8_is_ascii, utf8_is_trail_byte, UTF8_MASK_WIDTH, UTF8_MAX_BYTES};
use crate::sci::Position;

/// Interface for regular expression searching.
pub trait RegexSearchBase {
    #[allow(clippy::too_many_arguments, reason = "mirrors RegexSearchBase::FindText")]
    fn find_text(
        &mut self,
        doc: &Document,
        min_pos: Position,
        max_pos: Position,
        s: &[u8],
        case_sensitive: bool,
        word: bool,
        word_start: bool,
        flags: i32,
        length: &mut Position,
    ) -> Result<Position, DocumentError>;

    /// The text with the substitutions; valid until the next call. `length` is the length
    /// of `text` and becomes that of the result.
    fn substitute_by_position(&mut self, doc: &Document, text: &[u8], length: &mut Position) -> Result<&[u8], DocumentError>;
}

/// A byte of a C string the original reads: NUL past the end of the slice.
fn c_at(s: &[u8], index: Position) -> u8 {
    usize::try_from(index).ok().and_then(|index| s.get(index)).copied().unwrap_or(0)
}

/// `SplitView::CharAt` for a signed position: 0 outside the text.
fn view_at(view: &SplitView, position: Position) -> u8 {
    usize::try_from(position).map_or(0, |position| view.char_at(position))
}

/// Equivalent of memchr over the split view: the position of `ch` in
/// `start..start + length`, or -1.
fn split_find_char(view: &SplitView, start: Position, length: Position, ch: u8) -> Position {
    let (Ok(start), Ok(length)) = (usize::try_from(start), usize::try_from(length)) else {
        return -1;
    };
    let length1 = view.segment1.len();
    let mut range1_length = 0;
    let mut start = start;
    if start < length1 {
        range1_length = length.min(length1 - start);
        if let Some(found) = view.segment1[start..start + range1_length].iter().position(|&b| b == ch) {
            return (start + found) as Position;
        }
        start += range1_length;
    }
    let remaining = length - range1_length;
    if remaining == 0 {
        // The range may end before the second segment starts.
        return -1;
    }
    let offset = start - length1;
    let end = (offset + remaining).min(view.segment2.len());
    if offset < end
        && let Some(found) = view.segment2[offset..end].iter().position(|&b| b == ch)
    {
        return (start + found) as Position;
    }
    -1
}

/// Equivalent of memcmp over the split view.
fn split_match(view: &SplitView, start: Position, text: &[u8]) -> bool {
    text.iter().enumerate().all(|(i, &ch)| view_at(view, i as Position + start) == ch)
}

impl Document {
    /// Find text in document, supporting both forward and backward searches (pass
    /// `min_pos > max_pos` to search backwards). `search` holds at least `*length`
    /// bytes; on a case-folded match `*length` becomes the matched length.
    ///
    /// The original requires a case folder for case-insensitive searches. Without one
    /// this uses the default folder for the encoding (Unicode folding for UTF-8, ASCII
    /// lowering otherwise).
    pub fn find_text(&mut self, min_pos: Position, max_pos: Position, search: &[u8], flags: i32, length: &mut Position) -> Result<Position, DocumentError> {
        if *length <= 0 {
            return Ok(min_pos);
        }
        let case_sensitive = flags & find_option::MATCH_CASE != 0;
        let word = flags & find_option::WHOLE_WORD != 0;
        let word_start = flags & find_option::WORD_START != 0;
        let reg_exp = flags & find_option::REG_EXP != 0;
        if reg_exp {
            let mut regex = self.regex.take().unwrap_or_else(create_regex_search);
            let result = regex.find_text(self, min_pos, max_pos, search, case_sensitive, word, word_start, flags, length);
            self.regex = Some(regex);
            return result;
        }
        Ok(self.find_text_plain(min_pos, max_pos, search, case_sensitive, word, word_start, length))
    }

    #[allow(clippy::too_many_arguments, reason = "the four search loops of FindText")]
    fn find_text_plain(&self, min_pos: Position, max_pos: Position, search: &[u8], case_sensitive: bool, word: bool, word_start: bool, length: &mut Position) -> Position {
        let forward = min_pos <= max_pos;
        let increment: i32 = if forward { 1 } else { -1 };

        // Range endpoints should not be inside DBCS characters, but just in case, move them.
        let start_pos = self.move_position_outside_char(min_pos, increment as Position, false);
        let end_pos = self.move_position_outside_char(max_pos, increment as Position, false);

        // Compute actual search ranges needed
        let length_find = *length;

        let limit_pos = start_pos.max(end_pos);
        let mut pos = start_pos;
        if !forward {
            // Back all of a character
            pos = self.next_position(pos, increment);
        }
        let cb_view = self.cb.all_view();
        let default_folder: Box<dyn CaseFolder>;
        let pcf: &dyn CaseFolder = match &self.pcf {
            Some(pcf) => pcf.as_ref(),
            None => {
                default_folder = if self.dbcs_code_page == super::CP_UTF8 { Box::new(CaseFolderUnicode::new()) } else { Box::new(CaseFolderTable::new()) };
                default_folder.as_ref()
            }
        };
        let search_bytes = |count: Position| -> Vec<u8> { (0..count).map(|i| c_at(search, i)).collect() };
        if case_sensitive {
            let end_search = if start_pos <= end_pos { end_pos - length_find + 1 } else { end_pos };
            let char_start_search = c_at(search, 0);
            if forward && (0 == self.dbcs_code_page || (super::CP_UTF8 == self.dbcs_code_page && !utf8_is_trail_byte(char_start_search))) {
                // This is a fast case where there is no need to test byte values to iterate
                // so becomes the equivalent of a memchr+memcmp loop.
                // UTF-8 search will not be self-synchronizing when starts with trail byte
                let suffix = search_bytes(length_find);
                let suffix = &suffix[1..];
                while pos < end_search {
                    pos = split_find_char(&cb_view, pos, limit_pos - pos, char_start_search);
                    if pos < 0 {
                        break;
                    }
                    if split_match(&cb_view, pos + 1, suffix) && self.matches_word_options(word, word_start, pos, length_find) {
                        return pos;
                    }
                    pos += 1;
                }
            } else {
                while if forward { pos < end_search } else { pos >= end_search } {
                    let lead_byte = view_at(&cb_view, pos);
                    if lead_byte == char_start_search {
                        let mut found = pos + length_find <= limit_pos;
                        let mut index_search = 1;
                        while index_search < length_find && found {
                            found = view_at(&cb_view, pos + index_search) == c_at(search, index_search);
                            index_search += 1;
                        }
                        if found && self.matches_word_options(word, word_start, pos, length_find) {
                            return pos;
                        }
                    }
                    if forward && utf8_is_ascii(lead_byte) {
                        pos += 1;
                    } else if self.dbcs_code_page != 0 {
                        if !self.next_character(&mut pos, increment) {
                            break;
                        }
                    } else {
                        pos += increment as Position;
                    }
                }
            }
        } else if super::CP_UTF8 == self.dbcs_code_page {
            const MAX_FOLDING_EXPANSION: usize = 4;
            let mut search_thing = vec![0u8; ((length_find as usize + 1) * UTF8_MAX_BYTES * MAX_FOLDING_EXPANSION) + 1];
            let len_search = pcf.fold(&mut search_thing, &search_bytes(length_find));
            while if forward { pos < end_pos } else { pos >= end_pos } {
                let mut width_first_character = 1;
                let mut pos_index_document = pos;
                let mut index_search = 0;
                let mut character_matches = true;
                while index_search < len_search {
                    let lead_byte = view_at(&cb_view, pos_index_document);
                    let mut width_char = 1;
                    let mut len_flat = 1;
                    if utf8_is_ascii(lead_byte) {
                        if pos_index_document + 1 > limit_pos {
                            break;
                        }
                        character_matches = search_thing[index_search] == make_lower_case(lead_byte);
                    } else {
                        let mut bytes = [0u8; UTF8_MAX_BYTES];
                        bytes[0] = lead_byte;
                        let width_char_bytes = utf8_bytes_of_lead(lead_byte);
                        for (b, byte) in bytes.iter_mut().enumerate().take(width_char_bytes).skip(1) {
                            *byte = view_at(&cb_view, pos_index_document + b as Position);
                        }
                        width_char = (utf8_classify(&bytes[..width_char_bytes]) & UTF8_MASK_WIDTH) as Position;
                        if index_search == 0 {
                            // First character
                            width_first_character = width_char;
                        }
                        if pos_index_document + width_char > limit_pos {
                            break;
                        }
                        let mut folded = [0u8; UTF8_MAX_BYTES * MAX_FOLDING_EXPANSION + 1];
                        len_flat = pcf.fold(&mut folded, &bytes[..width_char as usize]);
                        // Does folded match the buffer
                        character_matches = search_thing.get(index_search..index_search + len_flat) == Some(&folded[..len_flat]);
                    }
                    if !character_matches {
                        break;
                    }
                    pos_index_document += width_char;
                    index_search += len_flat;
                }
                if character_matches && index_search == len_search && self.matches_word_options(word, word_start, pos, pos_index_document - pos) {
                    *length = pos_index_document - pos;
                    return pos;
                }
                if forward {
                    pos += width_first_character;
                } else if !self.next_character(&mut pos, increment) {
                    break;
                }
            }
        } else if self.dbcs_code_page != 0 {
            const MAX_BYTES_CHARACTER: usize = 2;
            const MAX_FOLDING_EXPANSION: usize = 4;
            let mut search_thing = vec![0u8; ((length_find as usize + 1) * MAX_BYTES_CHARACTER * MAX_FOLDING_EXPANSION) + 1];
            let len_search = pcf.fold(&mut search_thing, &search_bytes(length_find));
            while if forward { pos < end_pos } else { pos >= end_pos } {
                let mut width_first_character = 0;
                let mut index_document = 0;
                let mut index_search = 0;
                let mut character_matches = true;
                while pos + index_document < limit_pos && index_search < len_search {
                    let lead_byte = view_at(&cb_view, pos + index_document);
                    let width_char: Position = if !utf8_is_ascii(lead_byte) && self.is_dbcs_lead_byte_no_except(lead_byte) { 2 } else { 1 };
                    if width_first_character == 0 {
                        width_first_character = width_char;
                    }
                    if pos + index_document + width_char > limit_pos {
                        break;
                    }
                    let mut len_flat = 1;
                    if width_char == 1 {
                        // The original compares a signed char with the unsigned lowered
                        // byte, so bytes from 0x80 never match here.
                        character_matches = utf8_is_ascii(lead_byte) && search_thing[index_search] == make_lower_case(lead_byte);
                    } else {
                        let bytes = [lead_byte, view_at(&cb_view, pos + index_document + 1)];
                        let mut folded = [0u8; MAX_BYTES_CHARACTER * MAX_FOLDING_EXPANSION + 1];
                        len_flat = pcf.fold(&mut folded, &bytes);
                        // Does folded match the buffer
                        character_matches = search_thing.get(index_search..index_search + len_flat) == Some(&folded[..len_flat]);
                    }
                    if !character_matches {
                        break;
                    }
                    index_document += width_char;
                    index_search += len_flat;
                }
                if character_matches && index_search == len_search && self.matches_word_options(word, word_start, pos, index_document) {
                    *length = index_document;
                    return pos;
                }
                if forward {
                    pos += width_first_character;
                } else if !self.next_character(&mut pos, increment) {
                    break;
                }
            }
        } else {
            let end_search = if start_pos <= end_pos { end_pos - length_find + 1 } else { end_pos };
            let mut search_thing = vec![0u8; length_find as usize + 1];
            pcf.fold(&mut search_thing, &search_bytes(length_find));
            while if forward { pos < end_search } else { pos >= end_search } {
                let mut found = pos + length_find <= limit_pos;
                let mut index_search = 0;
                while index_search < length_find && found {
                    let ch = view_at(&cb_view, pos + index_search);
                    let ch_test = search_thing[index_search as usize];
                    if utf8_is_ascii(ch) {
                        found = ch_test == make_lower_case(ch);
                    } else {
                        let mut folded = [0u8; 2];
                        pcf.fold(&mut folded, &[ch]);
                        found = folded[0] == ch_test;
                    }
                    index_search += 1;
                }
                if found && self.matches_word_options(word, word_start, pos, length_find) {
                    return pos;
                }
                pos += increment as Position;
            }
        }
        -1
    }

    /// `None` when there was no regular expression search yet.
    pub fn substitute_by_position(&mut self, text: &[u8], length: &mut Position) -> Result<Option<Vec<u8>>, DocumentError> {
        let Some(mut regex) = self.regex.take() else {
            return Ok(None);
        };
        let substituted = regex.substitute_by_position(self, text, length).map(<[u8]>::to_vec);
        self.regex = Some(regex);
        substituted.map(Some)
    }

    /// Installs the regular expression engine used for `find_option::REG_EXP`, as
    /// `CreateRegexSearch` does in the original when built with `SCI_OWNREGEX`.
    pub fn set_regex_search(&mut self, regex: Option<Box<dyn RegexSearchBase>>) {
        self.regex = regex;
    }
}

/// `CreateRegexSearch`: the engine of a document that was given none.
fn create_regex_search() -> Box<dyn RegexSearchBase> {
    Box::new(super::RustRegexSearch::new())
}
