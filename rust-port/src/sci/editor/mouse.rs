// Rust port of the mouse, drag and drop, hotspots and timers of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::caret::XYScrollOptions;
use super::{CaretPolicies, CaretPolicySlop, DragDrop, Editor, EditorResult, SelectionText, TextUnit, TickReason, TICKER_INTERVAL, TICKER_TOLERANCE_FRACTION};
use crate::sci::document::{transform_line_ends, ForwardRange, UndoGroup};
use crate::sci::geometry::{trunc_i32, Point};
use crate::sci::indicator::Indicator;
use crate::sci::key_map::key_mod;
use crate::sci::platform_window::Cursor;
use crate::sci::scintilla_types::{CaretPolicy, CursorShape, MarginOption, Update, VirtualSpace, TIME_FOREVER};
use crate::sci::selection::{SelTypes, SelectionPosition, SelectionRange};
use crate::sci::surface::platform;
use crate::sci::{Position, INVALID_POSITION};

/// How long a drag outside the window waits before it scrolls again.
const AUTO_SCROLL_DELAY: i32 = 200;
/// `Timer::tickSize`.
const TICK_SIZE: i32 = 100;

fn close(pt1: Point, pt2: Point, threshold: Point) -> bool {
    let difference = pt2 - pt1;
    // Not the same as both being within the threshold when one of them is not a number
    !(difference.x.abs() > threshold.x || difference.y.abs() > threshold.y)
}

impl Editor {
    fn allow_virtual_space(&self, rectangular: bool) -> bool {
        self.virtual_space_options.get().has(if rectangular { VirtualSpace::RectangularSelection } else { VirtualSpace::UserAccessible })
    }

    /// `pos` moved out of characters towards where it came from, the main caret.
    fn move_outside_char_from_caret(&self, pos: SelectionPosition) -> SelectionPosition {
        self.move_position_outside_char(pos, self.current_position() - pos.position(), true)
    }

    // Dragging

    pub fn set_drag_position(&self, mut new_pos: SelectionPosition) {
        if new_pos.position() >= 0 {
            new_pos = self.move_position_outside_char(new_pos, 1, true);
            self.pos_drop.set(new_pos);
        }
        let pos_drag = self.model().pos_drag;
        if pos_drag != new_pos {
            let policy = |slop| CaretPolicySlop { policy: CaretPolicy::Slop | CaretPolicy::Strict | CaretPolicy::Even, slop };
            self.moved_caret(new_pos, pos_drag, true, CaretPolicies { x: policy(50), y: policy(2) });

            self.model_mut().caret.on = true;
            self.fine_ticker_cancel(TickReason::Caret);
            let caret = self.model().caret;
            if caret.active && caret.period > 0 && new_pos.position() < 0 {
                self.fine_ticker_start(TickReason::Caret, caret.period, caret.period / TICKER_TOLERANCE_FRACTION);
            }
            self.invalidate_caret();
            self.model_mut().pos_drag = new_pos;
            self.invalidate_caret();
        }
    }

    pub fn base_display_cursor(&self, cursor: Cursor) {
        let mode = self.cursor_mode.get();
        self.w_main.set_cursor(if mode == CursorShape::Normal { cursor } else { Cursor::from_shape(mode) });
    }

    pub fn base_drag_threshold(&self, pt_start: Point, pt_now: Point) -> bool {
        let pt_diff = pt_start - pt_now;
        pt_diff.x * pt_diff.x + pt_diff.y * pt_diff.y > 16.0
    }

    /// Always handled by subclasses.
    pub fn base_start_drag(&self) {}

    pub fn drop_at(&self, mut position: SelectionPosition, value: &[u8], moving: bool, rectangular: bool) -> EditorResult {
        if self.dragging() {
            self.drop_went_outside.set(false);
        }

        let position_was_in_selection = self.position_in_selection(position.position());
        let (sel_start, sel_end) = (self.selection_start(), self.selection_end());
        let position_on_edge_of_selection = position == sel_start || position == sel_end;

        if !self.dragging() || !position_was_in_selection || (position_on_edge_of_selection && !moving) {
            let _ug = UndoGroup::new(self.doc(), true);

            let mut position_after_deletion = position;
            if self.dragging() && moving {
                // Remove dragged out text
                if rectangular || self.model().sel.sel_type == SelTypes::Lines {
                    for range in self.model().sel.ranges_copy() {
                        if position >= range.start() {
                            let before = if position > range.end() { range.length() } else { SelectionRange::new(position, range.start()).length() };
                            position_after_deletion.add(-before);
                        }
                    }
                } else if position > sel_start {
                    position_after_deletion.add(-SelectionRange::new(sel_end, sel_start).length());
                }
                self.clear_selection();
            }
            position = position_after_deletion;

            let converted_text = transform_line_ends(value, self.doc().eol_mode);

            if rectangular {
                self.paste_rectangular(position, &converted_text)?;
                // Should try to select new rectangle but it may not be a rectangle now so just select the drop position
                self.set_empty_selection(position);
            } else {
                position = self.move_outside_char_from_caret(position);
                position = self.realize_virtual_space(position)?;
                let length_inserted = self.doc().insert_string(position.position(), &converted_text)?;
                if length_inserted > 0 {
                    let mut pos_after_insertion = position;
                    pos_after_insertion.add(length_inserted);
                    self.set_selection(pos_after_insertion, position);
                }
            }
        } else if self.dragging() {
            self.set_empty_selection(position);
        }
        Ok(())
    }

    // What is at a point

    /// Whether the given position is inside the selection.
    pub fn position_in_selection(&self, pos: Position) -> bool {
        let pos = self.move_outside_char_from_caret(SelectionPosition::at(pos)).position();
        self.model().sel.ranges_copy().iter().any(|range| range.contains(pos))
    }

    pub fn point_in_selection(&self, pt: Point) -> bool {
        let pos = self.s_position_from_location(pt, false, true, true);
        let pt_pos = self.location_from_position(pos);
        // Not when just before or just after the selection
        self.model().sel.ranges_copy().iter().any(|range| {
            range.contains_position(pos) && !(pos == range.start() && pt.x < pt_pos.x) && !(pos == range.end() && pt.x > pt_pos.x)
        })
    }

    /// The number of the range of the selection at a point.
    pub fn selection_from_point(&self, pt: Point) -> Option<usize> {
        // Prioritize checking inside non-empty selections since each character will be inside only 1
        let pos_char = self.s_position_from_location(pt, true, true, true);
        if let Some(r) = self.model().sel.ranges_copy().iter().position(|range| range.contains_character_position(pos_char)) {
            return Some(r);
        }

        // Then check if near empty selections as may be near more than 1
        let pos = self.s_position_from_location(pt, true, false, true);
        self.model().sel.ranges_copy().iter().position(|range| range.empty() && pos == range.caret)
    }

    /// Really means: "Point in a margin".
    pub fn point_in_sel_margin(&self, pt: Point) -> bool {
        let mut rc_sel_margin = self.get_client_rectangle();
        let pt_origin = self.get_visible_origin_in_main();
        let vs = self.vs();
        if vs.fixed_column_width <= 0 {
            return false;
        }
        rc_sel_margin.right = f64::from(vs.text_start - vs.left_margin_width);
        rc_sel_margin.left = f64::from(vs.text_start - vs.fixed_column_width);
        rc_sel_margin.move_by(0.0, -pt_origin.y);
        rc_sel_margin.contains_whole_pixel(pt)
    }

    pub fn get_margin_cursor(&self, pt: Point) -> Cursor {
        let mut x = 0;
        for margin in &self.vs().ms {
            if pt.x >= f64::from(x) && pt.x < f64::from(x + margin.width) {
                return Cursor::from_shape(margin.cursor);
            }
            x += margin.width;
        }
        Cursor::ReverseArrow
    }

    // Selecting with the mouse

    pub fn drop_selection(&self, part: usize) {
        self.model_mut().sel.drop_selection(part);
        self.container_needs_update(Update::Selection);
        self.redraw();
    }

    pub fn trim_and_set_selection(&self, current_pos: Position, anchor: Position) {
        self.model_mut().sel.trim_selection(SelectionRange::from_positions(current_pos, anchor));
        self.set_selection(current_pos, anchor);
    }

    pub fn line_selection(&self, line_current_pos: Position, line_anchor_pos: Position, whole_line: bool) {
        // The lower of the two ends includes its line
        let caret_after = line_anchor_pos <= line_current_pos;
        let (sel_current_pos, sel_anchor_pos) = if whole_line {
            let doc = self.doc();
            let line_current = doc.sci_line_from_position(line_current_pos);
            let line_anchor = doc.sci_line_from_position(line_anchor_pos);
            if caret_after {
                (doc.line_start(line_current + 1), doc.line_start(line_anchor))
            } else {
                (doc.line_start(line_current), doc.line_start(line_anchor + 1))
            }
        } else {
            let after_line = |pos| {
                let end = self.start_end_display_line(pos, false) + 1;
                self.doc().move_position_outside_char(end, 1, true)
            };
            if caret_after {
                let after = after_line(line_current_pos);
                (after, self.start_end_display_line(line_anchor_pos, true))
            } else {
                let start = self.start_end_display_line(line_current_pos, true);
                (start, after_line(line_anchor_pos))
            }
        };
        self.trim_and_set_selection(sel_current_pos, sel_anchor_pos);
    }

    pub fn word_selection(&self, mut pos: Position) {
        let doc = self.doc();
        let (anchor_start, anchor_end) = (self.word_select_anchor_start_pos.get(), self.word_select_anchor_end_pos.get());
        if pos < anchor_start {
            // Extend backward to the word containing pos.
            // Skip extend_word_select if the line is empty or if pos is after the last character.
            // This ensures that a series of empty lines isn't counted as a single "word".
            if !doc.is_line_end_position(pos) {
                pos = doc.extend_word_select(doc.move_position_outside_char(pos + 1, 1, true), -1, false);
            }
            self.trim_and_set_selection(pos, anchor_end);
        } else if pos > anchor_end {
            // Extend forward to the word containing the character to the left of pos.
            // Skip extend_word_select if the line is empty or if pos is the first position on the line.
            // This ensures that a series of empty lines isn't counted as a single "word".
            if pos > doc.line_start_position(pos) {
                pos = doc.extend_word_select(doc.move_position_outside_char(pos - 1, -1, true), 1, false);
            }
            self.trim_and_set_selection(pos, anchor_start);
        } else {
            // Select only the anchored word
            if pos >= self.original_anchor_pos.get() {
                self.trim_and_set_selection(anchor_end, anchor_start);
            } else {
                self.trim_and_set_selection(anchor_start, anchor_end);
            }
        }
    }

    // Moving the mouse

    pub fn dwell_end(&self, mouse_moved: bool) {
        self.ticks_to_dwell.set(if mouse_moved { self.dwell_delay.get() } else { TIME_FOREVER });
        if self.dwelling.get() && self.dwell_delay.get() < TIME_FOREVER {
            self.dwelling.set(false);
            self.notify_dwelling(self.pt_mouse_last.get(), false);
        }
        self.fine_ticker_cancel(TickReason::Dwell);
    }

    pub fn mouse_leave(&self) {
        self.clear_hot_spot_range();
        self.set_hover_indicator_position(INVALID_POSITION);
        if !self.have_mouse_capture() {
            self.pt_mouse_last.set(Point::new(-1.0, -1.0));
            self.dwell_end(true);
        }
    }

    /// What a click in the margin selects.
    fn margin_selection_unit(&self) -> TextUnit {
        if self.wrapping() && self.margin_options.get().has(MarginOption::SubLineSelect) { TextUnit::SubLine } else { TextUnit::WholeLine }
    }

    fn select_clicked_line(&self, line_current_pos: Position) {
        self.line_selection(line_current_pos, self.line_anchor_pos.get(), self.selection_unit.get() == TextUnit::WholeLine);
    }

    pub fn base_button_down_with_modifiers(&self, pt: Point, cur_time: u32, modifiers: i32) {
        self.set_hover_indicator_point(pt);
        self.pt_mouse_last.set(pt);
        let ctrl = modifiers & key_mod::CTRL != 0;
        let shift = modifiers & key_mod::SHIFT != 0;
        let alt = modifiers & key_mod::ALT != 0;
        let click_pos = self.s_position_from_location(pt, false, false, self.allow_virtual_space(alt));
        let new_pos = self.move_outside_char_from_caret(click_pos);
        let new_char_pos = self.move_position_outside_char(self.s_position_from_location(pt, false, true, false), -1, true);
        self.in_drag_drop.set(DragDrop::None);
        self.model_mut().sel.set_move_extends(false);

        if self.notify_margin_click(pt, modifiers) {
            return;
        }

        self.notify_indicator_click(true, new_pos.position(), modifiers);

        let multi_click = cur_time < self.last_click_time.get().wrapping_add(platform().double_click_time())
            && close(pt, self.last_click.get(), self.double_click_close_threshold.get());
        self.last_click_time.set(cur_time);
        self.last_click.set(pt);

        let in_sel_margin = self.point_in_sel_margin(pt);
        // In margin ctrl+(double)click should always select everything
        if ctrl && in_sel_margin {
            self.select_all();
            return;
        }
        if shift && !in_sel_margin {
            self.set_selection_caret(new_pos);
        }
        if multi_click {
            self.multiple_click(pt, modifiers, new_pos, new_char_pos, in_sel_margin);
        } else if in_sel_margin {
            self.click_in_margin(new_pos, shift);
        } else if !self.click_in_text(pt, modifiers, new_pos, new_char_pos) {
            return;
        }
        self.last_x_chosen.set(trunc_i32(pt.x).wrapping_add(self.model().x_offset));
        self.show_caret_at_current_position();
    }

    fn multiple_click(&self, pt: Point, modifiers: i32, new_pos: SelectionPosition, new_char_pos: SelectionPosition, in_sel_margin: bool) {
        self.change_mouse_capture(true);
        let ctrl = modifiers & key_mod::CTRL != 0;
        if !ctrl || !self.multiple_selection.get() || !matches!(self.selection_unit.get(), TextUnit::Character | TextUnit::Word) {
            self.set_empty_selection(new_pos.position());
        }
        let mut double_click = false;
        if in_sel_margin {
            // Inside margin selection type should be either SubLine or WholeLine.
            match self.selection_unit.get() {
                // If it is SubLine, we're inside a *double* click and word wrap is enabled,
                // so we switch to WholeLine in order to select whole line.
                TextUnit::SubLine => self.selection_unit.set(TextUnit::WholeLine),
                TextUnit::WholeLine => {}
                // If it is neither, reset selection type to line selection.
                _ => self.selection_unit.set(self.margin_selection_unit()),
            }
        } else {
            match self.selection_unit.get() {
                TextUnit::Character => {
                    self.selection_unit.set(TextUnit::Word);
                    double_click = true;
                }
                // Since we ended up here, we're inside a *triple* click, which should always select
                // whole line regardless of word wrap being enabled or not.
                TextUnit::Word => self.selection_unit.set(TextUnit::WholeLine),
                _ => {
                    self.selection_unit.set(TextUnit::Character);
                    self.original_anchor_pos.set(self.current_position());
                }
            }
        }

        match self.selection_unit.get() {
            TextUnit::Word => {
                let (start_word, end_word) = self.clicked_word(pt);
                self.word_select_anchor_start_pos.set(start_word);
                self.word_select_anchor_end_pos.set(end_word);
                self.word_select_initial_caret_pos.set(self.current_position());
                self.word_selection(self.word_select_initial_caret_pos.get());
            }
            TextUnit::SubLine | TextUnit::WholeLine => {
                self.line_anchor_pos.set(new_pos.position());
                self.select_clicked_line(new_pos.position());
            }
            TextUnit::Character => self.set_empty_selection(self.current_position()),
        }
        if double_click {
            self.notify_double_click(pt, modifiers);
            if self.position_is_hotspot(new_char_pos.position()) {
                self.notify_hot_spot_double_clicked(new_char_pos.position(), modifiers);
            }
        }
    }

    /// The ends of the double clicked word.
    fn clicked_word(&self, pt: Point) -> (Position, Position) {
        let original_anchor_pos = self.original_anchor_pos.get();
        let mut char_pos = original_anchor_pos;
        if self.current_position() == original_anchor_pos {
            char_pos = self.position_from_location(pt, false, true);
            char_pos = self.move_position_outside_char(char_pos, -1, true).position();
        }

        let doc = self.doc();
        if self.current_position() >= original_anchor_pos && !doc.is_line_end_position(char_pos) {
            let start_word = doc.extend_word_select(doc.move_position_outside_char(char_pos + 1, 1, true), -1, false);
            (start_word, doc.extend_word_select(char_pos, 1, false))
        } else if char_pos > doc.line_start_position(char_pos) {
            // Selecting backwards, or anchor beyond last character on line. In these cases,
            // we select the word containing the character to the *left* of the anchor.
            let start_word = doc.extend_word_select(char_pos, -1, false);
            (start_word, doc.extend_word_select(start_word, 1, false))
        } else {
            // Anchor at start of line; select nothing to begin with.
            (char_pos, char_pos)
        }
    }

    /// A single click in the margin.
    fn click_in_margin(&self, new_pos: SelectionPosition, shift: bool) {
        if self.model().sel.is_rectangular() || self.selection_count() > 1 {
            self.invalidate_whole_selection();
            self.model_mut().sel.clear();
        }
        self.model_mut().sel.sel_type = SelTypes::Stream;
        if shift {
            // Single shift+click in margin: select from line anchor to clicked line
            let (anchor, caret) = (self.model().sel.main_anchor(), self.current_position());
            self.line_anchor_pos.set(if anchor > caret { anchor - 1 } else { anchor });
            // Reset selection type if there is an empty selection.
            // This ensures that we don't end up stuck in previous selection mode, which is no longer valid.
            // Otherwise, if there's a non empty selection, reset selection type only if it differs from SubLine and WholeLine.
            // This ensures that we continue selecting in the same selection mode.
            if self.selection_empty() || !matches!(self.selection_unit.get(), TextUnit::SubLine | TextUnit::WholeLine) {
                self.selection_unit.set(self.margin_selection_unit());
            }
        } else {
            // Single click in margin: select WholeLine or only SubLine if word wrap is enabled
            self.line_anchor_pos.set(new_pos.position());
            self.selection_unit.set(self.margin_selection_unit());
        }
        self.select_clicked_line(new_pos.position());

        self.set_drag_position(SelectionPosition::at(INVALID_POSITION));
        self.change_mouse_capture(true);
    }

    /// A single click in the text. False when the click was used up by dropping a selection.
    fn click_in_text(&self, pt: Point, modifiers: i32, new_pos: SelectionPosition, new_char_pos: SelectionPosition) -> bool {
        let ctrl = modifiers & key_mod::CTRL != 0;
        let shift = modifiers & key_mod::SHIFT != 0;
        let alt = modifiers & key_mod::ALT != 0;
        if self.point_is_hotspot(pt) {
            self.notify_hot_spot_clicked(new_char_pos.position(), modifiers);
            self.hot_spot_click_pos.set(new_char_pos.position());
        }
        if !shift && let Some(selection_part) = self.selection_from_point(pt) {
            if self.multiple_selection.get() && ctrl {
                // Deselect
                if self.selection_count() > 1 {
                    self.drop_selection(selection_part);
                    // Completed: don't want any more processing of this click
                    return false;
                }
                // Switch to just the click position
                self.set_selection(new_pos, new_pos);
            }
            if self.drag_drop_enabled.get() && !self.range(selection_part).empty() {
                self.in_drag_drop.set(DragDrop::Initial);
            }
        }
        self.change_mouse_capture(true);
        if self.in_drag_drop.get() == DragDrop::Initial {
            return true;
        }
        self.set_drag_position(SelectionPosition::at(INVALID_POSITION));
        let sel_type = if alt { SelTypes::Rectangle } else { SelTypes::Stream };
        if !shift {
            let range = SelectionRange::single(new_pos);
            if ctrl && self.multiple_selection.get() {
                self.model_mut().sel.tentative_selection(range);
                self.invalidate_selection(range, true);
            } else {
                self.invalidate_selection(range, true);
                if self.selection_count() > 1 {
                    self.redraw();
                }
                if self.selection_count() > 1 || self.model().sel.sel_type != SelTypes::Stream {
                    self.model_mut().sel.clear();
                }
                self.model_mut().sel.sel_type = sel_type;
                self.set_selection(new_pos, new_pos);
            }
        }
        {
            let sel = &mut self.model_mut().sel;
            let mut anchor_current = new_pos;
            if shift {
                anchor_current = if sel.is_rectangular() { sel.rectangular_copy().anchor } else { sel.range_main().anchor };
            }
            sel.sel_type = sel_type;
            self.selection_unit.set(TextUnit::Character);
            self.original_anchor_pos.set(sel.main_caret());
            *sel.rectangular() = SelectionRange::new(new_pos, anchor_current);
        }
        self.set_rectangular_range();
        true
    }

    pub fn base_right_button_down_with_modifiers(&self, pt: Point, _cur_time: u32, modifiers: i32) {
        self.notify_margin_right_click(pt, modifiers);
    }

    // Hotspots and indicators

    pub fn position_is_hotspot(&self, position: Position) -> bool {
        let style = self.doc().style_index_at(position);
        self.vs().styles[style as usize].hotspot
    }

    pub fn point_is_hotspot(&self, pt: Point) -> bool {
        let pos = self.position_from_location(pt, true, true);
        pos != INVALID_POSITION && self.position_is_hotspot(pos)
    }

    pub fn set_hover_indicator_position(&self, position: Position) {
        let previous = self.model().hover_indicator_pos;
        let mut hover = INVALID_POSITION;
        {
            let vs = self.vs();
            if vs.indicators_dynamic && position != INVALID_POSITION {
                let doc = self.doc();
                let dynamic = |indicator: i32| vs.indicator(indicator).is_some_and(Indicator::is_dynamic) && doc.decorations.value_at(indicator, position) != 0;
                if doc.decorations.view().iter().any(|deco| dynamic(deco.indicator())) {
                    hover = position;
                }
            }
            self.model_mut().hover_indicator_pos = hover;
            if !vs.indicators_dynamic {
                return;
            }
        }
        if previous != hover {
            self.redraw();
        }
    }

    pub fn set_hover_indicator_point(&self, pt: Point) {
        let dynamic = self.vs().indicators_dynamic;
        self.set_hover_indicator_position(if dynamic { self.position_from_location(pt, true, true) } else { INVALID_POSITION });
    }

    pub fn clear_hot_spot_range(&self) {
        let hotspot = self.model().hotspot;
        if !hotspot.empty() {
            self.invalidate_forward_range(hotspot);
        }
        self.model_mut().hotspot = ForwardRange::default();
    }

    pub fn set_hot_spot_range(&self, pt: Point) {
        let pos = self.position_from_location(pt, false, true);

        // If we don't limit this to word characters then the
        // range can encompass more than the run range and then
        // the underline will not be drawn properly.
        let single_line = self.model().hotspot_single_line;
        let doc = self.doc();
        let hs_new = ForwardRange::new(doc.extend_style_range(pos, -1, single_line), doc.extend_style_range(pos, 1, single_line));

        // Only invalidate the range if the hotspot range has changed...
        let hotspot = self.model().hotspot;
        if hs_new != hotspot {
            if !hotspot.empty() {
                self.invalidate_forward_range(hotspot);
            }
            self.model_mut().hotspot = hs_new;
            self.invalidate_forward_range(hs_new);
        }
    }

    pub fn button_move_with_modifiers(&self, pt: Point, _cur_time: u32, modifiers: i32) {
        if self.pt_mouse_last.get() != pt {
            self.dwell_end(true);
        }

        let rectangular = self.model().sel.is_rectangular();
        let move_pos = self.s_position_from_location(pt, false, false, self.allow_virtual_space(rectangular));
        let move_pos = self.move_outside_char_from_caret(move_pos);

        if self.drag_drop_enabled.get() && self.in_drag_drop.get() == DragDrop::Initial {
            if self.drag_threshold(self.pt_mouse_last.get(), pt) {
                self.change_mouse_capture(false);
                self.set_drag_position(move_pos);
                if let Some(selected_text) = self.copy_selection_range(false) {
                    self.set_drag(selected_text);
                }
                self.start_drag();
            }
            return;
        }

        self.pt_mouse_last.set(pt);
        let mut rc_client = self.get_client_rectangle();
        let pt_origin = self.get_visible_origin_in_main();
        rc_client.move_by(0.0, -pt_origin.y);
        let dwell_delay = self.dwell_delay.get();
        if dwell_delay < TIME_FOREVER && rc_client.contains(pt) {
            self.fine_ticker_start(TickReason::Dwell, dwell_delay, dwell_delay / TICKER_TOLERANCE_FRACTION);
        }
        if self.have_mouse_capture() {
            // Slow down autoscrolling/selection
            self.auto_scroll_ticks_to_wait.update(|ticks| ticks - TICK_SIZE);
            if self.auto_scroll_ticks_to_wait.get() > 0 {
                return;
            }
            self.auto_scroll_ticks_to_wait.set(AUTO_SCROLL_DELAY);

            // Adjust selection
            if self.model().pos_drag.is_valid() {
                self.set_drag_position(move_pos);
            } else {
                self.extend_selection_to(move_pos, modifiers);
            }

            // Autoscroll
            let line_move = self.display_from_position(move_pos.position());
            if pt.y >= rc_client.bottom {
                self.scroll_to(line_move - self.lines_on_screen() + 1, true);
                self.redraw();
            } else if pt.y < rc_client.top {
                self.scroll_to(line_move, true);
                self.redraw();
            }
            self.ensure_caret_visible_with(XYScrollOptions { use_margin: false, vertical: false, horizontal: true });

            if !self.model().hotspot.empty() && !self.point_is_hotspot(pt) {
                self.clear_hot_spot_range();
            }

            let hot_spot_click_pos = self.hot_spot_click_pos.get();
            if hot_spot_click_pos != INVALID_POSITION && self.position_from_location(pt, true, true) != hot_spot_click_pos {
                if self.in_drag_drop.get() == DragDrop::None {
                    self.display_cursor(Cursor::Text);
                }
                self.hot_spot_click_pos.set(INVALID_POSITION);
            }
        } else {
            self.mouse_over(pt);
        }
    }

    /// Moves the caret end of the selection to where the mouse dragged it.
    fn extend_selection_to(&self, move_pos: SelectionPosition, modifiers: i32) {
        match self.selection_unit.get() {
            TextUnit::Character => {
                let range = SelectionRange::new(move_pos, self.range_main().anchor);
                let sel_type = self.model().sel.sel_type;
                if sel_type == SelTypes::Stream && modifiers & key_mod::ALT != 0 && self.mouse_selection_rectangular_switch.get() {
                    self.model_mut().sel.sel_type = SelTypes::Rectangle;
                }
                if self.model().sel.is_rectangular() {
                    self.model_mut().sel.rectangular().caret = move_pos;
                    self.set_selection(move_pos, range.anchor);
                } else if self.selection_count() > 1 {
                    self.invalidate_selection(self.range_main(), false);
                    self.model_mut().sel.tentative_selection(range);
                    self.invalidate_selection(range, true);
                } else {
                    self.set_selection(move_pos, range.anchor);
                }
            }
            TextUnit::Word => {
                // Continue selecting by word. When it didn't move there is no need to do
                // anything. Previously this case was lumped in with "Moved forward", but
                // that can be harmful in this case: a handler for the NotifyDoubleClick
                // re-adjusts the selection for a fancier definition of "word" (for
                // example, in Perl it is useful to include the leading '$', '%' or '@' on
                // variables for word selection). In this the button_move called via
                // tick_for for auto-scrolling could result in the fancier word selection
                // adjustment being unmade.
                if move_pos.position() != self.word_select_initial_caret_pos.get() {
                    self.word_select_initial_caret_pos.set(-1);
                    self.word_selection(move_pos.position());
                }
            }
            // Continue selecting by line
            TextUnit::SubLine | TextUnit::WholeLine => self.select_clicked_line(move_pos.position()),
        }
    }

    /// The cursor and the hover effects of a mouse without a button pressed.
    fn mouse_over(&self, pt: Point) {
        if self.vs().fixed_column_width > 0 && self.point_in_sel_margin(pt) {
            self.display_cursor(self.get_margin_cursor(pt));
            self.clear_hot_spot_range();
            self.set_hover_indicator_position(INVALID_POSITION);
            return; // No need to test for selection
        }
        // Display regular (drag) cursor over selection
        if self.drag_drop_enabled.get() && self.point_in_selection(pt) && !self.selection_empty() {
            self.display_cursor(Cursor::Arrow);
            self.set_hover_indicator_position(INVALID_POSITION);
            return;
        }
        self.set_hover_indicator_point(pt);
        if self.point_is_hotspot(pt) {
            self.display_cursor(Cursor::Hand);
            self.set_hot_spot_range(pt);
        } else {
            let over_indicator = self.model().hover_indicator_pos != INVALID_POSITION;
            self.display_cursor(if over_indicator { Cursor::Hand } else { Cursor::Text });
            self.clear_hot_spot_range();
        }
    }

    pub fn button_up_with_modifiers(&self, pt: Point, cur_time: u32, modifiers: i32) -> EditorResult {
        let rectangular = self.model().sel.is_rectangular();
        let new_pos = self.s_position_from_location(pt, false, false, self.allow_virtual_space(rectangular));
        if self.model().hover_indicator_pos != INVALID_POSITION {
            self.invalidate_range(new_pos.position(), new_pos.position() + 1);
        }
        let new_pos = self.move_outside_char_from_caret(new_pos);
        if self.in_drag_drop.get() == DragDrop::Initial {
            self.in_drag_drop.set(DragDrop::None);
            self.set_empty_selection(new_pos);
            self.selection_unit.set(TextUnit::Character);
            self.original_anchor_pos.set(self.current_position());
        }
        if self.hot_spot_click_pos.get() != INVALID_POSITION && self.point_is_hotspot(pt) {
            self.hot_spot_click_pos.set(INVALID_POSITION);
            let new_char_pos = self.move_position_outside_char(self.s_position_from_location(pt, false, true, false), -1, true);
            self.notify_hot_spot_release_click(new_char_pos.position(), modifiers & key_mod::CTRL);
        }
        if !self.have_mouse_capture() {
            return Ok(());
        }
        if self.point_in_sel_margin(pt) {
            self.display_cursor(self.get_margin_cursor(pt));
        } else {
            self.display_cursor(Cursor::Text);
            self.clear_hot_spot_range();
        }
        self.pt_mouse_last.set(pt);
        self.change_mouse_capture(false);
        self.notify_indicator_click(false, new_pos.position(), modifiers);
        if self.dragging() {
            // This is a backup version of text drop for when start_drag is not implemented for the platform.
            let drag = self.drag();
            self.drop_at(new_pos, drag.as_bytes(), modifiers & key_mod::CTRL == 0, drag.rectangular)?;
            self.set_drag(SelectionText::default());
            self.selection_unit.set(TextUnit::Character);
        } else {
            if self.selection_unit.get() == TextUnit::Character {
                if self.selection_count() > 1 {
                    let range = SelectionRange::new(new_pos, self.range(self.selection_count() - 1).anchor);
                    *self.model_mut().sel.range_main_mut() = range;
                    self.invalidate_whole_selection();
                } else {
                    self.set_selection(new_pos, self.range_main().anchor);
                }
            }
            self.model_mut().sel.commit_tentative();
        }
        self.set_rectangular_range();
        self.last_click_time.set(cur_time);
        self.last_click.set(pt);
        self.last_x_chosen.set(trunc_i32(pt.x).wrapping_add(self.model().x_offset));
        if self.model().sel.sel_type == SelTypes::Stream {
            self.set_last_x_chosen();
        }
        self.in_drag_drop.set(DragDrop::None);
        self.ensure_caret_visible_with(XYScrollOptions { use_margin: false, ..XYScrollOptions::ALL });
        Ok(())
    }

    // Timers

    pub fn base_tick_for(&self, reason: TickReason) {
        match reason {
            TickReason::Caret => {
                let active = {
                    let caret = &mut self.model_mut().caret;
                    caret.on = !caret.on;
                    caret.active
                };
                if active {
                    self.invalidate_caret();
                }
            }
            TickReason::Scroll => {
                // Auto scroll
                if self.have_mouse_capture() {
                    self.button_move_with_modifiers(self.pt_mouse_last.get(), 0, key_mod::NORM);
                } else {
                    // Capture cancelled so cancel timer
                    self.fine_ticker_cancel(TickReason::Scroll);
                }
            }
            TickReason::Widen => {
                self.set_scroll_bars();
                self.fine_ticker_cancel(TickReason::Widen);
            }
            TickReason::Dwell => {
                if !self.have_mouse_capture() && self.pt_mouse_last.get().y >= 0.0 {
                    self.dwelling.set(true);
                    self.notify_dwelling(self.pt_mouse_last.get(), true);
                }
                self.fine_ticker_cancel(TickReason::Dwell);
            }
            // Handled by subclass
            TickReason::Platform => {}
        }
    }

    /// The fine ticker is overridden by subclasses that support fine ticking.
    pub fn base_fine_ticker_running(&self, _reason: TickReason) -> bool {
        false
    }

    pub fn base_fine_ticker_start(&self, _reason: TickReason, _millis: i32, _tolerance: i32) {}

    pub fn base_fine_ticker_cancel(&self, _reason: TickReason) {}

    pub fn change_mouse_capture(&self, on: bool) {
        self.set_mouse_capture(on);
        // While mouse captured want timer to scroll automatically
        if on {
            self.fine_ticker_start(TickReason::Scroll, TICKER_INTERVAL, TICKER_INTERVAL / TICKER_TOLERANCE_FRACTION);
        } else {
            self.fine_ticker_cancel(TickReason::Scroll);
        }
    }

    pub fn set_focus_state(&self, focus_state: bool) {
        let changing = self.model().has_focus != focus_state;
        self.model_mut().has_focus = focus_state;
        if changing {
            self.redraw();
        }
        // Redrawing may have told the application, which may have changed it
        let has_focus = self.model().has_focus;
        self.notify_focus(has_focus);
        if !self.model().has_focus {
            self.cancel_modes();
        }
        self.show_caret_at_current_position();
    }
}
