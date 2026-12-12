// Rust port of the cutting and copying of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{Editor, EditorResult, SelectionText};
use crate::sci::selection::SelTypes;
use crate::sci::view_style::STYLE_DEFAULT;
use crate::sci::Position;

impl Editor {
    /// Text of the document.
    pub fn range_text(&self, start: Position, end: Position) -> Vec<u8> {
        let mut text = vec![0; usize::try_from(end - start).unwrap_or(0)];
        if !text.is_empty() {
            self.doc().get_char_range(&mut text, start);
        }
        text
    }

    /// Text with the encoding of this document, ready for the clipboard.
    fn selection_text(&self, text: Vec<u8>, rectangular: bool, line_copy: bool) -> SelectionText {
        let character_set = self.vs().styles[STYLE_DEFAULT].spec.character_set;
        SelectionText::new(text, self.doc().dbcs_code_page, character_set, rectangular, line_copy)
    }

    /// The line with the caret, unless it is protected and that is not allowed.
    pub fn copy_line_range(&self, allow_protected: bool) -> Option<SelectionText> {
        let doc = self.doc();
        let current_line = self.line_of(self.current_position());
        let (start, end) = (doc.line_start(current_line), doc.line_end(current_line));
        (allow_protected || !self.range_contains_protected(start, end)).then(|| {
            let mut text = self.range_text(start, end);
            text.extend_from_slice(doc.eol_string());
            self.selection_text(text, false, true)
        })
    }

    /// The selected text, or with `allow_line_copy` the current line when there is none.
    pub fn copy_selection_range(&self, allow_line_copy: bool) -> Option<SelectionText> {
        if self.selection_empty() {
            return if allow_line_copy { self.copy_line_range(true) } else { None };
        }
        let sel_type = self.model().sel.sel_type;
        let mut ranges_in_order = self.model().sel.ranges_copy();
        if sel_type == SelTypes::Rectangle {
            ranges_in_order.sort();
        }
        let several = ranges_in_order.len() > 1;
        let mut text = Vec::new();
        for range in ranges_in_order {
            text.extend(self.range_text(range.start().position(), range.end().position()));
            // The original has a separator for other selections but a single one needs none
            if several {
                text.extend_from_slice(self.doc().eol_string());
            }
        }
        Some(self.selection_text(text, several, sel_type == SelTypes::Lines))
    }

    pub fn copy_range_to_clipboard(&self, start: Position, end: Position) {
        let doc = self.doc();
        let text = self.range_text(doc.clamp_position_into_document(start), doc.clamp_position_into_document(end));
        self.copy_to_clipboard(&self.selection_text(text, false, false));
    }

    pub fn copy_text(&self, text: &[u8]) {
        self.copy_to_clipboard(&self.selection_text(text.to_vec(), false, false));
    }

    pub fn copy_allow_line(&self) {
        self.copy_to_clipboard(&self.copy_selection_range(true).unwrap_or_default());
    }

    pub fn cut_allow_line(&self) -> EditorResult {
        if !self.selection_empty() {
            return self.cut();
        }
        self.doc().check_read_only();
        if !self.doc().is_read_only()
            && let Some(selected_text) = self.copy_line_range(false)
        {
            self.copy_to_clipboard(&selected_text);
            self.line_delete();
        }
        Ok(())
    }

    pub fn base_cut(&self) -> EditorResult {
        self.doc().check_read_only();
        if !self.doc().is_read_only() && !self.selection_contains_protected() {
            self.copy();
            self.clear_selection();
        }
        Ok(())
    }
}
