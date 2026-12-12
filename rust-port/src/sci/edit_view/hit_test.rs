// Rust port of the functions of Scintilla's EditView.cxx that map between positions in
// the document and points in the window.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// `surface` is missing when the window is not there yet. The answers are then those that
// need no layout, as in the original, which still looks the line up in the cache.

use super::layout::{lock, update_bidi_data};
use super::{EditView, ModelView};
use crate::sci::document::Range;
use crate::sci::geometry::{trunc_i32, PRectangle, Point};
use crate::sci::position_cache::{PointDocument, PointEnd, Scope, ScreenLine};
use crate::sci::scintilla_types::flag_set;
use crate::sci::selection::SelectionPosition;
use crate::sci::surface::Surface;
use crate::sci::view_style::ViewStyle;
use crate::sci::{Line, Position, INVALID_POSITION};

impl EditView {
    #[allow(clippy::too_many_arguments, reason = "mirrors the original function")]
    pub fn location_from_position(
        &mut self,
        surface: Option<&mut dyn Surface>,
        model: &ModelView<'_>,
        pos: SelectionPosition,
        top_line: Line,
        vs: &ViewStyle,
        pe: PointEnd,
        rc_client: PRectangle,
    ) -> Point {
        if pos.position() == INVALID_POSITION {
            return Point::default();
        }
        let pdoc = model.pdoc();
        let mut line_doc = pdoc.sci_line_from_position(pos.position());
        let mut pos_line_start = pdoc.line_start(line_doc);
        if flag_set(pe.0, PointEnd::lineEnd.0) && (line_doc > 0) && (pos.position() == pos_line_start) {
            // Want point at end of first line
            line_doc -= 1;
            pos_line_start = pdoc.line_start(line_doc);
        }
        let line_visible = model.pcs.display_from_doc(line_doc);
        let line_visible_y = (line_visible - top_line).wrapping_mul(vs.line_height as Line) as f64;
        let pos_in_line = (pos.position() - pos_line_start) as i32;
        let text_left = f64::from(vs.text_start.wrapping_sub(model.x_offset));
        if (pos_in_line == 0) && (pos.virtual_space() == 0) {
            // Simple case at start of document line avoids expensive layout_line.
            return Point::new(text_left, line_visible_y);
        }
        let ll = self.retrieve_line_layout(line_doc, model);
        let Some(surface) = surface else {
            return Point::default();
        };
        let mut ll = lock(&ll);
        self.layout_line(model, surface, vs, &mut ll, model.wrap_width);
        let mut pt = ll.point_from_position(pos_in_line, vs.line_height, pe);
        pt.x += text_left;

        if model.bidirectional_enabled() {
            // Fill the line bidi data
            update_bidi_data(model, vs, &mut ll);

            // Find sub_line
            let sub_line = ll.sub_line_from_position(pos_in_line, pe);
            let caret_position = pos_in_line.wrapping_sub(ll.line_start(sub_line));

            // Get the point from current position
            let screen_line = ScreenLine::new(&ll, sub_line, vs, rc_client.right, self.tab_width_minimum_pixels);
            if let Some(mut sl_layout) = surface.layout(&screen_line) {
                pt.x = sl_layout.x_from_position(caret_position as usize) + text_left;
                pt.y = if pos_in_line >= ll.line_start(sub_line) { f64::from(sub_line.wrapping_mul(vs.line_height)) } else { 0.0 };
            }
        }
        pt.y += line_visible_y;
        pt.x += pos.virtual_space_width(vs.styles[ll.end_line_style() as usize].measurements.space_width);
        pt
    }

    pub fn range_display_line(&mut self, surface: Option<&mut dyn Surface>, model: &ModelView<'_>, line_visible: Line, vs: &ViewStyle) -> Range {
        let mut range_sub_line = Range::new(0, 0);
        if line_visible < 0 {
            return range_sub_line;
        }
        let line_doc = model.pcs.doc_from_display(line_visible);
        let position_line_start = model.pdoc().line_start(line_doc);
        let ll = self.retrieve_line_layout(line_doc, model);
        if let Some(surface) = surface {
            let mut ll = lock(&ll);
            self.layout_line(model, surface, vs, &mut ll, model.wrap_width);
            let sub_line = (line_visible - model.pcs.display_from_doc(line_doc)) as i32;
            if sub_line < ll.lines {
                range_sub_line = ll.sub_line_range(sub_line, Scope::VisibleOnly);
                if sub_line == ll.lines - 1 {
                    range_sub_line.end = model.pdoc().line_start(line_doc + 1) - position_line_start;
                }
            }
        }
        range_sub_line.start += position_line_start;
        range_sub_line.end += position_line_start;
        range_sub_line
    }

    #[allow(clippy::too_many_arguments, reason = "mirrors the original function")]
    pub fn s_position_from_location(
        &mut self,
        surface: Option<&mut dyn Surface>,
        model: &ModelView<'_>,
        mut pt: PointDocument,
        can_return_invalid: bool,
        char_position: bool,
        virtual_space: bool,
        vs: &ViewStyle,
        rc_client: PRectangle,
    ) -> SelectionPosition {
        let pdoc = model.pdoc();
        pt.x -= f64::from(vs.text_start);
        let mut visible_line = trunc_i32((pt.y / f64::from(vs.line_height)).floor()) as Line;
        if !can_return_invalid && (visible_line < 0) {
            visible_line = 0;
        }
        let line_doc = model.pcs.doc_from_display(visible_line);
        if can_return_invalid && (line_doc < 0) {
            return SelectionPosition::at(INVALID_POSITION);
        }
        if line_doc >= pdoc.lines_total() {
            return SelectionPosition::at(if can_return_invalid { INVALID_POSITION } else { pdoc.length() });
        }
        let pos_line_start = pdoc.line_start(line_doc);
        let ll = self.retrieve_line_layout(line_doc, model);
        if let Some(surface) = surface {
            let mut ll = lock(&ll);
            self.layout_line(model, surface, vs, &mut ll, model.wrap_width);
            let sub_line = (visible_line - model.pcs.display_from_doc(line_doc)) as i32;
            if sub_line < ll.lines {
                let range_sub_line = ll.sub_line_range(sub_line, Scope::VisibleOnly);
                let sub_line_start = ll.get_position(range_sub_line.start);
                if sub_line > 0 {
                    // Wrapped
                    pt.x -= ll.wrap_indent;
                }
                let mut position_in_line = None;
                if model.bidirectional_enabled() {
                    // Fill the line bidi data
                    update_bidi_data(model, vs, &mut ll);

                    let screen_line = ScreenLine::new(&ll, sub_line, vs, rc_client.right, self.tab_width_minimum_pixels);
                    position_in_line =
                        surface.layout(&screen_line).map(|mut sl_layout| sl_layout.position_from_x(pt.x, char_position) as Position + range_sub_line.start);
                }
                let position_in_line =
                    position_in_line.unwrap_or_else(|| ll.find_position_from_x(pt.x + sub_line_start, range_sub_line, char_position) as Position);
                if position_in_line < range_sub_line.end {
                    return SelectionPosition::at(pdoc.move_position_outside_char(position_in_line + pos_line_start, 1, true));
                }
                let x_end = ll.get_position(range_sub_line.end);
                if virtual_space {
                    let space_width = vs.styles[ll.end_line_style() as usize].measurements.space_width;
                    let space_offset = trunc_i32((pt.x + sub_line_start - x_end + (space_width / 2.0)) / space_width);
                    return SelectionPosition::new(range_sub_line.end + pos_line_start, space_offset as Position);
                }
                if !can_return_invalid {
                    return SelectionPosition::at(range_sub_line.end + pos_line_start);
                }
                if pt.x < (x_end - sub_line_start) {
                    return SelectionPosition::at(pdoc.move_position_outside_char(range_sub_line.end + pos_line_start, 1, true));
                }
            }
            if !can_return_invalid {
                return SelectionPosition::at(ll.num_chars_in_line as Position + pos_line_start);
            }
        }
        SelectionPosition::at(if can_return_invalid { INVALID_POSITION } else { pos_line_start })
    }

    /// Find the document position corresponding to an x coordinate on a particular document line.
    /// Ensure is between whole characters when document is in multi-byte or UTF-8 mode.
    /// This method is used for rectangular selections and does not work on wrapped lines.
    pub fn s_position_from_line_x(&mut self, surface: Option<&mut dyn Surface>, model: &ModelView<'_>, line_doc: Line, x: i32, vs: &ViewStyle) -> SelectionPosition {
        let ll = self.retrieve_line_layout(line_doc, model);
        let Some(surface) = surface else {
            return SelectionPosition::at(0);
        };
        let x = f64::from(x);
        let pos_line_start = model.pdoc().line_start(line_doc);
        let mut ll = lock(&ll);
        self.layout_line(model, surface, vs, &mut ll, model.wrap_width);
        let range_sub_line = ll.sub_line_range(0, Scope::VisibleOnly);
        let sub_line_start = ll.get_position(range_sub_line.start);
        let position_in_line = ll.find_position_from_x(x + sub_line_start, range_sub_line, false) as Position;
        if position_in_line < range_sub_line.end {
            return SelectionPosition::at(model.pdoc().move_position_outside_char(position_in_line + pos_line_start, 1, true));
        }
        let space_width = vs.styles[ll.end_line_style() as usize].measurements.space_width;
        let space_offset = trunc_i32((x + sub_line_start - ll.get_position(range_sub_line.end) + (space_width / 2.0)) / space_width);
        SelectionPosition::new(range_sub_line.end + pos_line_start, space_offset as Position)
    }

    pub fn display_from_position(&mut self, surface: Option<&mut dyn Surface>, model: &ModelView<'_>, pos: Position, vs: &ViewStyle) -> Line {
        let line_doc = model.pdoc().sci_line_from_position(pos);
        let mut line_display = model.pcs.display_from_doc(line_doc);
        let pos_in_line = pos - model.pdoc().line_start(line_doc);
        if pos_in_line == 0 {
            // Avoid expensive layout_line since first position on line is always on first display line.
            return line_display;
        }
        let ll = self.retrieve_line_layout(line_doc, model);
        if let Some(surface) = surface {
            let mut ll = lock(&ll);
            self.layout_line(model, surface, vs, &mut ll, model.wrap_width);
            line_display -= 1; // To make up for first increment ahead.
            line_display += (0..ll.lines).filter(|&sub_line| pos_in_line >= ll.line_start(sub_line) as Position).count() as Line;
        }
        line_display
    }

    pub fn start_end_display_line(&mut self, surface: Option<&mut dyn Surface>, model: &ModelView<'_>, pos: Position, start: bool, vs: &ViewStyle) -> Position {
        let pdoc = model.pdoc();
        let line = pdoc.sci_line_from_position(pos);
        let ll = self.retrieve_line_layout(line, model);
        let mut pos_ret = INVALID_POSITION;
        if let Some(surface) = surface {
            let pos_line_start = pdoc.line_start(line);
            let mut ll = lock(&ll);
            self.layout_line(model, surface, vs, &mut ll, model.wrap_width);
            let pos_in_line = pos - pos_line_start;
            if pos_in_line <= ll.num_chars_in_line as Position {
                for sub_line in 0..ll.lines {
                    let line_start = ll.line_start(sub_line) as Position;
                    let next_line_start = ll.line_start(sub_line + 1) as Position;
                    if (pos_in_line >= line_start) && (pos_in_line <= next_line_start) && (pos_in_line <= ll.num_chars_before_eol as Position) {
                        pos_ret = if start {
                            line_start + pos_line_start
                        } else if sub_line == ll.lines - 1 {
                            ll.num_chars_before_eol as Position + pos_line_start
                        } else {
                            pdoc.move_position_outside_char(next_line_start + pos_line_start - 1, -1, false)
                        };
                    }
                }
            }
        }
        pos_ret
    }
}
