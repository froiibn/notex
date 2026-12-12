// Rust port of the commands on whole lines of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{Editor, EditorResult};
use crate::sci::document::UndoGroup;
use crate::sci::selection::{SelectionPosition, SelectionRange};
use crate::sci::{Line, Position};

impl Editor {
    pub fn line_delete(&self) {
        let mut doc = self.doc();
        let line = self.line_of(self.current_position());
        let start = doc.line_start(line);
        let end = doc.line_start(line + 1);
        doc.delete_chars(start, end - start);
    }

    /// The text of a line without its end, and where it starts.
    fn line_text(&self, line: Line) -> (Position, Vec<u8>) {
        let doc = self.doc();
        let start = doc.line_start(line);
        (start, self.range_text(start, doc.line_end(line)))
    }

    pub fn line_transpose(&self) -> EditorResult {
        let line = self.line_of(self.current_position());
        if line > 0 {
            let mut doc = self.doc();
            let _ug = UndoGroup::new(self.doc(), true);

            let (start_previous, line_previous) = self.line_text(line - 1);
            let (mut start_current, line_current) = self.line_text(line);

            doc.delete_chars(start_current, line_current.len() as Position);
            doc.delete_chars(start_previous, line_previous.len() as Position);
            start_current -= line_previous.len() as Position;

            start_current += doc.insert_string(start_previous, &line_current)?;
            doc.insert_string(start_current, &line_previous)?;
            // Move caret to start of current line
            self.move_caret_to(start_current);
        }
        Ok(())
    }

    pub fn line_reverse(&self) -> EditorResult {
        let range_main = self.range_main();
        let line_start = self.line_of(range_main.start().position());
        let line_end = self.line_of(range_main.end().position() - 1);
        let line_diff = line_end - line_start;
        if line_diff <= 0 {
            return Ok(());
        }
        let mut doc = self.doc();
        let _ug = UndoGroup::new(self.doc(), true);
        for i in (0..(line_diff + 1) / 2).rev() {
            let (line_start2, line2) = self.line_text(line_end - i);
            let (line_start1, line1) = self.line_text(line_start + i);
            doc.delete_chars(line_start2, line2.len() as Position);
            doc.delete_chars(line_start1, line1.len() as Position);
            doc.insert_string(line_start2 - line1.len() as Position, &line1)?;
            doc.insert_string(line_start1, &line2)?;
        }
        // Wholly select all affected lines
        *self.model_mut().sel.range_main_mut() = SelectionRange::from_positions(doc.line_start(line_start), doc.line_start(line_end + 1));
        Ok(())
    }

    pub fn duplicate(&self, for_line: bool) -> EditorResult {
        let for_line = for_line || self.selection_empty();
        let mut doc = self.doc();
        let _ug = UndoGroup::new(self.doc(), true);
        let eol = doc.eol_string();
        let mut r = 0;
        while r < self.selection_count() {
            let range = self.range(r);
            let (mut start, mut end) = (range.start().position(), range.end().position());
            if for_line {
                let line = doc.sci_line_from_position(range.caret.position());
                start = doc.line_start(line);
                end = doc.line_end(line);
            }
            let text = self.range_text(start, end);
            let length_inserted = if for_line { doc.insert_string(end, eol)? } else { 0 };
            doc.insert_string(end + length_inserted, &text)?;
            r += 1;
        }
        if self.model().sel.is_rectangular() {
            let mut last = self.model().sel.last();
            if for_line {
                let line = doc.sci_line_from_position(last.position());
                last = SelectionPosition::at(last.position() + doc.line_start(line + 1) - doc.line_start(line));
            }
            {
                let mut model = self.model_mut();
                let rectangular = model.sel.rectangular();
                if rectangular.anchor > rectangular.caret {
                    rectangular.anchor = last;
                } else {
                    rectangular.caret = last;
                }
            }
            self.set_rectangular_range();
        }
        Ok(())
    }

    pub fn move_selected_lines(&self, line_delta: Line) -> EditorResult {
        if self.model().sel.is_rectangular() {
            // Convert to stream selection
            let sel = &mut self.model_mut().sel;
            let range_rectangular = sel.rectangular_copy();
            sel.clear();
            sel.set_selection(range_rectangular);
        }

        let mut doc = self.doc();
        // if selection doesn't start at the beginning of the line, set the new start
        let selection_start = doc.line_start(self.line_of(self.selection_start().position()));

        // if selection doesn't end at the beginning of a line greater than that of the start,
        // then set it at the beginning of the next one
        let mut selection_end = self.selection_end().position();
        let mut end_line = doc.sci_line_from_position(selection_end);
        let mut append_eol = false;
        if selection_end > doc.line_start(end_line) || selection_start == selection_end {
            selection_end = doc.line_start(end_line + 1);
            append_eol = selection_end == doc.length() && doc.sci_line_from_position(selection_end) == end_line;
            end_line = doc.sci_line_from_position(selection_end);
        }

        // if there's nowhere for the selection to move
        // (i.e. at the beginning going up or at the end going down),
        // stop it right there!
        let doc_end_line_empty = doc.line_start(end_line) == doc.length();
        let at_end = selection_end == doc.length();
        if (selection_start == 0 && line_delta < 0)
            // allow moving when end line of document is empty
            || (at_end && line_delta > 0 && !doc_end_line_empty)
            // allow moving-up last empty line
            || (selection_start == selection_end && !(line_delta < 0 && doc_end_line_empty && at_end))
        {
            return Ok(());
        }

        let _ug = UndoGroup::new(self.doc(), true);

        if line_delta > 0 && selection_end == doc.line_start(doc.lines_total() - 1) {
            self.set_selection(doc.move_position_outside_char(selection_end - 1, -1, true), selection_end);
            self.clear_selection();
            selection_end = self.current_position();
        }
        self.set_selection(selection_start, selection_end);

        let selected_text = self.range_text(selection_start, selection_end);

        let current_location = self.location_from_position(self.current_position());
        let current_line = self.line_from_location(current_location);

        if append_eol {
            self.set_selection(doc.move_position_outside_char(selection_start - 1, -1, true), selection_end);
        }
        self.clear_selection();

        let eol = doc.eol_string();
        if current_line + line_delta >= doc.lines_total() {
            let end = doc.length();
            doc.insert_string(end, eol)?;
        }
        self.go_to_line(current_line + line_delta);

        let mut selection_length = doc.insert_string(self.current_position(), &selected_text)?;
        if append_eol {
            selection_length += doc.insert_string(self.current_position() + selection_length, eol)?;
        }
        self.set_selection(self.current_position(), self.current_position() + selection_length);
        Ok(())
    }
}
