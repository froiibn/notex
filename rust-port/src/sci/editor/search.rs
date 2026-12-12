// Rust port of the searching and replacing of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{CaseMapping, Editor, EditorResult, Message, ReplaceType};
use crate::sci::case_folder::{CaseFolder, CaseFolderTable};
use crate::sci::document::{DocumentError, Range, Status, UndoGroup};
use crate::sci::selection::{SelectionPosition, SelectionSegment};
use crate::sci::{Line, Position, INVALID_POSITION};

impl Editor {
    /// Simple default that only maps ASCII upper case to lower case.
    pub fn base_case_folder_for_encoding(&self) -> Box<dyn CaseFolder> {
        Box::new(CaseFolderTable::new())
    }

    pub fn base_case_map_string(&self, s: &[u8], case_mapping: CaseMapping) -> Vec<u8> {
        match case_mapping {
            CaseMapping::Upper => s.to_ascii_uppercase(),
            CaseMapping::Lower => s.to_ascii_lowercase(),
            CaseMapping::Same => s.to_vec(),
        }
    }

    /// Searches from `start` to `end`, backwards when that is less. The position of the
    /// found text and its length. A wrong regular expression sets the status.
    pub(super) fn find_in_document(&self, start: Position, end: Position, text: &[u8], flags: i32) -> EditorResult<Option<(Position, Position)>> {
        let mut doc = self.doc();
        if !doc.has_case_folder() {
            doc.set_case_folder(Some(self.case_folder_for_encoding()));
        }
        let mut length_found = text.len() as Position;
        match doc.find_text(start, end, text, flags, &mut length_found) {
            Ok(INVALID_POSITION) => Ok(None),
            Ok(pos) => Ok(Some((pos, length_found))),
            Err(DocumentError::Regex) => {
                self.error_status.set(Status::REG_EX);
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Anchor following searches at current selection start: This allows
    /// multiple incremental interactive searches to be macro recorded
    /// while still setting the selection to found text so the find/select
    /// operation is self-contained.
    pub fn anchor_search(&self) {
        self.search_anchor.set(self.selection_start().position());
    }

    /// Find text from current search anchor: Must call `anchor_search` first.
    /// Used for next text and previous text requests, `SearchNext` and `SearchPrev`.
    /// Returns the position of the found text, -1 if not found.
    pub fn search_text(&self, message: Message, flags: i32, text: &[u8]) -> EditorResult<Position> {
        let end = if message == Message::SearchNext { self.doc().length() } else { 0 };
        let Some((pos, length_found)) = self.find_in_document(self.search_anchor.get(), end, text, flags)? else {
            return Ok(INVALID_POSITION);
        };
        self.set_selection(pos, pos + length_found);
        Ok(pos)
    }

    /// Search for text in the target range of the document.
    /// Returns the position of the found text, -1 if not found.
    pub fn search_in_target(&self, text: &[u8]) -> EditorResult<Position> {
        let target_range = self.target_range.get();
        let found = self.find_in_document(target_range.start.position(), target_range.end.position(), text, self.search_flags.get())?;
        let Some((pos, length_found)) = found else {
            return Ok(INVALID_POSITION);
        };
        self.target_range.update(|mut target_range| {
            target_range.start.set_position(pos);
            target_range.end.set_position(pos + length_found);
            target_range
        });
        Ok(pos)
    }

    pub fn go_to_line(&self, line: Line) {
        let doc = self.doc();
        self.set_empty_selection(doc.line_start(line.min(doc.lines_total()).max(0)));
        self.show_caret_at_current_position();
        self.ensure_caret_visible();
    }

    /// The text of a group of the last regular expression found, empty when there is none.
    /// The text of a tagged expression and its length, which is that of the pattern when
    /// nothing was searched for yet.
    pub fn get_tag(&self, tag_number: i32) -> EditorResult<(Vec<u8>, Position)> {
        if !(1..=9).contains(&tag_number) {
            return Ok((Vec::new(), 0));
        }
        let name = [b'\\', b'0' + tag_number as u8];
        let mut length = name.len() as Position;
        let text = self.doc().substitute_by_position(&name, &mut length)?.unwrap_or_default();
        Ok((text, length))
    }

    pub fn replace_target(&self, replace_type: ReplaceType, text: &[u8]) -> EditorResult<Position> {
        let mut doc = self.doc();
        doc.check_position(self.target_range.get().start.position())?;

        let _ug = UndoGroup::new(self.doc(), true);

        let substituted;
        let mut text = text;
        if replace_type == ReplaceType::Patterns {
            let mut length = text.len() as Position;
            let Some(with_patterns) = doc.substitute_by_position(text, &mut length)? else {
                return Ok(0);
            };
            substituted = with_patterns;
            text = &substituted;
        }

        if replace_type == ReplaceType::Minimal {
            // Check for prefix and suffix and reduce text and target to match.
            // This is performed with Range which doesn't support virtual space.
            let target_range = self.target_range.get();
            let mut range = Range::new(target_range.start.position(), target_range.end.position());
            text = doc.trim_replacement(text, &mut range);
            // Re-apply virtual space to start if start position didn't change.
            // Don't bother with end as its virtual space is not used
            let start = if range.start == target_range.start.position() { target_range.start } else { SelectionPosition::at(range.start) };
            self.target_range.set(SelectionSegment::new(start, SelectionPosition::at(range.end)));
        }

        // Make a copy of the target range in case callbacks use target
        let replace_range = self.target_range.get();

        // Remove the text inside the range
        if replace_range.length() > 0 {
            doc.delete_chars(replace_range.start.position(), replace_range.length());
        }

        // Realize virtual space of target start
        let mut replace_range = SelectionSegment::single(self.realize_virtual_space(replace_range.start)?);

        // Insert the new text
        let length_inserted = doc.insert_string(replace_range.start.position(), text)?;
        replace_range.end.set_position(replace_range.start.position() + length_inserted);

        // Copy back to the target range in case application is chaining modifications
        self.target_range.set(replace_range);

        Ok(text.len() as Position)
    }
}
