// Rust port of the styling on demand, the idle work and what follows from both in
// Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{Editor, PaintState, SelectionSegment, WorkItems, WrapScope};
use crate::sci::contraction_state::ContractionState;
use crate::sci::document::{document_option, Document, DocumentRef, ForwardRange, Range};
use crate::sci::geometry::PRectangle;
use crate::sci::scintilla_types::{AnnotationVisible, EOLAnnotationVisible, IdleStyling, Supports, Update};
use crate::sci::{Line, Position, INVALID_POSITION};

impl Editor {
    /// Something has changed that the container should know about.
    pub fn container_needs_update(&self, flags: Update) {
        self.need_update_ui.set(self.need_update_ui.get() | flags);
    }

    pub fn synchronous_styling_to_visible(&self) -> bool {
        matches!(self.idle_styling.get(), IdleStyling::None | IdleStyling::AfterVisible)
    }

    /// Returns whether there is more to do when idle.
    pub fn idle(&self) -> bool {
        self.notify_update_ui();

        let mut need_wrap = self.wrapping() && self.wrap_pending.get().needs_wrap();

        if need_wrap {
            // Wrap lines during idle.
            self.wrap_lines(WrapScope::Idle);
            // No more wrapping
            need_wrap = self.wrap_pending.get().needs_wrap();
        } else if self.need_idle_styling.get() {
            self.idle_style();
        }

        // Returning false will stop calling this function until set_idle is called again.
        need_wrap || self.need_idle_styling.get()
    }

    pub fn base_set_idle(&self, _on: bool) -> bool {
        false
    }

    /// Overridden by subclasses.
    pub fn base_update_base_elements(&self) {}

    /// The start of the document line after the display line after the area.
    /// This often means that the line after a modification is restyled which helps
    /// detect multiline comment additions and heals single line comments.
    pub fn position_after_area(&self, rc_area: PRectangle) -> Position {
        let line_height = self.vs().line_height as Line;
        let line_after = self.top_line_of_main() + (rc_area.bottom - 1.0) as Line / line_height + 1;
        let model = self.model();
        let doc = model.pdoc();
        if line_after < model.pcs.lines_displayed() { doc.line_start(model.pcs.doc_from_display(line_after) + 1) } else { doc.length() }
    }

    /// Style to a position within the view. If this causes a change at end of last line then
    /// affects later lines so style all the viewed text.
    pub fn style_to_position_in_view(&self, pos: Position) {
        let mut doc = self.doc();
        let end_window = self.position_after_area(self.get_client_drawing_rectangle());
        let pos = pos.min(end_window);
        let style_at_end = doc.style_index_at(pos - 1);
        doc.ensure_styled_to(pos);
        if end_window > pos && style_at_end != doc.style_index_at(pos - 1) {
            // Style at end of line changed so is multi-line change like starting a comment
            // so require rest of window to be styled.
            self.discard_overdraw(); // Prepared bitmaps may be invalid
            // discard_overdraw may have truncated client drawing area so recalculate the end
            let end_window = self.position_after_area(self.get_client_drawing_rectangle());
            doc.ensure_styled_to(end_window);
        }
    }

    pub fn position_after_max_styling(&self, pos_max: Position, scrolling: bool) -> Position {
        if self.synchronous_styling_to_visible() {
            // Both states do not limit styling
            return pos_max;
        }

        // Try to keep time taken by styling reasonable so interaction remains smooth.
        // When scrolling, allow less time to ensure responsive
        let seconds_allowed = if scrolling { 0.005 } else { 0.02 };

        let doc = self.doc();
        let actions_in_allowed_time = (doc.duration_style_one_byte.actions_in_allowed_time(seconds_allowed) as Line).clamp(0x200, 0x2_0000);
        let line_last = doc.line_from_position_after(doc.sci_line_from_position(doc.get_end_styled()), actions_in_allowed_time);
        let styling_max_line = line_last.min(doc.lines_total());

        doc.line_start(styling_max_line).min(pos_max)
    }

    pub fn start_idle_styling(&self, truncated_last_styling: bool) {
        if matches!(self.idle_styling.get(), IdleStyling::All | IdleStyling::AfterVisible) {
            let doc = self.doc();
            if doc.get_end_styled() < doc.length() {
                // Style remainder of document in idle time
                self.need_idle_styling.set(true);
            }
        } else if truncated_last_styling {
            self.need_idle_styling.set(true);
        }

        if self.need_idle_styling.get() {
            self.set_idle(true);
        }
    }

    /// Style for an area but bound the amount of styling to remain responsive.
    pub fn style_area_bounded(&self, rc_area: PRectangle, scrolling: bool) {
        let pos_after_area = self.position_after_area(rc_area);
        let pos_after_max = self.position_after_max_styling(pos_after_area, scrolling);
        if pos_after_max < pos_after_area {
            // Idle styling may be performed before current visible area
            // Style a bit now then style further in idle time
            self.doc().style_to_adjusting_line_duration(pos_after_max);
        } else {
            // Can style all wanted now.
            self.style_to_position_in_view(pos_after_area);
        }
        self.start_idle_styling(pos_after_max < pos_after_area);
    }

    pub fn idle_style(&self) {
        let pos_after_area = self.position_after_area(self.get_client_rectangle());
        let end_goal = if self.idle_styling.get() >= IdleStyling::AfterVisible { self.doc().length() } else { pos_after_area };
        let pos_after_max = self.position_after_max_styling(end_goal, false);
        self.doc().style_to_adjusting_line_duration(pos_after_max);
        if self.doc().get_end_styled() >= end_goal {
            self.need_idle_styling.set(false);
        }
    }

    pub fn base_idle_work(&self) {
        // Style the line after the modification as this allows modifications that change just the
        // line of the modification to heal instead of propagating to the rest of the window.
        let work_needed = self.work_needed.get();
        if work_needed.items.has(WorkItems::STYLE) {
            let doc = self.doc();
            self.style_to_position_in_view(doc.line_start(doc.sci_line_from_position(work_needed.up_to) + 2));
        }
        self.notify_update_ui();
        self.work_needed.take();
    }

    pub fn base_queue_idle_work(&self, items: WorkItems, up_to: Position) {
        let mut work_needed = self.work_needed.get();
        work_needed.need(items, up_to);
        self.work_needed.set(work_needed);
    }

    pub fn base_supports_feature(&self, feature: Supports) -> i32 {
        // The original crashes without a surface
        self.create_measurement_surface().map_or(0, |mut surface| surface.supports_feature(feature))
    }

    // What a paint covers

    pub fn base_paint_contains(&self, rc: PRectangle) -> bool {
        rc.empty() || self.rc_paint.get().contains_rectangle(rc)
    }

    pub fn paint_contains_margin(&self) -> bool {
        if self.has_margin_window() {
            // With separate margin view, paint of text view
            // never contains margin.
            return false;
        }
        let mut rc_sel_margin = self.get_client_rectangle();
        rc_sel_margin.right = f64::from(self.vs().text_start);
        self.paint_contains(rc_sel_margin)
    }

    pub fn check_for_change_outside_paint(&self, r: Range) {
        if self.paint_state.get() != PaintState::Painting || self.painting_all_text.get() || !r.valid() {
            return;
        }
        let mut rc_range = self.rectangle_from_range(r, 0);
        let rc_text = self.get_text_rectangle();
        if rc_range.top < rc_text.top {
            rc_range.top = rc_text.top;
        }
        if rc_range.bottom > rc_text.bottom {
            rc_range.bottom = rc_text.bottom;
        }

        if !self.paint_contains(rc_range) {
            self.abandon_paint();
            self.paint_abandoned_by_styling.set(true);
        }
    }

    pub fn set_brace_highlight(&self, pos0: Position, pos1: Position, match_style: i32) {
        let (braces, style) = {
            let model = self.model();
            (model.braces, model.braces_match_style)
        };
        let positions = [pos0, pos1];
        if positions == braces && match_style == style {
            return;
        }
        for (i, pos) in positions.into_iter().enumerate() {
            if braces[i] != pos || match_style != style {
                self.check_for_change_outside_paint(Range::at(braces[i]));
                self.check_for_change_outside_paint(Range::at(pos));
                self.model_mut().braces[i] = pos;
            }
        }
        self.model_mut().braces_match_style = match_style;
        if self.paint_state.get() == PaintState::NotPainting {
            self.redraw();
        }
    }

    // Annotations

    pub fn set_annotation_heights(&self, start: Line, end: Line) {
        if self.vs().annotation_visible == AnnotationVisible::Hidden {
            return;
        }
        self.refresh_style_data();
        let mut changed_height = false;
        let mut line = start;
        while line < end && line < self.doc().lines_total() {
            let mut lines_wrapped = 1;
            if self.wrapping()
                && let Some(mut surface) = self.create_measurement_surface()
            {
                let wrap_width = self.model().wrap_width;
                lines_wrapped = self.lay_out_line(&mut *surface, line, wrap_width).1;
            }
            let height = self.doc().annotation_lines(line) + lines_wrapped;
            changed_height |= self.model_mut().pcs.set_height(line, height);
            line += 1;
        }
        if changed_height {
            self.set_scroll_bars();
            self.set_vertical_scroll_pos();
            self.redraw();
        }
    }

    pub fn set_annotation_visible(&self, visible: AnnotationVisible) {
        let previous = self.vs().annotation_visible;
        if previous != visible {
            self.vs_mut().annotation_visible = visible;
            let shown = visible != AnnotationVisible::Hidden;
            if shown != (previous != AnnotationVisible::Hidden) {
                let dir = if shown { 1 } else { -1 };
                let doc = self.doc();
                for line in 0..doc.lines_total() {
                    let annotation_lines = doc.annotation_lines(line);
                    if annotation_lines > 0 {
                        let pcs = &mut self.model_mut().pcs;
                        let height = pcs.height(line) + annotation_lines * dir;
                        pcs.set_height(line, height);
                    }
                }
                self.set_scroll_bars();
            }
            self.redraw();
        }
    }

    pub fn set_eol_annotation_visible(&self, visible: EOLAnnotationVisible) {
        if self.vs().eol_annotation_visible != visible {
            self.vs_mut().eol_annotation_visible = visible;
            self.redraw();
        }
    }

    // The document

    pub fn base_set_doc_pointer(&self, document: Option<DocumentRef>) {
        self.unwatch();
        let document = document.unwrap_or_else(|| DocumentRef::new(Document::new(document_option::DEFAULT)));
        let previous = {
            let mut model = self.model_mut();
            model.model_state = None;
            model.pcs = ContractionState::new();

            // Ensure all positions within document
            model.sel.clear();
            model.braces = [INVALID_POSITION; 2];
            std::mem::replace(&mut model.document, document)
        };
        // Not while the model is borrowed, as the document may end with its last reference
        drop(previous);
        self.target_range.set(SelectionSegment::default());

        self.vs_mut().release_all_extended_styles();

        self.set_representations();

        self.scroll_to_after_wrap.set(None);

        // Reset the contraction state to fully shown.
        {
            let lines_total = self.doc().lines_total();
            let pcs = &mut self.model_mut().pcs;
            pcs.clear();
            pcs.insert_lines(0, lines_total - 1);
        }
        self.set_annotation_heights(0, self.doc().lines_total());
        self.view_mut().llc.deallocate();
        self.need_wrapping_all();

        {
            let mut model = self.model_mut();
            model.hotspot = ForwardRange::default();
            model.hover_indicator_pos = INVALID_POSITION;
        }

        self.view_mut().clear_all_tabstops();

        self.watch();
        self.set_scroll_bars();
        self.redraw();
    }

    pub fn base_valid_code_page(&self, _code_page: i32) -> bool {
        true
    }
}
