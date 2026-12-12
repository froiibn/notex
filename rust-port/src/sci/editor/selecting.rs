// Rust port of the selection handling of Scintilla's Editor.cxx: setting and showing the
// selection, moving the caret to a position and remembering selections for undo.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{lend, AddNumber, CaretPolicies, Editor, EditorResult, WorkItems, WrapScope, XYScrollOptions};
use crate::sci::document::{DocumentError, Range, Status};
use crate::sci::geometry::{trunc_i32, Point};
use crate::sci::scintilla_types::{Update, VirtualSpace};
use crate::sci::selection::{SelTypes, Selection, SelectionPosition, SelectionRange};
use crate::sci::{Line, Position, INVALID_POSITION};

impl Editor {
    pub fn user_virtual_space(&self) -> bool {
        self.virtual_space_options.get().has(VirtualSpace::UserAccessible)
    }

    pub fn current_position(&self) -> Position {
        self.model().sel.main_caret()
    }

    pub fn selection_empty(&self) -> bool {
        self.model().sel.empty()
    }

    pub fn selection_start(&self) -> SelectionPosition {
        self.range_main().start()
    }

    pub fn selection_end(&self) -> SelectionPosition {
        self.range_main().end()
    }

    /// A copy of the main range.
    pub fn range_main(&self) -> SelectionRange {
        *self.model().sel.range_main()
    }

    /// A copy of a range of the selection, the last when a notification removed that one
    /// since its number was found. The original reads outside its array then.
    pub fn range(&self, r: usize) -> SelectionRange {
        let model = self.model();
        *model.sel.range(r.min(model.sel.count() - 1))
    }

    /// Changes a range of the selection, unless a notification removed it.
    pub(in crate::sci) fn with_range(&self, r: usize, change: impl FnOnce(&mut SelectionRange)) {
        let sel = &mut self.model_mut().sel;
        if r < sel.count() {
            change(sel.range_mut(r));
        }
    }

    pub(in crate::sci) fn set_range(&self, r: usize, range: SelectionRange) {
        self.with_range(r, |current| *current = range);
    }

    /// The number of ranges in the selection.
    pub fn selection_count(&self) -> usize {
        self.model().sel.count()
    }

    pub(super) fn line_of(&self, pos: Position) -> Line {
        self.doc().sci_line_from_position(pos)
    }

    pub fn set_rectangular_range(&self) {
        if !self.model().sel.is_rectangular() {
            return;
        }
        let rectangular = self.model().sel.rectangular_copy();
        let x_anchor = self.x_from_position(rectangular.anchor);
        let mut x_caret = self.x_from_position(self.model().sel.rectangular_copy().caret);
        // The first x may have prepared the styles and that may have told the host
        let rectangular = self.model().sel.rectangular_copy();
        if self.model().sel.sel_type == SelTypes::Thin {
            x_caret = x_anchor;
        }
        let line_anchor_rect = self.line_of(rectangular.anchor.position());
        let line_caret = self.line_of(rectangular.caret.position());
        let increment = if line_caret > line_anchor_rect { 1 } else { -1 };
        let mut surface = self.create_measurement_surface();
        let mut line = line_anchor_rect;
        while line != line_caret + increment {
            let mut range = SelectionRange::new(
                self.s_position_from_line_x_on(lend(&mut surface), line, x_caret),
                self.s_position_from_line_x_on(lend(&mut surface), line, x_anchor),
            );
            if !self.virtual_space_options.get().has(VirtualSpace::RectangularSelection) {
                range.clear_virtual_space();
            }
            let mut model = self.model_mut();
            if line == line_anchor_rect {
                model.sel.set_selection(range);
            } else {
                model.sel.add_selection_without_trim(range);
            }
            line += increment;
        }
    }

    pub fn thin_rectangular_range(&self) {
        if !self.model().sel.is_rectangular() {
            return;
        }
        {
            let sel = &mut self.model_mut().sel;
            sel.sel_type = SelTypes::Thin;
            let rectangular = sel.rectangular_copy();
            let last = *sel.range(sel.count() - 1);
            let first = *sel.range(0);
            *sel.rectangular() =
                if rectangular.caret < rectangular.anchor { SelectionRange::new(last.caret, first.anchor) } else { SelectionRange::new(last.anchor, first.caret) };
        }
        self.set_rectangular_range();
    }

    pub fn invalidate_selection(&self, new_main: SelectionRange, mut invalidate_whole_selection: bool) {
        let (first_affected, last_affected) = {
            let model = self.model();
            let sel = &model.sel;
            let range_main = *sel.range_main();
            if sel.count() > 1 || range_main.anchor != new_main.anchor || sel.is_rectangular() {
                invalidate_whole_selection = true;
            }
            let mut first_affected = range_main.start().position().min(new_main.start().position());
            // +1 for last_affected ensures caret repainted
            let mut last_affected = (new_main.caret.position() + 1).max(new_main.anchor.position()).max(range_main.end().position());
            if invalidate_whole_selection {
                for range in (0..sel.count()).map(|r| sel.range(r)) {
                    first_affected = first_affected.min(range.caret.position()).min(range.anchor.position());
                    last_affected = last_affected.max(range.caret.position() + 1).max(range.anchor.position());
                }
            }
            (first_affected, last_affected)
        };
        self.container_needs_update(Update::Selection);
        self.invalidate_range(first_affected, last_affected);
    }

    pub fn invalidate_whole_selection(&self) {
        self.invalidate_selection(self.range_main(), true);
    }

    /// For Line selection - the anchor and caret are always
    /// at the beginning and end of the region lines.
    pub fn line_selection_range(&self, current_pos: SelectionPosition, anchor: SelectionPosition) -> SelectionRange {
        let doc = self.doc();
        let start = |sp: SelectionPosition| SelectionPosition::at(doc.line_start_position(sp.position()));
        let end = |sp: SelectionPosition| SelectionPosition::at(doc.line_end_position(sp.position()));
        if current_pos > anchor { SelectionRange::new(end(current_pos), start(anchor)) } else { SelectionRange::new(start(current_pos), end(anchor)) }
    }

    /// What follows every change of the selection.
    fn selection_changed(&self, current_line: Line) {
        self.claim_selection();
        self.set_hover_indicator_position(self.current_position());

        if self.margin_view().highlight_delimiter.needs_drawing(current_line) {
            self.redraw_sel_margin();
        }
        self.queue_idle_work(WorkItems::UPDATE_UI, 0);
    }

    pub fn set_selection(&self, current_pos: impl Into<SelectionPosition>, anchor: impl Into<SelectionPosition>) {
        let current_pos = self.clamp_position_into_document(current_pos.into());
        let anchor = self.clamp_position_into_document(anchor.into());
        let current_line = self.line_of(current_pos.position());
        let mut range_new = SelectionRange::new(current_pos, anchor);
        if self.model().sel.sel_type == SelTypes::Lines {
            range_new = self.line_selection_range(current_pos, anchor);
        }
        if self.selection_count() > 1 || self.range_main() != range_new {
            self.invalidate_selection(range_new, false);
        }
        *self.model_mut().sel.range_main_mut() = range_new;
        self.set_rectangular_range();
        self.selection_changed(current_line);
    }

    /// Just move the caret on the main selection (`SetSelection` with one position).
    pub fn set_selection_caret(&self, current_pos: impl Into<SelectionPosition>) {
        let current_pos = self.clamp_position_into_document(current_pos.into());
        let current_line = self.line_of(current_pos.position());
        if self.selection_count() > 1 || self.range_main().caret != current_pos {
            self.invalidate_selection(SelectionRange::single(current_pos), false);
        }
        let sel_type = self.model().sel.sel_type;
        if self.model().sel.is_rectangular() {
            self.model_mut().sel.rectangular().caret = current_pos;
            self.set_rectangular_range();
        } else if sel_type == SelTypes::Lines {
            let range = self.line_selection_range(current_pos, self.range_main().anchor);
            *self.model_mut().sel.range_main_mut() = range;
        } else {
            self.model_mut().sel.range_main_mut().caret = current_pos;
        }
        self.selection_changed(current_line);
    }

    pub fn set_empty_selection(&self, current_pos: impl Into<SelectionPosition>) {
        let current_pos = current_pos.into();
        let current_line = self.line_of(current_pos.position());
        let range_new = SelectionRange::single(self.clamp_position_into_document(current_pos));
        if self.selection_count() > 1 || self.range_main() != range_new {
            self.invalidate_selection(range_new, false);
        }
        {
            let sel = &mut self.model_mut().sel;
            sel.clear();
            *sel.range_main_mut() = range_new;
        }
        self.set_rectangular_range();
        self.selection_changed(current_line);
    }

    pub fn set_selection_from_serialized(&self, serialized: &[u8]) -> EditorResult {
        let length = self.doc().length();
        let mut sel = Selection::from_serialized(serialized).map_err(|_| DocumentError::Failure(Status::BAD_ALLOC))?;
        sel.truncate(length);
        self.model_mut().sel = sel;
        self.set_rectangular_range();
        self.redraw();
        Ok(())
    }

    pub fn multiple_select_add(&self, add_number: AddNumber) -> EditorResult {
        let mut doc = self.doc();
        if self.selection_empty() || !self.multiple_selection.get() {
            // Select word at caret
            let start_word = doc.extend_word_select(self.current_position(), -1, true);
            let end_word = doc.extend_word_select(start_word, 1, true);
            self.trim_and_set_selection(end_word, start_word);
            return Ok(());
        }

        if !doc.has_case_folder() {
            doc.set_case_folder(Some(self.case_folder_for_encoding()));
        }

        let range_main = self.range_main();
        let range_main_selection = Range::new(range_main.start().position(), range_main.end().position());
        let selected_text = self.range_text(range_main_selection.start, range_main_selection.end);

        let target_range = self.target_range.get();
        let range_target = Range::new(target_range.start.position(), target_range.end.position());
        let mut search_ranges = Vec::new();
        // Search should be over the target range excluding the current selection so
        // may need to search 2 ranges, after the selection then before the selection.
        if range_target.overlaps(range_main_selection) {
            // Common case is that the selection is completely within the target but
            // may also have overlap at start or end.
            if range_main_selection.end < range_target.end {
                search_ranges.push(Range::new(range_main_selection.end, range_target.end));
            }
            if range_target.start < range_main_selection.start {
                search_ranges.push(Range::new(range_target.start, range_main_selection.start));
            }
        } else {
            // No overlap
            search_ranges.push(range_target);
        }

        for range in search_ranges {
            let mut search_start = range.start;
            loop {
                let mut length_found = selected_text.len() as Position;
                let pos = self.doc().find_text(search_start, range.end, &selected_text, self.search_flags.get(), &mut length_found)?;
                if pos < 0 {
                    break;
                }
                self.model_mut().sel.add_selection(SelectionRange::from_positions(pos + length_found, pos));
                self.container_needs_update(Update::Selection);
                self.scroll_range(self.range_main());
                self.redraw();
                if add_number == AddNumber::One {
                    return Ok(());
                }
                if pos + length_found == search_start {
                    // No way on: an empty match of a regular expression, only virtual space
                    // is selected, or the target is backwards. The original finds and selects
                    // the same again for ever.
                    break;
                }
                search_start = pos + length_found;
            }
        }
        Ok(())
    }

    pub fn range_contains_protected(&self, start: Position, end: Position) -> bool {
        let vs = self.vs();
        if !vs.protection_active() {
            return false;
        }
        let doc = self.doc();
        (start.min(end)..start.max(end)).any(|pos| vs.styles[doc.style_index_at(pos) as usize].is_protected())
    }

    pub fn selection_range_contains_protected(&self, range: &SelectionRange) -> bool {
        self.range_contains_protected(range.start().position(), range.end().position())
    }

    pub fn selection_contains_protected(&self) -> bool {
        (0..self.selection_count()).any(|r| self.selection_range_contains_protected(&self.range(r)))
    }

    /// Asks document to find a good position and then moves out of any invisible positions.
    pub fn move_position_outside_char(&self, pos: impl Into<SelectionPosition>, move_dir: Position, check_line_end: bool) -> SelectionPosition {
        let mut pos = pos.into();
        let doc = self.doc();
        let pos_moved = doc.move_position_outside_char(pos.position(), move_dir, check_line_end);
        if pos_moved != pos.position() {
            pos.set_position(pos_moved);
        }
        let vs = self.vs();
        if vs.protection_active() {
            let protected = |pos: Position| vs.styles[doc.style_index_at(pos) as usize].is_protected();
            if move_dir > 0 {
                if pos.position() > 0 && protected(pos.position() - 1) {
                    while pos.position() < doc.length() && protected(pos.position()) {
                        pos.add(1);
                    }
                }
            } else if move_dir < 0 && protected(pos.position()) {
                while pos.position() > 0 && protected(pos.position() - 1) {
                    pos.add(-1);
                }
            }
        }
        pos
    }

    pub fn moved_caret(&self, new_pos: SelectionPosition, previous_pos: SelectionPosition, ensure_visible: bool, policies: CaretPolicies) {
        let current_line = self.line_of(new_pos.position());
        if ensure_visible {
            // In case in need of wrapping to ensure display_from_doc works.
            if current_line >= self.wrap_pending.get().start && self.wrap_lines(WrapScope::All) {
                self.redraw();
            }
            let pos_drag = self.model().pos_drag;
            let range = SelectionRange::single(if pos_drag.is_valid() { pos_drag } else { new_pos });
            let new_xy = self.xy_scroll_to_make_visible(range, XYScrollOptions::ALL, policies);
            if previous_pos.is_valid() && new_xy.x_offset == self.model().x_offset {
                // simple vertical scroll then invalidate
                self.scroll_to(new_xy.top_line, true);
                self.invalidate_selection(SelectionRange::single(previous_pos), true);
            } else {
                self.set_xy_scroll(new_xy);
            }
        }

        self.show_caret_at_current_position();
        self.notify_caret_move();

        self.claim_selection();
        self.set_hover_indicator_position(self.current_position());
        self.queue_idle_work(WorkItems::UPDATE_UI, 0);

        if self.margin_view().highlight_delimiter.needs_drawing(current_line) {
            self.redraw_sel_margin();
        }
    }

    pub fn move_position_to(&self, new_pos: impl Into<SelectionPosition>, selt: SelTypes, ensure_visible: bool) {
        let (sp_caret, main_caret) = {
            let model = self.model();
            let single_empty = model.sel.count() == 1 && model.sel.empty();
            (if single_empty { model.sel.last() } else { SelectionPosition::at(INVALID_POSITION) }, model.sel.main_caret())
        };

        let new_pos = new_pos.into();
        let delta = new_pos.position() - main_caret;
        let new_pos = self.clamp_position_into_document(new_pos);
        let new_pos = self.move_position_outside_char(new_pos, delta, true);
        if !self.multiple_selection.get() && self.model().sel.is_rectangular() && selt == SelTypes::Stream {
            // Can't turn into multiple selection so clear additional selections
            self.invalidate_selection(SelectionRange::single(new_pos), true);
            self.model_mut().sel.drop_additional_ranges();
        }
        if !self.model().sel.is_rectangular() && selt == SelTypes::Rectangle {
            // Switching to rectangular
            self.invalidate_selection(self.range_main(), false);
            let sel = &mut self.model_mut().sel;
            let range_main = *sel.range_main();
            sel.clear();
            *sel.rectangular() = range_main;
        }
        if selt != SelTypes::None {
            self.model_mut().sel.sel_type = selt;
        }
        let move_extends = self.model().sel.move_extends();
        if selt != SelTypes::None || move_extends {
            self.set_selection_caret(new_pos);
        } else {
            self.set_empty_selection(new_pos);
        }

        self.moved_caret(new_pos, sp_caret, ensure_visible, self.caret_policies.get());
    }

    /// `MovePositionTo` with its default arguments.
    pub fn move_caret_to(&self, new_pos: impl Into<SelectionPosition>) {
        self.move_position_to(new_pos, SelTypes::None, true);
    }

    pub fn move_position_so_visible(&self, pos: impl Into<SelectionPosition>, move_dir: i32) -> SelectionPosition {
        let pos = self.clamp_position_into_document(pos.into());
        let pos = self.move_position_outside_char(pos, move_dir as Position, true);
        let doc = self.doc();
        let line_doc = doc.sci_line_from_position(pos.position());
        let model = self.model();
        if model.pcs.visible(line_doc) {
            return pos;
        }
        let line_display = model.pcs.display_from_doc(line_doc);
        let lines_displayed = model.pcs.lines_displayed();
        if move_dir > 0 {
            // line_display is already line before fold as lines in fold use display line of line after fold
            SelectionPosition::at(doc.line_start(model.pcs.doc_from_display(line_display.clamp(0, lines_displayed))))
        } else {
            SelectionPosition::at(doc.line_end(model.pcs.doc_from_display((line_display - 1).clamp(0, lines_displayed))))
        }
    }

    pub fn point_main_caret(&self) -> Point {
        self.location_from_position(self.range_main().caret)
    }

    /// Choose the x position that the caret will try to stick to
    /// as it moves up and down.
    pub fn set_last_x_chosen(&self) {
        let pt = self.point_main_caret();
        self.last_x_chosen.set(trunc_i32(pt.x).wrapping_add(self.model().x_offset));
    }

    // Selections for undo and redo

    pub fn remember_selection_for_undo(&self, index: i32) {
        let mut model = self.model_mut();
        model.ensure_model_state();
        if let Some(model_state) = model.model_state.clone() {
            model_state.remember_selection_for_undo(index, &model.sel);
            model.need_redo_remembered = true;
            // Remember selection at end of processing current message
        }
    }

    pub fn remember_selection_onto_stack(&self, index: i32) {
        let mut model = self.model_mut();
        model.ensure_model_state();
        // Don't remember selections inside a grouped sequence as can only
        // undo or redo to the start and end of the group.
        if let Some(model_state) = &model.model_state
            && !model.pdoc().after_undo_sequence_start()
        {
            model_state.remember_selection_onto_stack(index, self.top_line.get());
        }
    }

    pub fn remember_current_selection_for_redo_onto_stack(&self) {
        let mut model = self.model_mut();
        if model.need_redo_remembered && model.pdoc().undo_sequence_depth() == 0 {
            model.ensure_model_state();
            if let Some(model_state) = model.model_state.clone() {
                model_state.remember_selection_for_redo_onto_stack(model.pdoc().undo_current(), &model.sel, self.top_line.get());
                model.need_redo_remembered = false;
            }
        }
    }
}
