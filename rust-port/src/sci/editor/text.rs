// Rust port of the typing, pasting, clearing and undoing of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use std::cmp::Ordering;

use super::{CaseMapping, Editor, EditorResult, Message, PasteShape};
use crate::sci::character_type::{is_eol_character, is_space_or_tab};
use crate::sci::document::{transform_line_ends, DocumentError, UndoGroup, CP_UTF8};
use crate::sci::edit_model::{undo_selection_history_option, UndoRedo};
use crate::sci::scintilla_types::{CaretSticky, CharacterSource, MultiPaste, Update};
use crate::sci::selection::{SelTypes, Selection, SelectionPosition, SelectionRange};
use crate::sci::uni_conversion::{unicode_from_utf8, utf8_bytes_of_lead};
use crate::sci::{Line, Position, RuntimeError, INVALID_POSITION};

/// The number of a typed character that the application is told.
fn character_number(sv: &[u8], code_page: i32) -> EditorResult<i32> {
    let first = i32::from(sv[0]);
    if code_page != CP_UTF8 {
        // DBCS code page or DBCS font character set.
        return Ok(sv.get(1).map_or(first, |&second| (first << 8) | i32::from(second)));
    }
    // Characters between 0x01 and 0x7F represent themselves, and so do \0, naked trail
    // bytes 0x80 to 0xBF and incomplete characters.
    let length = utf8_bytes_of_lead(sv[0]);
    if first < 0xC0 || sv.len() < length {
        return Ok(first);
    }
    // More than one character is too much for the original's buffer, which is an exception
    if sv.get(length).is_some_and(|&next| sv.len() >= length + utf8_bytes_of_lead(next)) {
        return Err(DocumentError::Runtime(RuntimeError("UTF32FromUTF8: attempted write beyond end")));
    }
    Ok(unicode_from_utf8(sv) as i32)
}

impl Editor {
    /// Return the new position with no virtual space.
    pub fn realize_virtual_space(&self, position: SelectionPosition) -> EditorResult<SelectionPosition> {
        self.realize_space(position, || position.position())
    }

    /// `RealizeVirtualSpace` for the caret of a range of the selection. The original is
    /// given a reference to it. Inserting the spaces moves that caret behind them, so the
    /// result is as much too far again, unless the spaces became indentation.
    pub(super) fn realize_virtual_space_of_caret(&self, r: usize) -> EditorResult<SelectionPosition> {
        self.realize_space(self.range(r).caret, || self.range(r).caret.position())
    }

    fn realize_space(&self, position: SelectionPosition, after: impl Fn() -> Position) -> EditorResult<SelectionPosition> {
        if position.virtual_space() == 0 {
            return Ok(position);
        }
        let mut doc = self.doc();
        let line = doc.sci_line_from_position(position.position());
        let indent = doc.get_line_indent_position(line);
        if indent == position.position() {
            let indentation = doc.get_line_indentation(line) as Position + position.virtual_space();
            return Ok(SelectionPosition::at(doc.set_line_indentation(line, indentation)?));
        }
        let space_text = vec![b' '; usize::try_from(position.virtual_space()).unwrap_or(0)];
        let length_inserted = doc.insert_string(position.position(), &space_text)?;
        Ok(SelectionPosition::at(after() + length_inserted))
    }

    pub fn add_char(&self, ch: u8) -> EditorResult {
        self.insert_character(&[ch], CharacterSource::DirectInput)
    }

    pub fn filter_selections(&self) {
        if !self.additional_selection_typing.get() && self.selection_count() > 1 {
            self.invalidate_whole_selection();
            self.model_mut().sel.drop_additional_ranges();
        }
    }

    /// Whether typing changes the document in more than one step.
    fn typing_needs_group(&self) -> bool {
        self.selection_count() > 1 || !self.selection_empty() || self.model().in_overstrike
    }

    /// Wraps the line just typed in, so `ensure_caret_visible` has accurate information.
    fn wrap_line_at(&self, pos: Position) -> bool {
        self.wrapping() && self.create_measurement_surface().is_some_and(|mut surface| self.wrap_one_line(&mut *surface, self.line_of(pos)))
    }

    /// Inserts a character encoded in document code page.
    pub fn base_insert_character(&self, sv: &[u8], char_source: CharacterSource) -> EditorResult {
        if sv.is_empty() {
            return Ok(());
        }
        self.filter_selections();
        let mut wrap_occurred = false;
        {
            let mut doc = self.doc();
            let _ug = UndoGroup::new(self.doc(), self.typing_needs_group());

            // Order selections by position in document.
            let mut order: Vec<usize> = (0..self.selection_count()).collect();
            order.sort_by_key(|&r| self.range(r));

            // Loop in reverse to avoid disturbing positions of selections yet to be processed.
            for r in order.into_iter().rev() {
                if self.selection_range_contains_protected(&self.range(r)) {
                    continue;
                }
                if !self.range(r).empty() {
                    self.clear_selection_range(r);
                } else if self.model().in_overstrike {
                    let position_insert = self.range(r).start().position();
                    if position_insert < doc.length() && !doc.is_position_in_line_end(position_insert) {
                        doc.del_char(position_insert);
                        self.with_range(r, SelectionRange::clear_virtual_space);
                    }
                }
                let sel_insert = self.realize_virtual_space(self.range(r).start())?;
                let length_inserted = doc.insert_string(sel_insert.position(), sv)?;
                if length_inserted > 0 {
                    self.set_range(r, SelectionRange::at(sel_insert.position() + length_inserted));
                }
                self.with_range(r, SelectionRange::clear_virtual_space);
                wrap_occurred |= self.wrap_line_at(sel_insert.position());
            }
            self.thin_rectangular_range();
        }
        if wrap_occurred {
            self.set_scroll_bars();
            self.set_vertical_scroll_pos();
            self.redraw();
        }
        self.ensure_caret_visible();
        // Avoid blinking during rapid typing:
        self.show_caret_at_current_position();
        let caret_sticky = self.caret_sticky.get();
        if caret_sticky == CaretSticky::Off || (caret_sticky == CaretSticky::WhiteSpace && !sv.iter().all(|&ch| is_space_or_tab(i32::from(ch)))) {
            self.set_last_x_chosen();
        }

        self.notify_char(character_number(sv, self.doc().dbcs_code_page)?, char_source);

        if self.recording_macro.get() && char_source != CharacterSource::TentativeInput {
            let mut copy = sv.to_vec(); // ensure NUL-terminated
            copy.push(0);
            self.notify_macro_record(Message::ReplaceSel, 0, copy.as_ptr() as isize);
        }
        Ok(())
    }

    pub(super) fn clear_selection_range(&self, r: usize) {
        let range = self.range(r);
        if range.empty() {
            return;
        }
        let length = range.length();
        if length != 0 {
            self.doc().delete_chars(range.start().position(), length);
            self.with_range(r, SelectionRange::clear_virtual_space);
        } else {
            // Range is all virtual so collapse to start of virtual space
            self.with_range(r, SelectionRange::minimize_virtual_space);
        }
    }

    /// Make positions for the first composition string.
    pub fn clear_before_tentative_start(&self) -> EditorResult {
        self.filter_selections();
        let _ug = UndoGroup::new(self.doc(), self.typing_needs_group());
        let mut r = 0;
        while r < self.selection_count() {
            if !self.selection_range_contains_protected(&self.range(r)) {
                self.clear_selection_range(r);
                self.realize_virtual_space(self.range(r).caret)?;
                self.with_range(r, SelectionRange::clear_virtual_space);
            }
            r += 1;
        }
        Ok(())
    }

    // Pasting

    pub fn insert_paste(&self, text: &[u8]) -> EditorResult {
        let mut doc = self.doc();
        if self.multi_paste_mode.get() == MultiPaste::Once {
            let sel_start = self.model().sel.start();
            let sel_start = self.realize_virtual_space(sel_start)?;
            let length_inserted = doc.insert_string(sel_start.position(), text)?;
            if length_inserted > 0 {
                self.set_empty_selection(sel_start.position() + length_inserted);
            }
        } else {
            // MultiPaste::Each
            let mut r = 0;
            while r < self.selection_count() {
                if !self.selection_range_contains_protected(&self.range(r)) {
                    self.clear_selection_range(r);
                    let sel_start = self.realize_virtual_space_of_caret(r)?;
                    let length_inserted = doc.insert_string(sel_start.position(), text)?;
                    if length_inserted > 0 {
                        self.set_range(r, SelectionRange::at(sel_start.position() + length_inserted));
                    }
                    self.with_range(r, SelectionRange::clear_virtual_space);
                }
                r += 1;
            }
        }
        Ok(())
    }

    pub fn insert_paste_shape(&self, text: &[u8], shape: PasteShape) -> EditorResult {
        let mut doc = self.doc();
        // Convert line endings of the paste into our local line-endings mode
        let converted_text = self.convert_pastes.get().then(|| transform_line_ends(text, doc.eol_mode));
        let text = converted_text.as_deref().unwrap_or(text);
        match shape {
            PasteShape::Rectangular => {
                let start = self.model().sel.start();
                self.paste_rectangular(start, text)
            }
            PasteShape::Line => {
                let insert_pos = doc.line_start_position(self.current_position());
                let mut length_inserted = doc.insert_string(insert_pos, text)?;
                // add the newline if necessary
                if text.last().is_some_and(|last| !matches!(last, b'\n' | b'\r')) {
                    let endline = doc.eol_string();
                    length_inserted += doc.insert_string(insert_pos + length_inserted, endline)?;
                }
                if self.current_position() == insert_pos {
                    self.set_empty_selection(self.current_position() + length_inserted);
                }
                Ok(())
            }
            PasteShape::Stream => self.insert_paste(text),
        }
    }

    /// Inserts text at the main caret and moves the caret by the length inserted. Whether
    /// anything was inserted.
    fn insert_at_main_caret(&self, text: &[u8]) -> EditorResult<bool> {
        let length_inserted = self.doc().insert_string(self.current_position(), text)?;
        self.model_mut().sel.range_main_mut().caret.add(length_inserted);
        Ok(length_inserted > 0)
    }

    /// Pads the end of a line with spaces up to `x_insert`. The original tries for ever
    /// when nothing can be inserted, as after a notification made the document read-only,
    /// when the style of the spaces is invisible, and when the line wraps before
    /// `x_insert`, so that each space that gets there is at the start of another display
    /// line. This stops then.
    fn pad_to_x(&self, x_current: i32, x_insert: i32, max_space_width: f64) -> EditorResult {
        const MAX_BATCH_SPACES: Position = 8192;
        const WRAPS: i32 = 3;
        // Several spaces of a very small font are needed for a pixel
        const IDLE_SPACES: Position = 64;
        let mut wraps = 0;
        let mut idle_spaces = 0;
        let mut x_before = x_current;
        // Where the caret is after inserting, if that still leads to `x_insert`
        let mut x_after = |inserted: Position| {
            let x = self.x_from_position(self.range_main().caret);
            match x.cmp(&x_before) {
                Ordering::Less => wraps += 1,
                Ordering::Equal => idle_spaces += inserted,
                Ordering::Greater => idle_spaces = 0,
            }
            x_before = x;
            (wraps < WRAPS && idle_spaces < IDLE_SPACES).then_some(x)
        };
        if self.doc().is_line_end_position(self.current_position()) {
            let mut x_after_batch = x_current;
            while x_after_batch < x_insert && max_space_width > 0.0 {
                let spaces_estimate = (f64::from(x_insert.wrapping_sub(x_after_batch)) / max_space_width) as Position;
                if spaces_estimate <= 2 {
                    break;
                }
                let batch_spaces = (spaces_estimate - 1).min(MAX_BATCH_SPACES);
                if !self.insert_at_main_caret(&vec![b' '; batch_spaces as usize])? {
                    return Ok(());
                }
                let Some(x) = x_after(batch_spaces) else {
                    return Ok(());
                };
                x_after_batch = x;
            }
        }

        let mut x = self.x_from_position(self.range_main().caret);
        while x < x_insert && self.insert_at_main_caret(b" ")? {
            let Some(after) = x_after(1) else {
                break;
            };
            x = after;
        }
        Ok(())
    }

    pub fn paste_rectangular(&self, pos: SelectionPosition, text: &[u8]) -> EditorResult {
        let mut doc = self.doc();
        if doc.is_read_only() || self.selection_contains_protected() {
            return Ok(());
        }
        {
            let sel = &mut self.model_mut().sel;
            sel.clear();
            *sel.range_main_mut() = SelectionRange::single(pos);
        }
        let mut line = self.line_of(self.current_position());
        let _ug = UndoGroup::new(self.doc(), true);
        let main = self.model().sel.main();
        let caret = self.realize_virtual_space_of_caret(main)?;
        self.model_mut().sel.range_main_mut().caret = caret;
        let x_insert = self.x_from_position(self.range_main().caret);
        let mut prev_cr = false;
        let max_space_width = self.vs().styles.iter().fold(0.0, |widest: f64, style| widest.max(style.measurements.space_width));
        let is_eol = |ch: u8| is_eol_character(i32::from(ch));
        let text = &text[..text.iter().rposition(|&ch| !is_eol(ch)).map_or(0, |last| last + 1)];
        for (i, &ch) in text.iter().enumerate() {
            if is_eol(ch) {
                if ch == b'\r' || !prev_cr {
                    line += 1;
                }
                if line >= doc.lines_total() {
                    let eol = doc.eol_string();
                    let end = doc.length();
                    doc.insert_string(end, eol)?;
                }
                // Pad the end of lines with spaces if required
                let position = self.position_from_line_x(line, x_insert);
                self.model_mut().sel.range_main_mut().caret.set_position(position);
                let x_current = self.x_from_position(self.range_main().caret);
                if x_current < x_insert && i + 1 < text.len() {
                    self.pad_to_x(x_current, x_insert, max_space_width)?;
                }
                prev_cr = ch == b'\r';
            } else {
                self.insert_at_main_caret(&[ch])?;
                prev_cr = false;
            }
        }
        self.set_empty_selection(pos);
        Ok(())
    }

    pub fn base_can_paste(&self) -> bool {
        !self.doc().is_read_only() && !self.selection_contains_protected()
    }

    // Clearing

    /// `ClearSelection` with its default argument.
    pub fn clear_selection(&self) {
        self.clear_selections(false);
    }

    pub fn clear_selections(&self, retain_multiple_selections: bool) {
        if !self.model().sel.is_rectangular() && !retain_multiple_selections {
            self.filter_selections();
        }
        let _ug = UndoGroup::new(self.doc(), true);
        let mut r = 0;
        while r < self.selection_count() {
            let range = self.range(r);
            if !range.empty() && !self.selection_range_contains_protected(&range) {
                self.doc().delete_chars(range.start().position(), range.length());
                let start = self.range(r).start();
                self.set_range(r, SelectionRange::single(start));
            }
            r += 1;
        }
        self.thin_rectangular_range();
        self.model_mut().sel.remove_duplicates();
        self.claim_selection();
        self.set_hover_indicator_position(self.current_position());
    }

    pub fn clear_all(&self) {
        {
            let mut doc = self.doc();
            let _ug = UndoGroup::new(self.doc(), true);
            let length = doc.length();
            if length != 0 {
                doc.delete_chars(0, length);
            }
            // Nothing is deleted in a notification of a change. The original forgets the lines
            // all the same, and later writes outside of what it has for them.
            if !doc.is_read_only() && doc.length() == 0 {
                self.model_mut().pcs.clear();
                doc.annotation_clear_all();
                doc.eol_annotation_clear_all();
                doc.margin_clear_all();
            }
        }

        self.view_mut().clear_all_tabstops();

        self.model_mut().sel.clear();
        self.set_top_line(0);
        self.set_vertical_scroll_pos();
        self.invalidate_style_redraw();
    }

    pub fn clear_document_style(&self) {
        let mut doc = self.doc();
        doc.decorations.delete_lexer_decorations();
        doc.start_styling(0);
        let length = doc.length();
        doc.set_style_for(length, 0);
        self.model_mut().pcs.show_all();
        self.set_annotation_heights(0, doc.lines_total());
        doc.clear_levels();
    }

    /// Deletes the selection, or the character after each caret (`SCI_CLEAR`).
    pub fn clear(&self) -> EditorResult {
        // If multiple selections, don't delete EOLS
        if self.selection_empty() {
            let mut doc = self.doc();
            let main = self.current_position();
            let single_virtual =
                self.selection_count() == 1 && !self.range_contains_protected(main, main + 1) && self.range_main().start().virtual_space() != 0;
            let _ug = UndoGroup::new(self.doc(), self.selection_count() > 1 || single_virtual);
            let mut r = 0;
            while r < self.selection_count() {
                let caret = self.range(r).caret.position();
                if self.range_contains_protected(caret, caret + 1) {
                    self.with_range(r, SelectionRange::clear_virtual_space);
                } else {
                    let start = self.range(r).start();
                    if start.virtual_space() != 0 {
                        let start = self.realize_virtual_space(start)?;
                        self.set_range(r, SelectionRange::single(start));
                    }
                    let caret = self.range(r).caret.position();
                    if self.selection_count() == 1 || !doc.is_position_in_line_end(caret) {
                        doc.del_char(caret);
                        self.with_range(r, SelectionRange::clear_virtual_space);
                    } // else multiple selection so don't eat line ends
                }
                r += 1;
            }
        } else {
            self.clear_selection();
        }
        self.model_mut().sel.remove_duplicates();
        self.show_caret_at_current_position(); // Avoid blinking
        Ok(())
    }

    pub fn del_char_back(&self, mut allow_line_start_deletion: bool) -> EditorResult {
        self.refresh_style_data();
        if self.model().sel.is_rectangular() {
            allow_line_start_deletion = false;
        } else {
            self.filter_selections();
        }
        let _ug = UndoGroup::new(self.doc(), self.selection_count() > 1 || !self.selection_empty());
        if self.selection_empty() {
            let mut r = 0;
            while r < self.selection_count() {
                let caret = self.range(r).caret.position();
                if self.range_contains_protected(caret - 1, caret) {
                    self.with_range(r, SelectionRange::clear_virtual_space);
                } else {
                    let mut in_virtual_space = false;
                    self.with_range(r, |range| in_virtual_space = range.back_space_virtual());
                    if !in_virtual_space {
                        let pos_select = self.doc().back_space(caret, allow_line_start_deletion)?;
                        if pos_select != INVALID_POSITION {
                            self.set_range(r, SelectionRange::at(pos_select));
                        }
                    }
                }
                r += 1;
            }
            self.thin_rectangular_range();
        } else {
            self.clear_selection();
        }
        self.model_mut().sel.remove_duplicates();
        self.container_needs_update(Update::Selection);
        // Avoid blinking during rapid typing:
        self.show_caret_at_current_position();
        Ok(())
    }

    // The selection and undo

    pub fn base_select_all(&self) {
        self.model_mut().sel.clear();
        self.set_selection(0, self.doc().length());
        self.redraw();
    }

    pub(super) fn restore_selection(&self, mut new_pos: Position, history: UndoRedo) {
        self.model_mut().ensure_model_state();
        let options = self.model().undo_selection_history_option;
        let model_state = self.model().model_state.clone();
        if options & undo_selection_history_option::ENABLED != 0
            && let Some(model_state) = model_state
        {
            // Undo wants the element after the current as it just undid it
            let index = self.doc().undo_current() + i32::from(history == UndoRedo::Undo);
            let sel_and_line = model_state.selection_from_stack(index, history);
            if !sel_and_line.selection.is_empty() {
                if options & undo_selection_history_option::SCROLL != 0 {
                    self.scroll_to(sel_and_line.top_line, true);
                }
                // Written by this editor, so nothing in it can fail
                if let Ok(sel) = Selection::from_serialized(sel_and_line.selection.as_bytes()) {
                    self.model_mut().sel = sel;
                }
                if self.model().sel.is_rectangular() {
                    let main_for_rectangular = self.model().sel.main();
                    // Reconstitute ranges from rectangular range
                    self.set_rectangular_range();
                    // Restore main if possible.
                    if main_for_rectangular < self.selection_count() {
                        self.model_mut().sel.set_main(main_for_rectangular);
                    }
                }
                new_pos = -1; // Used selection from stack so don't use position returned from undo/redo.
                self.redraw();
            }
        }
        if new_pos >= 0 {
            self.set_empty_selection(new_pos);
        }
        self.ensure_caret_visible();
    }

    pub fn base_undo(&self) -> EditorResult {
        if self.doc().can_undo() {
            self.invalidate_caret();
            self.doc().undo()?;
        }
        Ok(())
    }

    pub fn base_redo(&self) -> EditorResult {
        if self.doc().can_redo() {
            self.doc().redo();
        }
        Ok(())
    }

    // Changing the selected text

    pub fn change_case_of_selection(&self, case_mapping: CaseMapping) -> EditorResult {
        let mut doc = self.doc();
        let _ug = UndoGroup::new(self.doc(), true);
        let mut r = 0;
        while r < self.selection_count() {
            let mut current = self.range(r);
            let mut current_no_vs = current;
            current_no_vs.clear_virtual_space();
            if current_no_vs.length() > 0 && !self.selection_range_contains_protected(&current_no_vs) {
                let start = current_no_vs.start().position();
                let original = self.range_text(start, current_no_vs.end().position());
                let replacement = self.case_map_string(&original, case_mapping);
                if replacement != original {
                    // Similar to Document::trim_replacement()
                    let first_difference = original.iter().zip(&replacement).take_while(|(a, b)| a == b).count();
                    let (text, mapped) = (&original[first_difference..], &replacement[first_difference..]);
                    let same_at_end = text.iter().rev().zip(mapped.iter().rev()).take_while(|(a, b)| a == b).count();
                    let (text, mapped) = (&text[..text.len() - same_at_end], &mapped[..mapped.len() - same_at_end]);

                    let insert_pos = start + first_difference as Position;
                    doc.delete_chars(insert_pos, text.len() as Position);
                    let length_inserted = doc.insert_string(insert_pos, mapped)?;
                    // Automatic movement changes selection so reset to exactly the same as it was.
                    let diff_sizes = length_inserted - text.len() as Position;
                    if diff_sizes != 0 {
                        if current.anchor > current.caret {
                            current.anchor.add(diff_sizes);
                        } else {
                            current.caret.add(diff_sizes);
                        }
                    }
                    self.set_range(r, current);
                }
            }
            r += 1;
        }
        Ok(())
    }

    pub fn base_cancel_modes(&self) {
        self.model_mut().sel.set_move_extends(false);
    }

    pub fn new_line(&self) -> EditorResult {
        self.invalidate_whole_selection();
        if self.model().sel.is_rectangular() || !self.additional_selection_typing.get() {
            // Remove non-main ranges
            self.model_mut().sel.drop_additional_ranges();
        }

        let _ug = UndoGroup::new(self.doc(), !self.selection_empty() || self.selection_count() > 1);

        // Clear each range
        if !self.selection_empty() {
            self.clear_selection();
        }

        // Insert each line end
        let mut doc = self.doc();
        let mut count_insertions = 0;
        let eol = doc.eol_string();
        let mut r = 0;
        while r < self.selection_count() {
            self.with_range(r, SelectionRange::clear_virtual_space);
            let position_insert = self.range(r).caret.position();
            let insert_length = doc.insert_string(position_insert, eol)?;
            if insert_length > 0 {
                self.set_range(r, SelectionRange::at(position_insert + insert_length));
                count_insertions += 1;
            }
            r += 1;
        }

        // Perform notifications after all the changes as the application may change the
        // selections in response to the characters.
        for _ in 0..count_insertions {
            for &ch in eol {
                self.notify_char(i32::from(ch), CharacterSource::DirectInput);
                if self.recording_macro.get() {
                    let txt = [ch, 0];
                    self.notify_macro_record(Message::ReplaceSel, 0, txt.as_ptr() as isize);
                }
            }
        }

        self.set_last_x_chosen();
        self.set_scroll_bars();
        self.ensure_caret_visible();
        // Avoid blinking during rapid typing:
        self.show_caret_at_current_position();
        Ok(())
    }

    /// Indents or unindents one range of the selection that is within a line.
    fn indent_within_line(&self, r: usize, line: Line, forwards: bool) -> EditorResult {
        let mut doc = self.doc();
        let indentation_step = doc.indent_size();
        if forwards {
            let range = self.range(r);
            doc.delete_chars(range.start().position(), range.length());
        }
        let caret_position = self.range(r).caret.position();
        let indentation = doc.get_line_indentation(line);
        let column = doc.get_column(caret_position);
        let in_initial_white_space = column <= indentation as Position && doc.tab_indents;
        let tab_in_chars = doc.tab_in_chars as Position;
        let position = if forwards {
            if in_initial_white_space {
                doc.set_line_indentation(line, (indentation + indentation_step - (indentation % indentation_step)) as Position)?
            } else if doc.use_tabs {
                caret_position + doc.insert_string(caret_position, b"\t")?
            } else {
                let space_text = vec![b' '; usize::try_from(tab_in_chars - (column % tab_in_chars)).unwrap_or(0)];
                caret_position + doc.insert_string(caret_position, &space_text)?
            }
        } else if in_initial_white_space {
            doc.set_line_indentation(line, (indentation - indentation_step) as Position)?
        } else {
            let new_column = (((column - 1) / tab_in_chars) * tab_in_chars).max(0);
            let mut new_pos = caret_position;
            while doc.get_column(new_pos) > new_column {
                new_pos -= 1;
            }
            new_pos
        };
        self.set_range(r, SelectionRange::at(position));
        Ok(())
    }

    /// Indents or unindents the lines of one range of the selection.
    fn indent_lines(&self, r: usize, forwards: bool) -> EditorResult {
        let mut doc = self.doc();
        let range = self.range(r);
        let (caret_position, anchor_position) = (range.caret.position(), range.anchor.position());
        let line_of_anchor = doc.sci_line_from_position(anchor_position);
        let line_current_pos = doc.sci_line_from_position(caret_position);
        let anchor_at_line_start = anchor_position == doc.line_start(line_of_anchor);
        let caret_at_line_start = caret_position == doc.line_start(line_current_pos);
        // Multiple lines selected so indent / dedent
        let line_top_sel = line_of_anchor.min(line_current_pos);
        let mut line_bottom_sel = line_of_anchor.max(line_current_pos);
        let start_of_bottom = doc.line_start(line_bottom_sel);
        if start_of_bottom == anchor_position || start_of_bottom == caret_position {
            line_bottom_sel -= 1; // If not selecting any characters on a line, do not indent
        }
        doc.indent(forwards, line_bottom_sel, line_top_sel)?;
        let (caret_line, anchor_line) = if line_of_anchor < line_current_pos {
            (line_current_pos + Line::from(!caret_at_line_start), line_of_anchor)
        } else {
            (line_current_pos, line_of_anchor + Line::from(!anchor_at_line_start))
        };
        self.set_range(r, SelectionRange::from_positions(doc.line_start(caret_line), doc.line_start(anchor_line)));
        Ok(())
    }

    pub fn indent(&self, forwards: bool, line_indent: bool) -> EditorResult {
        let _ug = UndoGroup::new(self.doc(), true);
        // Avoid problems with recalculating rectangular range multiple times by temporarily
        // treating rectangular selection as multiple stream selection.
        let sel_type = self.model().sel.sel_type;
        if self.model().sel.is_rectangular() {
            self.model_mut().sel.sel_type = SelTypes::Stream;
        }
        let mut r = 0;
        while r < self.selection_count() {
            let range = self.range(r);
            let line_of_anchor = self.line_of(range.anchor.position());
            if line_of_anchor == self.line_of(range.caret.position()) && !line_indent {
                self.indent_within_line(r, line_of_anchor, forwards)?;
            } else {
                // Multiline or LineIndent
                self.indent_lines(r, forwards)?;
            }
            r += 1;
        }
        self.model_mut().sel.sel_type = sel_type; // Restore rectangular mode
        self.thin_rectangular_range();
        self.container_needs_update(Update::Selection);
        Ok(())
    }
}
