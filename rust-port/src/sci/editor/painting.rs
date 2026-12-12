// Rust port of the painting, printing and scroll bar ranges of Scintilla's Editor.cxx.
// Copyright 1998-2011 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{Editor, PaintState, TickReason, WrapScope, TICKER_INTERVAL_WIDEN, TICKER_TOLERANCE_FRACTION};
use crate::sci::edit_view::{CharacterRangeFull, ModelView, Rectangle};
use crate::sci::geometry::{lround, trunc_i32, PRectangle, Point};
use crate::sci::margin_view::MarginView;
use crate::sci::scintilla_types::Technology;
use crate::sci::surface::{Surface, SurfaceId};
use crate::sci::view_style::STYLE_DEFAULT;
use crate::sci::{Line, Position};

impl Editor {
    /// Runs `paint` on what the margin is drawn to: its pixmap when drawing is buffered.
    /// The pixmap is put back each time, since a container that styles the document
    /// between the steps of painting may drop the graphics.
    fn on_margin_surface(&self, surface_window: &mut dyn Surface, paint: impl FnOnce(&mut MarginView, &mut dyn Surface)) {
        let buffered = self.view().buffered_draw;
        let mut margin_view = self.margin_view_mut();
        if buffered {
            if let Some(mut pixmap) = margin_view.pixmap_sel_margin.take() {
                paint(&mut margin_view, &mut *pixmap);
                margin_view.pixmap_sel_margin = Some(pixmap);
            }
        } else {
            paint(&mut margin_view, surface_window);
        }
    }

    pub fn paint_sel_margin(&self, surface_window: &mut dyn Surface, rc: PRectangle) {
        if self.vs().fixed_column_width == 0 {
            return;
        }

        self.refresh_style_data();
        self.refresh_pix_maps(surface_window);

        // The surface may have been finished at this point. The initialised call checks for
        // this case and sets the status to be bad which avoids crashes in following calls.
        if !surface_window.initialised() {
            return;
        }

        let mut rc_margin = self.get_client_rectangle();
        let pt_origin = self.get_visible_origin_in_main();
        rc_margin.move_by(0.0, -pt_origin.y);
        rc_margin.left = 0.0;
        rc_margin.right = f64::from(self.vs().fixed_column_width);

        if !rc.intersects(rc_margin) {
            return;
        }

        let mode = self.model().current_surface_mode();
        self.on_margin_surface(surface_window, |_, surface| surface.set_mode(mode));

        // Clip vertically to paint area to avoid drawing line numbers
        if rc_margin.bottom > rc.bottom {
            rc_margin.bottom = rc.bottom;
        }
        if rc_margin.top < rc.top {
            rc_margin.top = rc.top;
        }

        self.paint_margins(surface_window, rc, rc_margin);

        if self.view().buffered_draw
            && let Some(pixmap) = self.margin_view_mut().pixmap_sel_margin.as_deref_mut()
        {
            pixmap.flush_drawing();
            surface_window.copy(rc_margin, Point::new(rc_margin.left, rc_margin.top), pixmap);
        }
    }

    /// `MarginView::PaintMargin`, with nothing borrowed while the document is styled to
    /// find the fold block to highlight.
    fn paint_margins(&self, surface_window: &mut dyn Surface, rc: PRectangle, rc_margin: PRectangle) {
        let mut rc_one_margin = rc_margin;
        rc_one_margin.right = rc_margin.left;
        if rc_one_margin.bottom < rc.bottom {
            rc_one_margin.bottom = rc.bottom;
        }

        let pt_origin = self.get_visible_origin_in_main();
        let mut margin = 0;
        loop {
            let Some(margin_style) = self.vs().ms.get(margin).cloned() else {
                break;
            };
            margin += 1;
            if margin_style.width <= 0 {
                continue;
            }
            rc_one_margin.left = rc_one_margin.right;
            rc_one_margin.right = rc_one_margin.left + f64::from(margin_style.width);

            self.on_margin_surface(surface_window, |margin_view, surface| {
                margin_view.paint_margin_background(surface, rc_one_margin, &margin_style, pt_origin, &self.vs());
            });

            if margin_style.shows_folding() && self.margin_view().highlight_delimiter.is_enabled() {
                self.update_highlight_delimiters();
            }

            self.on_margin_surface(surface_window, |margin_view, surface| {
                margin_view.paint_one_margin(surface, rc, rc_one_margin, &margin_style, &mut self.model_mut(), self, &self.vs());
            });
        }

        let mut rc_blank_margin = rc_margin;
        rc_blank_margin.left = rc_one_margin.right;
        self.on_margin_surface(surface_window, |_, surface| surface.fill_rectangle(rc_blank_margin, self.vs().styles[STYLE_DEFAULT].back.into()));
    }

    fn update_highlight_delimiters(&self) {
        let (line_caret, last_line) = {
            let model = self.model();
            let last_line = model.pcs.doc_from_display(self.top_line.get() + self.lines_on_screen()) + 1;
            (model.pdoc().sci_line_from_position(model.sel.main_caret()), last_line)
        };
        let mut highlight_delimiter = self.margin_view().highlight_delimiter.clone();
        self.doc().get_highlight_delimiters(&mut highlight_delimiter, line_caret, last_line);
        let mut margin_view = self.margin_view_mut();
        highlight_delimiter.set_enabled(margin_view.highlight_delimiter.is_enabled());
        margin_view.highlight_delimiter = highlight_delimiter;
    }

    pub fn refresh_pix_maps(&self, surface_window: &mut dyn Surface) {
        let rc_client = self.get_client_rectangle();
        let vs = self.vs();
        let mut view = self.view_mut();
        let mut margin_view = self.margin_view_mut();
        view.refresh_pix_maps(surface_window, &vs);
        margin_view.refresh_pix_maps(surface_window, &vs);
        if view.buffered_draw && !(view.pixmap_line.is_some() && margin_view.pixmap_sel_margin.is_some()) {
            view.pixmap_line = Some(surface_window.allocate_pix_map(trunc_i32(rc_client.width()), vs.line_height));
            margin_view.pixmap_sel_margin = Some(surface_window.allocate_pix_map(vs.fixed_column_width, trunc_i32(rc_client.height())));
        }
    }

    pub fn paint(&self, surface_window: &mut dyn Surface, rc_area: PRectangle) {
        self.redraw_pending_text.set(false);
        self.redraw_pending_margin.set(false);

        self.refresh_style_data();
        if self.paint_state.get() == PaintState::Abandoned {
            return; // Scroll bars may have changed so need redraw
        }

        self.paint_abandoned_by_styling.set(false);

        self.style_area_bounded(rc_area, false);

        let rc_client = self.get_client_rectangle();

        if self.notify_update_ui() {
            self.refresh_style_data();
        }

        // Wrap the visible lines if needed.
        if self.wrap_lines(WrapScope::Visible) {
            // The wrapping process has changed the height of some lines so
            // abandon this paint for a complete repaint.
            if self.abandon_paint() {
                return;
            }
        }

        self.refresh_pix_maps(surface_window);

        if !self.margin_view_mut().pixmap_sel_pattern.as_deref_mut().is_some_and(|pattern| pattern.initialised()) {
            // When Direct2D is used, pixmap creation may fail with D2DERR_RECREATE_TARGET so
            // abandon this paint to avoid further failures.
            // Main drawing surface and pixmaps should be recreated by next paint.
            return;
        }

        if !self.view().buffered_draw {
            surface_window.set_clip(rc_area);
        }

        if self.paint_state.get() != PaintState::Abandoned {
            if self.vs().margin_inside {
                self.paint_sel_margin(surface_window, rc_area);
                let vs = self.vs();
                let mut rc_right_margin = rc_client;
                rc_right_margin.left = rc_right_margin.right - f64::from(vs.right_margin_width);
                if rc_area.intersects(rc_right_margin) {
                    surface_window.fill_rectangle(rc_right_margin, vs.styles[STYLE_DEFAULT].back.into());
                }
            } else {
                // Else separate view so separate paint event but left margin included to allow overlap
                let vs = self.vs();
                let mut rc_left_margin = rc_area;
                rc_left_margin.left = 0.0;
                rc_left_margin.right = rc_left_margin.left + f64::from(vs.left_margin_width);
                if rc_area.intersects(rc_left_margin) {
                    surface_window.fill_rectangle(rc_left_margin, vs.styles[STYLE_DEFAULT].back.into());
                }
            }
        }

        if self.paint_state.get() == PaintState::Abandoned {
            // Either styling or notify_update_ui noticed that painting is needed
            // outside the current painting rectangle
            if self.wrapping() && self.paint_abandoned_by_styling.get() {
                // Styling has spilled over a line end, such as occurs by starting a multiline
                // comment. The width of subsequent text may have changed, so rewrap.
                let line = self.model().pcs.doc_from_display(self.top_line.get());
                self.need_wrapping(line, super::WrapPending::LINE_LARGE);
            }
            if !self.view().buffered_draw {
                surface_window.pop_clip();
            }
            return;
        }

        {
            let model = self.model();
            self.view_mut().paint_text(surface_window, &ModelView::new(&model, self), &self.vs(), rc_area, rc_client);
        }

        let line_width_max_seen = self.view().line_width_max_seen;
        if self.horizontal_scroll_bar_visible.get() && self.model().track_line_width && line_width_max_seen > self.scroll_width.get() {
            self.scroll_width.set(line_width_max_seen);
            if !self.fine_ticker_running(TickReason::Widen) {
                self.fine_ticker_start(TickReason::Widen, TICKER_INTERVAL_WIDEN, TICKER_INTERVAL_WIDEN / TICKER_TOLERANCE_FRACTION);
            }
        }

        if !self.view().buffered_draw {
            surface_window.pop_clip();
        }

        self.notify_painted();
    }

    /// Formats a page for printing, and draws it with `draw`. Returns the position where
    /// the next page starts.
    pub fn format_range(&self, draw: bool, chrg: CharacterRangeFull, rc: Rectangle, sid: SurfaceId, sid_target: SurfaceId) -> Position {
        let (Some(mut surface), Some(mut surface_measure)) =
            (self.create_drawing_surface(sid, Some(Technology::Default)), self.create_drawing_surface(sid_target, Some(Technology::Default)))
        else {
            return 0;
        };
        let page = self.view_mut().prepare_print(draw, chrg, rc, &mut *surface_measure, &self.model(), &self.vs());
        // Ensure we are styled to where we are formatting.
        self.doc().ensure_styled_to(page.end_pos_print);
        let model = self.model();
        self.view_mut().print_page(page, &mut *surface, &mut *surface_measure, &ModelView::new(&model, self))
    }

    pub fn text_width(&self, style: usize, text: &[u8]) -> i32 {
        self.refresh_style_data();
        let Some(mut surface) = self.create_measurement_surface() else {
            return 1;
        };
        let vs = self.vs();
        // The original reads a style that does not exist from outside its array
        vs.styles.get(style).map_or(1, |style| lround(surface.width_text(style.font_ref(), text)))
    }

    // Scroll bars

    pub fn base_set_vertical_scroll_pos(&self) {
        if !self.inside_wrap_scroll.get() {
            self.scroll_to_after_wrap.set(None);
        }
    }

    /// Empty method is overridden on GTK+ to show / hide scrollbars.
    pub fn base_reconfigure_scroll_bars(&self) {}

    pub fn change_scroll_bars(&self) {
        self.refresh_style_data();

        let n_max = self.max_scroll_pos();
        let n_page = self.lines_on_screen();
        let modified = self.modify_scroll_bars(n_max + n_page - 1, n_page);
        if modified {
            self.dwell_end(true);
        }

        // May not be showing as many lines as possible if, for example, window made larger
        if self.top_line.get() > self.max_scroll_pos() {
            self.set_top_line(self.top_line.get().clamp(0, self.max_scroll_pos()));
            self.set_vertical_scroll_pos();
            self.redraw();
        }
        if modified && !self.abandon_paint() {
            self.redraw();
        }
    }

    pub fn base_set_scroll_bars(&self) {
        // Overridden on GTK to defer to idle
        self.change_scroll_bars();
    }

    pub fn change_size(&self) {
        self.drop_graphics();
        self.set_scroll_bars();
        if self.wrapping() && f64::from(self.model().wrap_width) != self.text_area_rectangle().width() {
            self.need_wrapping_all();
            self.redraw();
        }
    }

    /// The size of a page, for callers that only need whole lines.
    pub(super) fn line_height(&self) -> Line {
        self.vs().line_height as Line
    }
}
