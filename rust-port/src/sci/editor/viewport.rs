// Rust port of the window geometry, redrawing and style preparation of Scintilla's
// Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{Editor, PaintState};
use crate::sci::document::{ForwardRange, Range};
use crate::sci::edit_model::EditModelViewport;
use crate::sci::edit_view::ModelView;
use crate::sci::geometry::{trunc_i32, PRectangle, Point};
use crate::sci::position_cache::{PointDocument, PointEnd, ValidLevel};
use crate::sci::scintilla_types::{Technology, Update};
use crate::sci::selection::SelectionPosition;
use crate::sci::surface::{Surface, SurfaceId};
use crate::sci::{Line, Position, INVALID_POSITION};

/// The viewport the views ask about. Asked while the model is borrowed, so none of these
/// may read it.
impl EditModelViewport for Editor {
    fn top_line_of_main(&self) -> Line {
        self.top_line_of_main()
    }
    fn get_visible_origin_in_main(&self) -> Point {
        self.get_visible_origin_in_main()
    }
    fn lines_on_screen(&self) -> Line {
        self.lines_on_screen()
    }
}

impl Editor {
    pub fn base_finalise(&self) {
        self.set_idle(false);
        self.cancel_modes();
    }

    pub fn set_representations(&self) {
        let code_page = self.doc().dbcs_code_page;
        self.model_mut().reprs.set_default_representations(code_page);
    }

    pub fn drop_graphics(&self) {
        self.margin_view_mut().drop_graphics();
        self.view_mut().drop_graphics();
    }

    pub fn invalidate_style_data(&self) {
        self.styles_valid.set(false);
        self.vs_mut().technology = self.technology.get();
        self.drop_graphics();
        let mut view = self.view_mut();
        view.llc.invalidate(ValidLevel::Invalid);
        view.pos_cache.clear();
    }

    pub fn invalidate_style_redraw(&self) {
        self.need_wrapping_all();
        self.invalidate_style_data();
        self.redraw();
    }

    pub fn refresh_style_data(&self) {
        if !self.styles_valid.get() {
            self.styles_valid.set(true);
            if let Some(mut surface) = self.create_measurement_surface() {
                let tab_in_chars = self.doc().tab_in_chars;
                self.vs_mut().refresh(&mut *surface, tab_in_chars);
            }
            self.set_scroll_bars();
            self.set_rectangular_range();
        }
    }

    pub fn has_margin_window(&self) -> bool {
        self.w_margin.created()
    }

    pub fn base_get_visible_origin_in_main(&self) -> Point {
        Point::new(0.0, 0.0)
    }

    /// Convert a point from view space to document.
    pub fn document_point_from_view(&self, pt_view: Point) -> PointDocument {
        let mut pt_document = PointDocument::from(pt_view);
        if self.has_margin_window() {
            let pt_origin = self.get_visible_origin_in_main();
            pt_document.x += pt_origin.x;
            pt_document.y += pt_origin.y;
        } else {
            pt_document.x += f64::from(self.model().x_offset);
            pt_document.y += (self.top_line.get() * self.vs().line_height as Line) as f64;
        }
        pt_document
    }

    /// Return the line at Main's y coordinate 0.
    pub fn top_line_of_main(&self) -> Line {
        if self.has_margin_window() { 0 } else { self.top_line.get() }
    }

    pub fn base_client_size(&self) -> Point {
        let rc_client = self.get_client_rectangle();
        Point::new(rc_client.width(), rc_client.height())
    }

    pub fn base_get_client_rectangle(&self) -> PRectangle {
        self.w_main.get_client_position()
    }

    pub fn base_get_client_drawing_rectangle(&self) -> PRectangle {
        self.get_client_rectangle()
    }

    pub fn get_text_rectangle(&self) -> PRectangle {
        let mut rc = self.get_client_rectangle();
        let vs = self.vs();
        rc.left += f64::from(vs.text_start);
        rc.right -= f64::from(vs.right_margin_width);
        rc
    }

    pub fn base_lines_on_screen(&self) -> Line {
        let ht_client = trunc_i32(self.client_size().y);
        (ht_client / self.vs().line_height) as Line
    }

    pub fn lines_to_scroll(&self) -> Line {
        (self.lines_on_screen() - 1).max(1)
    }

    pub fn max_scroll_pos(&self) -> Line {
        let lines_displayed = self.model().pcs.lines_displayed();
        let max = if self.end_at_last_line.get() { lines_displayed - self.lines_on_screen() } else { lines_displayed - 1 };
        max.max(0)
    }

    pub fn clamp_position_into_document(&self, mut sp: SelectionPosition) -> SelectionPosition {
        let doc = self.doc();
        if sp.position() < 0 {
            SelectionPosition::at(0)
        } else if sp.position() > doc.length() {
            SelectionPosition::at(doc.length())
        } else {
            // If not at end of line then set offset to 0
            if !doc.is_line_end_position(sp.position()) {
                sp.set_virtual_space(0);
            }
            sp
        }
    }

    pub fn location_from_position(&self, pos: impl Into<SelectionPosition>) -> Point {
        self.location_from_position_end(pos, PointEnd::start)
    }

    pub fn location_from_position_end(&self, pos: impl Into<SelectionPosition>, pe: PointEnd) -> Point {
        let rc_client = self.get_text_rectangle();
        self.refresh_style_data();
        let mut surface = self.create_measurement_surface();
        let model = self.model();
        self.view_mut().location_from_position(surface.as_deref_mut(), &ModelView::new(&model, self), pos.into(), self.top_line.get(), &self.vs(), pe, rc_client)
    }

    pub fn x_from_position(&self, sp: SelectionPosition) -> i32 {
        let pt = self.location_from_position(sp);
        trunc_i32(pt.x).wrapping_sub(self.vs().text_start).wrapping_add(self.model().x_offset)
    }

    /// With `can_return_invalid`, a point outside the text gives an invalid position.
    pub fn s_position_from_location(&self, pt: Point, can_return_invalid: bool, char_position: bool, virtual_space: bool) -> SelectionPosition {
        self.refresh_style_data();
        let mut surface = self.create_measurement_surface();

        let mut rc_client = self.get_text_rectangle();
        // May be in scroll view coordinates so translate back to main view
        let pt_origin = self.get_visible_origin_in_main();
        rc_client.move_by(-pt_origin.x, -pt_origin.y);

        if can_return_invalid && (!rc_client.contains(pt) || pt.x < f64::from(self.vs().text_start) || pt.y < 0.0) {
            return SelectionPosition::at(INVALID_POSITION);
        }
        let ptdoc = self.document_point_from_view(pt);
        let model = self.model();
        self.view_mut().s_position_from_location(
            surface.as_deref_mut(),
            &ModelView::new(&model, self),
            ptdoc,
            can_return_invalid,
            char_position,
            virtual_space,
            &self.vs(),
            rc_client,
        )
    }

    pub fn position_from_location(&self, pt: Point, can_return_invalid: bool, char_position: bool) -> Position {
        self.s_position_from_location(pt, can_return_invalid, char_position, false).position()
    }

    /// Find the document position corresponding to an x coordinate on a particular document line.
    /// Ensure is between whole characters when document is in multi-byte or UTF-8 mode.
    /// This method is used for rectangular selections and does not work on wrapped lines.
    pub fn s_position_from_line_x(&self, line_doc: Line, x: i32) -> SelectionPosition {
        self.refresh_style_data();
        let doc = self.doc();
        if line_doc >= doc.lines_total() {
            return SelectionPosition::at(doc.length());
        }
        let mut surface = self.create_measurement_surface();
        self.s_position_from_line_x_on(surface.as_deref_mut(), line_doc, x)
    }

    pub(super) fn s_position_from_line_x_on(&self, surface: Option<&mut dyn Surface>, line_doc: Line, x: i32) -> SelectionPosition {
        let model = self.model();
        self.view_mut().s_position_from_line_x(surface, &ModelView::new(&model, self), line_doc, x, &self.vs())
    }

    pub fn position_from_line_x(&self, line_doc: Line, x: i32) -> Position {
        self.s_position_from_line_x(line_doc, x).position()
    }

    pub fn line_from_location(&self, pt: Point) -> Line {
        let line = trunc_i32(pt.y) / self.vs().line_height;
        self.model().pcs.doc_from_display(line as Line + self.top_line.get())
    }

    pub fn set_top_line(&self, top_line_new: Line) {
        if self.top_line.get() != top_line_new && top_line_new >= 0 {
            self.top_line.set(top_line_new);
            self.container_needs_update(Update::VScroll);
        }
        let line_doc = self.model().pcs.doc_from_display(self.top_line.get());
        self.pos_top_line.set(self.doc().line_start(line_doc));
    }

    /// If painting then abandon the painting because a wider redraw is needed.
    /// Returns true if calling code should stop drawing.
    pub fn base_abandon_paint(&self) -> bool {
        if self.paint_state.get() == PaintState::Painting && !self.painting_all_text.get() {
            self.paint_state.set(PaintState::Abandoned);
        }
        self.paint_state.get() == PaintState::Abandoned
    }

    pub fn base_redraw_rect(&self, mut rc: PRectangle) {
        // Clip the redraw rectangle into the client area
        let rc_client = self.get_client_rectangle();
        if rc.top < rc_client.top {
            rc.top = rc_client.top;
        }
        if rc.bottom > rc_client.bottom {
            rc.bottom = rc_client.bottom;
        }
        if rc.left < rc_client.left {
            rc.left = rc_client.left;
        }
        if rc.right > rc_client.right {
            rc.right = rc_client.right;
        }

        if rc.bottom > rc.top && rc.right > rc.left {
            self.w_main.invalidate_rectangle(rc);
        }
    }

    /// Overridden on platforms that may draw outside visible area.
    pub fn base_discard_overdraw(&self) {}

    pub fn base_redraw(&self) {
        if self.redraw_pending_text.get() {
            return;
        }
        let rc_client = self.get_client_rectangle();
        self.w_main.invalidate_rectangle(rc_client);
        if self.has_margin_window() {
            self.w_margin.invalidate_all();
        } else if self.paint_state.get() == PaintState::NotPainting {
            self.redraw_pending_text.set(true);
        }
    }

    /// The whole margin (`RedrawSelMargin()`).
    pub fn redraw_sel_margin(&self) {
        self.redraw_sel_margin_from(-1, false);
    }

    /// The margin beside a line and, with `all_after`, the lines below it.
    pub fn redraw_sel_margin_from(&self, line: Line, all_after: bool) {
        let markers_in_text = {
            let vs = self.vs();
            vs.mask_in_line != 0 || vs.mask_draw_in_text != 0
        };
        // May affect text area so may need to abandon and retry
        if (!self.has_margin_window() || markers_in_text) && self.abandon_paint() {
            return;
        }
        if self.has_margin_window() && markers_in_text {
            self.redraw();
            return;
        }
        if self.redraw_pending_margin.get() {
            return;
        }
        let mut rc_markers = self.get_client_rectangle();
        if !markers_in_text {
            // Normal case: just draw the margin
            rc_markers.right = rc_markers.left + f64::from(self.vs().fixed_column_width);
        }
        let rc_markers_full = rc_markers;
        if line != -1 {
            let line_start = self.doc().line_start(line);
            let mut rc_line = self.rectangle_from_range(Range::at(line_start), 0);

            // Inflate line rectangle if there are image markers with height larger than line height
            let (largest_marker_height, line_height) = {
                let vs = self.vs();
                (vs.largest_marker_height, vs.line_height)
            };
            if largest_marker_height > line_height {
                let delta = f64::from((largest_marker_height - line_height + 1) / 2);
                rc_line.top -= delta;
                rc_line.bottom += delta;
                if rc_line.top < rc_markers.top {
                    rc_line.top = rc_markers.top;
                }
                if rc_line.bottom > rc_markers.bottom {
                    rc_line.bottom = rc_markers.bottom;
                }
            }

            rc_markers.top = rc_line.top;
            if !all_after {
                rc_markers.bottom = rc_line.bottom;
            }
            if rc_markers.empty() {
                return;
            }
        }
        if self.has_margin_window() {
            let pt_origin = self.get_visible_origin_in_main();
            rc_markers.move_by(-pt_origin.x, -pt_origin.y);
            self.w_margin.invalidate_rectangle(rc_markers);
        } else {
            self.w_main.invalidate_rectangle(rc_markers);
            if rc_markers == rc_markers_full {
                self.redraw_pending_margin.set(true);
            }
        }
    }

    pub fn rectangle_from_range(&self, r: Range, overlap: i32) -> PRectangle {
        let doc = self.doc();
        let rc_client_drawing = self.get_client_drawing_rectangle();
        let model = self.model();
        let doc_line_first = doc.sci_line_from_position(r.first());
        let min_line = model.pcs.display_from_doc(doc_line_first);
        let mut doc_line_last = doc_line_first; // Common case where range is wholly in one document line
        if r.last() >= doc.line_start(doc_line_first + 1) {
            // Range covers multiple lines so need last line
            doc_line_last = doc.sci_line_from_position(r.last());
        }
        let max_line = model.pcs.display_last_from_doc(doc_line_last);
        let vs = self.vs();
        let line_height = vs.line_height as Line;
        let left_text_overlap = i32::from(model.x_offset == 0 && vs.left_margin_width > 0);
        let top = ((min_line - self.top_line_of_main()) * line_height - overlap as Line) as f64;
        PRectangle {
            left: f64::from(vs.text_start - left_text_overlap),
            top: if top < rc_client_drawing.top { rc_client_drawing.top } else { top },
            // Extend to right of prepared area if any to prevent artifacts from caret line highlight
            right: rc_client_drawing.right,
            bottom: ((max_line - self.top_line_of_main() + 1) * line_height + overlap as Line) as f64,
        }
    }

    pub fn invalidate_range(&self, start: Position, end: Position) {
        if self.redraw_pending_text.get() {
            return;
        }
        let overlap = if self.view().lines_overlap() { self.vs().line_overlap } else { 0 };
        self.redraw_rect(self.rectangle_from_range(Range::new(start, end), overlap));
    }

    pub fn invalidate_forward_range(&self, range: ForwardRange) {
        self.invalidate_range(range.first(), range.last());
    }

    // Surfaces

    pub fn base_create_measurement_surface(&self) -> Option<Box<dyn Surface>> {
        if !self.w_main.created() {
            return None;
        }
        let mut surf = self.allocate_surface(self.technology.get())?;
        surf.init(self.w_main.get_id());
        surf.set_mode(self.model().current_surface_mode());
        Some(surf)
    }

    pub fn base_create_drawing_surface(&self, sid: SurfaceId, technology: Option<Technology>) -> Option<Box<dyn Surface>> {
        if !self.w_main.created() {
            return None;
        }
        let mut surf = self.allocate_surface(technology.unwrap_or_else(|| self.technology.get()))?;
        surf.init_drawing(sid, self.w_main.get_id());
        surf.set_mode(self.model().current_surface_mode());
        Some(surf)
    }
}
