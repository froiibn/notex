// Rust port of the caret movement commands of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{lend, Editor, EditorResult, Message};
use crate::sci::document::{Range, UndoGroup};
use crate::sci::edit_view::ModelView;
use crate::sci::geometry::{trunc_i32, Point};
use crate::sci::scintilla_types::{AnnotationVisible, VirtualSpace};
use crate::sci::selection::{SelTypes, SelectionPosition, SelectionRange};
use crate::sci::{Line, Position, INVALID_POSITION};

/// The message that extends the selection where `message` moves the caret.
fn with_extends(message: Message) -> Message {
    match message {
        Message::CharLeft => Message::CharLeftExtend,
        Message::CharRight => Message::CharRightExtend,
        Message::WordLeft => Message::WordLeftExtend,
        Message::WordRight => Message::WordRightExtend,
        Message::WordLeftEnd => Message::WordLeftEndExtend,
        Message::WordRightEnd => Message::WordRightEndExtend,
        Message::WordPartLeft => Message::WordPartLeftExtend,
        Message::WordPartRight => Message::WordPartRightExtend,
        Message::Home => Message::HomeExtend,
        Message::HomeDisplay => Message::HomeDisplayExtend,
        Message::HomeWrap => Message::HomeWrapExtend,
        Message::VCHome => Message::VCHomeExtend,
        Message::VCHomeDisplay => Message::VCHomeDisplayExtend,
        Message::VCHomeWrap => Message::VCHomeWrapExtend,
        Message::LineEnd => Message::LineEndExtend,
        Message::LineEndDisplay => Message::LineEndDisplayExtend,
        Message::LineEndWrap => Message::LineEndWrapExtend,
        _ => message,
    }
}

fn goes_back(message: Message) -> bool {
    matches!(
        message,
        Message::CharLeft
            | Message::CharLeftExtend
            | Message::CharLeftRectExtend
            | Message::WordLeft
            | Message::WordLeftExtend
            | Message::WordLeftEnd
            | Message::WordLeftEndExtend
            | Message::WordPartLeft
            | Message::WordPartLeftExtend
            | Message::Home
            | Message::HomeExtend
            | Message::HomeDisplay
            | Message::HomeDisplayExtend
            | Message::HomeWrap
            | Message::HomeWrapExtend
            // VCHome* mostly goes back
            | Message::VCHome
            | Message::VCHomeExtend
            | Message::VCHomeDisplay
            | Message::VCHomeDisplayExtend
            | Message::VCHomeWrap
            | Message::VCHomeWrapExtend
    )
}

fn is_rect_extend(message: Message, is_rect_move_extends: bool) -> bool {
    match message {
        Message::CharLeftRectExtend
        | Message::CharRightRectExtend
        | Message::HomeRectExtend
        | Message::VCHomeRectExtend
        | Message::LineEndRectExtend => true,
        // Handle SetSelectionMode(SelectionMode::Rectangle) and subsequent movements.
        Message::CharLeftExtend | Message::CharRightExtend | Message::HomeExtend | Message::VCHomeExtend | Message::LineEndExtend => is_rect_move_extends,
        _ => false,
    }
}

impl Editor {
    /// Force scroll and keep position relative to top of window.
    ///
    /// If stuttered and not already at first/last row, move to first/last row of window.
    /// If stuttered and already at first/last row, scroll as normal.
    pub fn page_move(&self, direction: i32, selt: SelTypes, stuttered: bool) {
        let current_line = self.line_of(self.current_position());
        // Finding a position may prepare styles, and the application may then change this
        let slop = || self.caret_policies.get().y.slop;
        let point = |y: i32| Point::from_ints(self.last_x_chosen.get().wrapping_sub(self.model().x_offset), y);
        // The height of a number of lines, which finding a position may change by
        // preparing the styles
        let height = |lines: i32| self.vs().line_height.wrapping_mul(lines);
        let page = || self.lines_to_scroll() as i32;
        let top_stutter_line = self.top_line.get() + slop() as Line;
        let bottom = self.position_from_location(point(height(direction.wrapping_mul(page()))), false, false);
        let bottom_stutter_line = self.line_of(bottom) - slop() as Line - 1;

        let (top_line_new, y) = if stuttered && direction < 0 && current_line > top_stutter_line {
            (self.top_line.get(), height(slop()))
        } else if stuttered && direction > 0 && current_line < bottom_stutter_line {
            (self.top_line.get(), height(page().wrapping_sub(slop())))
        } else {
            let pt = self.location_from_position(self.current_position());
            let top_line_new = (self.top_line.get() + direction as Line * self.lines_to_scroll()).clamp(0, self.max_scroll_pos());
            (top_line_new, trunc_i32(pt.y).wrapping_add(height(direction.wrapping_mul(page()))))
        };
        let new_pos = self.s_position_from_location(point(y), false, false, self.user_virtual_space());

        if top_line_new != self.top_line.get() {
            self.set_top_line(top_line_new);
            self.move_position_to(new_pos, selt, true);
            self.set_vertical_scroll_pos();
            self.redraw();
        } else {
            self.move_position_to(new_pos, selt, true);
        }
    }

    /// The position a line above or below, at `last_x` or where `start` is when negative.
    pub fn position_up_or_down(&self, sp_start: SelectionPosition, direction: i32, last_x: i32) -> SelectionPosition {
        let pt = self.location_from_position(sp_start);
        let mut skip_lines = 0;

        if self.vs().annotation_visible != AnnotationVisible::Hidden {
            let line_doc = self.line_of(sp_start.position());
            let pt_start_line = self.location_from_position(self.doc().line_start(line_doc));
            let doc = self.doc();
            let model = self.model();
            let sub_line = trunc_i32(pt.y - pt_start_line.y) / self.vs().line_height;

            if direction < 0 && sub_line == 0 {
                let line_display = model.pcs.display_from_doc(line_doc);
                if line_display > 0 {
                    skip_lines = doc.annotation_lines(model.pcs.doc_from_display(line_display - 1));
                }
            } else if direction > 0 && sub_line >= model.pcs.height(line_doc) - 1 - doc.annotation_lines(line_doc) {
                skip_lines = doc.annotation_lines(line_doc);
            }
        }

        let new_y = pt.y as Line + ((1 + skip_lines) * direction * self.vs().line_height) as Line;
        let x_offset = self.model().x_offset;
        let last_x = if last_x < 0 { trunc_i32(pt.x).wrapping_add(x_offset) } else { last_x };
        let pt_wanted = Point::from_ints(last_x.wrapping_sub(x_offset), new_y as i32);
        let mut pos_new = self.s_position_from_location(pt_wanted, false, false, self.user_virtual_space());

        // Line wrapping may lead to a location on the same line, so seek back if that is the
        // case. There is an equivalent case when moving down which skips over a line.
        if direction < 0 || (direction > 0 && pos_new.position() != self.doc().length()) {
            let seek_back = |pos: SelectionPosition| {
                let pt_new = self.location_from_position(pos.position());
                if direction < 0 { pos.position() > 0 && pt.y == pt_new.y } else { pos.position() > sp_start.position() && pt_new.y > new_y as f64 }
            };
            while seek_back(pos_new) {
                pos_new.add(-1);
                pos_new.set_virtual_space(0);
            }
        }
        pos_new
    }

    pub fn cursor_up_or_down(&self, direction: i32, mut selt: SelTypes) {
        let rectangular = self.model().sel.is_rectangular();
        if selt == SelTypes::None && self.model().sel.move_extends() {
            selt = if rectangular { SelTypes::Rectangle } else { SelTypes::Stream };
        }
        let mut caret_to_use = self.range_main().caret;
        if rectangular {
            let model = self.model();
            let limits = model.sel.limits();
            caret_to_use = if selt != SelTypes::None {
                model.sel.rectangular_copy().caret
            } else if direction > 0 {
                limits.end
            } else {
                limits.start
            };
        }
        // Read when they are used, for a notification may change them
        let policies = || self.caret_policies.get();
        let moved = |from, last_x| self.move_position_so_visible(self.position_up_or_down(from, direction, last_x), direction);
        if selt == SelTypes::Rectangle {
            let range_base = if rectangular { self.model().sel.rectangular_copy() } else { self.range_main() };
            if !rectangular {
                self.invalidate_whole_selection();
                self.model_mut().sel.drop_additional_ranges();
            }
            let pos_new = moved(caret_to_use, self.last_x_chosen.get());
            {
                let sel = &mut self.model_mut().sel;
                sel.sel_type = SelTypes::Rectangle;
                *sel.rectangular() = SelectionRange::new(pos_new, range_base.anchor);
            }
            self.set_rectangular_range();
            self.moved_caret(pos_new, caret_to_use, true, policies());
        } else if self.model().sel.sel_type == SelTypes::Lines && self.model().sel.move_extends() {
            // Calculate new caret position and set the selection, which will ensure whole lines are selected.
            let pos_new = moved(caret_to_use, -1);
            self.set_selection(pos_new, self.range_main().anchor);
        } else {
            self.invalidate_whole_selection();
            if !self.additional_selection_typing.get() || rectangular {
                self.model_mut().sel.drop_additional_ranges();
            }
            self.model_mut().sel.sel_type = SelTypes::Stream;
            let mut r = 0;
            while r < self.selection_count() {
                let last_x = if r == self.model().sel.main() { self.last_x_chosen.get() } else { -1 };
                let pos_new = moved(self.range(r).caret, last_x);
                let anchor = if selt == SelTypes::Stream { self.range(r).anchor } else { pos_new };
                self.set_range(r, SelectionRange::new(pos_new, anchor));
                r += 1;
            }
            self.model_mut().sel.remove_duplicates();
            self.moved_caret(self.range_main().caret, caret_to_use, true, policies());
        }
    }

    pub fn para_up_or_down(&self, direction: i32, selt: SelTypes) {
        // An application may put the caret back once or twice
        const IDLE_MOVES: i32 = 8;
        let mut idle_moves = 0;
        let saved_pos = self.current_position();
        loop {
            let caret = self.current_position();
            let target = if direction > 0 { self.doc().para_down(caret) } else { self.doc().para_up(caret) };
            self.move_position_to(target, selt, true);
            let line_doc = self.line_of(self.current_position());
            if self.model().pcs.visible(line_doc) {
                break;
            }
            if direction > 0 && self.current_position() >= self.doc().length() {
                if selt == SelTypes::None {
                    self.move_caret_to(self.doc().line_end_position(saved_pos));
                }
                break;
            }
            idle_moves = if self.current_position() == caret { idle_moves + 1 } else { 0 };
            if idle_moves == IDLE_MOVES {
                // Where the start of the document is hidden the original never ends
                break;
            }
        }
    }

    // Display lines

    pub fn range_display_line(&self, line_visible: Line) -> Range {
        self.refresh_style_data();
        let mut surface = self.create_measurement_surface();
        let model = self.model();
        self.view_mut().range_display_line(lend(&mut surface), &ModelView::new(&model, self), line_visible, &self.vs())
    }

    pub fn start_end_display_line(&self, pos: Position, start: bool) -> Position {
        self.refresh_style_data();
        let mut surface = self.create_measurement_surface();
        let model = self.model();
        let pos_ret = self.view_mut().start_end_display_line(lend(&mut surface), &ModelView::new(&model, self), pos, start, &self.vs());
        if pos_ret == INVALID_POSITION { pos } else { pos_ret }
    }

    fn home_wrap_position(&self, position: Position) -> Position {
        let view_line_start = self.start_end_display_line(position, true);
        let home_pos = self.move_position_so_visible(view_line_start, -1).position();
        if position <= home_pos { self.doc().line_start_position(position) } else { home_pos }
    }

    fn vc_home_display_position(&self, position: Position) -> Position {
        let home_pos = self.doc().vc_home_position(position);
        home_pos.max(self.start_end_display_line(position, true))
    }

    fn vc_home_wrap_position(&self, position: Position) -> Position {
        let home_pos = self.doc().vc_home_position(position);
        let view_line_start = self.start_end_display_line(position, true);
        if view_line_start < position && view_line_start > home_pos { view_line_start } else { home_pos }
    }

    fn line_end_wrap_position(&self, position: Position) -> Position {
        let end_pos = self.start_end_display_line(position, false);
        let real_end_pos = self.doc().line_end_position(position);
        // if moved past visible EOLs or at end of display line already
        if end_pos > real_end_pos || position >= end_pos { real_end_pos } else { end_pos }
    }

    // Horizontal movement

    fn position_move(&self, message: Message, mut sp_caret: SelectionPosition) -> SelectionPosition {
        let position = sp_caret.position();
        let doc = self.doc();
        SelectionPosition::at(match message {
            Message::CharLeft | Message::CharLeftExtend => {
                if sp_caret.virtual_space() != 0 {
                    sp_caret.add_virtual_space(-1);
                } else if !self.virtual_space_options.get().has(VirtualSpace::NoWrapLineStart) || !doc.is_line_start_position(position) {
                    sp_caret.add(-1);
                }
                return sp_caret;
            }
            Message::CharRight | Message::CharRightExtend => {
                if self.user_virtual_space() && doc.is_line_end_position(position) {
                    sp_caret.add_virtual_space(1);
                } else {
                    sp_caret.add(1);
                }
                return sp_caret;
            }
            Message::WordLeft | Message::WordLeftExtend => doc.next_word_start(position, -1),
            Message::WordRight | Message::WordRightExtend => doc.next_word_start(position, 1),
            Message::WordLeftEnd | Message::WordLeftEndExtend => doc.next_word_end(position, -1),
            Message::WordRightEnd | Message::WordRightEndExtend => doc.next_word_end(position, 1),
            Message::WordPartLeft | Message::WordPartLeftExtend => doc.word_part_left(position),
            Message::WordPartRight | Message::WordPartRightExtend => doc.word_part_right(position),
            Message::Home | Message::HomeExtend => doc.line_start_position(position),
            Message::HomeDisplay | Message::HomeDisplayExtend => self.start_end_display_line(position, true),
            Message::HomeWrap | Message::HomeWrapExtend => self.home_wrap_position(position),
            // VCHome alternates between beginning of line and beginning of text so may move back or forwards
            Message::VCHome | Message::VCHomeExtend => doc.vc_home_position(position),
            Message::VCHomeDisplay | Message::VCHomeDisplayExtend => self.vc_home_display_position(position),
            Message::VCHomeWrap | Message::VCHomeWrapExtend => self.vc_home_wrap_position(position),
            Message::LineEnd | Message::LineEndExtend => doc.line_end_position(position),
            Message::LineEndDisplay | Message::LineEndDisplayExtend => self.start_end_display_line(position, false),
            Message::LineEndWrap | Message::LineEndWrapExtend => self.line_end_wrap_position(position),
            // The rectangular messages are not for single ranges
            _ => return sp_caret,
        })
    }

    fn selection_move(&self, message: Message, r: usize) -> SelectionRange {
        let sp_caret_start = self.range(r).caret;
        let sp_caret_moved = self.position_move(message, sp_caret_start);

        let direction_move = if sp_caret_moved < sp_caret_start { -1 } else { 1 };
        let sp_caret = self.move_position_so_visible(sp_caret_moved, direction_move);
        let range = self.range(r);

        // Handle move versus extend, and special behaviour for non-empty left/right
        match message {
            Message::CharLeft | Message::CharRight => SelectionRange::single(if range.empty() {
                sp_caret
            } else if message == Message::CharLeft {
                range.start()
            } else {
                range.end()
            }),
            Message::WordLeft
            | Message::WordRight
            | Message::WordLeftEnd
            | Message::WordRightEnd
            | Message::WordPartLeft
            | Message::WordPartRight
            | Message::Home
            | Message::HomeDisplay
            | Message::HomeWrap
            | Message::VCHome
            | Message::VCHomeDisplay
            | Message::VCHomeWrap
            | Message::LineEnd
            | Message::LineEndDisplay
            | Message::LineEndWrap => SelectionRange::single(sp_caret),
            // All remaining cases are *Extend
            _ => {
                let range_new = SelectionRange::new(sp_caret, range.anchor);
                self.model_mut().sel.trim_other_selections(r, range_new);
                range_new
            }
        }
    }

    /// Moves the caret end of a rectangular selection.
    fn rectangular_move(&self, message: Message) {
        let range_base = {
            let sel = &mut self.model_mut().sel;
            if sel.is_rectangular() {
                sel.rectangular_copy()
            } else {
                let range_main = *sel.range_main();
                sel.drop_additional_ranges();
                range_main
            }
        };
        // Will change to rectangular if not currently rectangular
        let mut sp_caret = range_base.caret;
        let position = sp_caret.position();
        let doc = self.doc();
        // The plain *Extend only when the selection is rectangular and moves extend it
        match message {
            Message::CharLeftRectExtend | Message::CharLeftExtend => {
                if doc.is_line_end_position(position) && sp_caret.virtual_space() != 0 {
                    sp_caret.set_virtual_space(sp_caret.virtual_space() - 1);
                } else if !self.virtual_space_options.get().has(VirtualSpace::NoWrapLineStart) || !doc.is_line_start_position(position) {
                    sp_caret = SelectionPosition::at(position - 1);
                }
            }
            Message::CharRightRectExtend | Message::CharRightExtend => {
                if self.virtual_space_options.get().has(VirtualSpace::RectangularSelection) && doc.is_line_end_position(self.current_position()) {
                    sp_caret.set_virtual_space(sp_caret.virtual_space() + 1);
                } else {
                    sp_caret = SelectionPosition::at(position + 1);
                }
            }
            Message::HomeRectExtend | Message::HomeExtend => sp_caret = SelectionPosition::at(doc.line_start_position(position)),
            Message::VCHomeRectExtend | Message::VCHomeExtend => sp_caret = SelectionPosition::at(doc.vc_home_position(position)),
            Message::LineEndRectExtend | Message::LineEndExtend => sp_caret = SelectionPosition::at(doc.line_end_position(position)),
            _ => {}
        }
        let direction_move = if sp_caret < range_base.caret { -1 } else { 1 };
        let sp_caret = self.move_position_so_visible(sp_caret, direction_move);
        {
            let sel = &mut self.model_mut().sel;
            sel.sel_type = SelTypes::Rectangle;
            *sel.rectangular() = SelectionRange::new(sp_caret, range_base.anchor);
        }
        self.set_rectangular_range();
    }

    pub(super) fn horizontal_move(&self, mut message: Message) -> i32 {
        if self.model().sel.sel_type == SelTypes::Lines {
            return 0; // horizontal moves with line selection have no effect
        }
        if self.model().sel.move_extends() {
            message = with_extends(message);
        }

        let rectangular = self.model().sel.is_rectangular();
        if !self.multiple_selection.get() && !rectangular {
            // Simplify selection down to 1
            let range_main = self.range_main();
            self.model_mut().sel.set_selection(range_main);
        }

        // Invalidate each of the current selections
        self.invalidate_whole_selection();

        let rect_move_extends = rectangular && self.model().sel.move_extends();
        if is_rect_extend(message, rect_move_extends) {
            self.rectangular_move(message);
        } else if rectangular {
            // Not a rectangular extension so switch to stream.
            let limits = self.model().sel.limits();
            let mut sel_at_limit = if goes_back(message) { limits.start } else { limits.end };
            let doc = self.doc();
            match message {
                Message::Home => sel_at_limit = SelectionPosition::at(doc.line_start_position(sel_at_limit.position())),
                Message::VCHome => sel_at_limit = SelectionPosition::at(doc.vc_home_position(sel_at_limit.position())),
                Message::LineEnd => sel_at_limit = SelectionPosition::at(doc.line_end_position(sel_at_limit.position())),
                _ => {}
            }
            let sel = &mut self.model_mut().sel;
            sel.sel_type = SelTypes::Stream;
            sel.set_selection(SelectionRange::single(sel_at_limit));
        } else {
            if !self.additional_selection_typing.get() {
                self.invalidate_whole_selection();
                self.model_mut().sel.drop_additional_ranges();
            }
            let mut r = 0;
            while r < self.selection_count() {
                let range = self.selection_move(message, r);
                self.set_range(r, range);
                r += 1;
            }
        }

        self.after_horizontal_move();
        0
    }

    fn after_horizontal_move(&self) {
        self.model_mut().sel.remove_duplicates();

        self.moved_caret(self.range_main().caret, SelectionPosition::at(INVALID_POSITION), true, self.caret_policies.get());

        // Invalidate the new state of the selection
        self.invalidate_whole_selection();

        self.set_last_x_chosen();
        // Need the line moving and so forth from move_position_to
    }

    pub(super) fn del_word_or_line(&self, message: Message) -> EditorResult<i32> {
        // Virtual space may be realised for DelWordRight or DelWordRightEnd
        // which means 2 actions so wrap in an undo group.

        // Rightwards and leftwards deletions differ in treatment of virtual space.
        // Clear virtual space for leftwards, realise for rightwards.
        let leftwards = matches!(message, Message::DelWordLeft | Message::DelLineLeft);

        if !self.additional_selection_typing.get() {
            self.invalidate_whole_selection();
            self.model_mut().sel.drop_additional_ranges();
        }

        let _ug = UndoGroup::new(self.doc(), self.selection_count() > 1 || !leftwards);

        let mut r = 0;
        while r < self.selection_count() {
            if leftwards {
                // Delete to the left so first clear the virtual space.
                self.with_range(r, SelectionRange::clear_virtual_space);
            } else {
                // Delete to the right so first realise the virtual space.
                let caret = self.realize_virtual_space_of_caret(r)?;
                self.set_range(r, SelectionRange::single(caret));
            }

            let mut doc = self.doc();
            let caret = self.range(r).caret.position();
            let (start, end) = match message {
                Message::DelWordLeft => (doc.next_word_start(caret, -1), caret),
                Message::DelWordRight => (caret, doc.next_word_start(caret, 1)),
                Message::DelWordRightEnd => (caret, doc.next_word_end(caret, 1)),
                Message::DelLineLeft => (doc.line_start_position(caret), caret),
                _ => (caret, doc.line_end_position(caret)),
            };
            if !self.range_contains_protected(start, end) {
                doc.delete_chars(start, end - start);
            }
            r += 1;
        }

        // May need something stronger here: can selections overlap at this point?
        self.after_horizontal_move();
        Ok(0)
    }
}
