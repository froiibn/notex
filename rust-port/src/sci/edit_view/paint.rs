// Rust port of the window painting of Scintilla's EditView.cxx.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::indicators::braces_shown_by_indicator;
use super::layout::{lock, update_bidi_data};
use super::line_drawing::{draw_fold_lines, LineDraw};
use super::{DrawPhase, EditView, ModelView};
use crate::sci::document::ForwardRange;
use crate::sci::geometry::{trunc_i32, ColourRGBA, PRectangle, Point};
use crate::sci::position_cache::SharedLineLayout;
use crate::sci::scintilla_types::{EdgeVisualStyle, PhasesDraw};
use crate::sci::surface::Surface;
use crate::sci::view_style::{ViewStyle, STYLE_DEFAULT};
use crate::sci::{Line, Position};

/// The surface that lines are drawn on: the pixmap in buffered mode, else the window.
fn drawing_surface<'a>(pixmap: &'a mut Option<Box<dyn Surface>>, surface_window: &'a mut dyn Surface) -> &'a mut dyn Surface {
    match pixmap {
        Some(pixmap) => &mut **pixmap,
        None => surface_window,
    }
}

impl EditView {
    pub fn paint_text(&mut self, surface_window: &mut dyn Surface, model: &ModelView<'_>, vs_draw: &ViewStyle, rc_area: PRectangle, rc_client: PRectangle) {
        // Allow text at start of line to overlap 1 pixel into the margin as this displays
        // serifs and italic stems for aliased text.
        let left_text_overlap = i32::from((model.x_offset == 0) && (vs_draw.left_margin_width > 0));

        // Do the painting
        if rc_area.right <= f64::from(vs_draw.text_start - left_text_overlap) {
            return;
        }
        let mut pixmap = if self.buffered_draw {
            let pixmap = self.pixmap_line.take();
            if pixmap.is_none() {
                // The caller allocates it; without it there is nothing to draw on
                return;
            }
            pixmap
        } else {
            None
        };
        self.paint_lines(surface_window, &mut pixmap, model, vs_draw, rc_area, rc_client, left_text_overlap);
        if pixmap.is_some() {
            self.pixmap_line = pixmap;
        }
    }

    #[allow(clippy::too_many_arguments, reason = "part of paint_text")]
    fn paint_lines(
        &mut self,
        surface_window: &mut dyn Surface,
        pixmap: &mut Option<Box<dyn Surface>>,
        model: &ModelView<'_>,
        vs_draw: &ViewStyle,
        rc_area: PRectangle,
        rc_client: PRectangle,
        left_text_overlap: i32,
    ) {
        let pdoc = model.pdoc();
        let line_height = vs_draw.line_height;
        drawing_surface(pixmap, surface_window).set_mode(model.current_surface_mode());

        let pt_origin = model.viewport.get_visible_origin_in_main();

        let screen_line_paint_first = trunc_i32(rc_area.top) / line_height;
        let x_origin = vs_draw.text_start.wrapping_sub(model.x_offset).wrapping_add(trunc_i32(pt_origin.x));

        let pos_caret = if model.pos_drag.is_valid() { model.pos_drag } else { model.sel.range_main().caret };
        let line_caret = pdoc.sci_line_from_position(pos_caret.position());
        let caret_offset = (pos_caret.position() - pdoc.line_start(line_caret)) as i32;

        let mut rc_text_area = rc_client;
        if vs_draw.margin_inside {
            rc_text_area.left += f64::from(vs_draw.text_start);
            rc_text_area.right -= f64::from(vs_draw.right_margin_width);
        } else {
            rc_text_area = rc_area;
        }

        // Remove selection margin from drawing area so text will not be drawn
        // on it in unbuffered mode.
        let clipping = !self.buffered_draw && vs_draw.margin_inside;
        if clipping {
            let mut rc_clip_text = rc_text_area;
            rc_clip_text.left -= f64::from(left_text_overlap);
            surface_window.set_clip(rc_clip_text);
        }

        // Loop on visible lines
        let braces_ignore_style = braces_shown_by_indicator(vs_draw, model.braces_match_style);

        // Used to avoid laying out one document line multiple times
        let mut line_previous: Option<(Line, SharedLineLayout)> = None;
        let mut phase = DrawPhase::ALL;
        if self.lines_overlap() && !self.buffered_draw {
            phase = DrawPhase::BACK;
        }
        loop {
            let mut ypos_screen = screen_line_paint_first * line_height;
            let mut line_visible = model.viewport.top_line_of_main() + screen_line_paint_first as Line;
            while line_visible < model.pcs.lines_displayed() && f64::from(ypos_screen) < rc_area.bottom {
                let line_doc = model.pcs.doc_from_display(line_visible);
                let sub_line = (line_visible - model.pcs.display_from_doc(line_doc)) as i32;
                let surface = drawing_surface(pixmap, surface_window);

                // Copy this line and its styles from the document into local arrays
                // and determine the x position at which each character starts.
                let shared = match line_previous.take() {
                    Some((line, shared)) if line == line_doc => shared,
                    _ => {
                        let shared = self.retrieve_line_layout(line_doc, model);
                        let mut ll = lock(&shared);
                        self.layout_line(model, surface, vs_draw, &mut ll, model.wrap_width);
                        if model.bidirectional_enabled() {
                            // Fill the line bidi data
                            update_bidi_data(model, vs_draw, &mut ll);
                        }
                        drop(ll);
                        shared
                    }
                };
                let mut ll = lock(&shared);
                ll.contains_caret = vs_draw.selection.visible
                    && (line_doc == line_caret)
                    && (ll.lines == 1 || !vs_draw.caret_line.sub_line || ll.in_line(caret_offset, sub_line));

                let ypos = if self.buffered_draw { 0 } else { ypos_screen };
                let mut rc_line = rc_text_area;
                rc_line.top = f64::from(ypos);
                rc_line.bottom = f64::from(ypos + line_height);

                let pos_line_start = pdoc.line_start(line_doc);
                let range_line = ForwardRange::new(pos_line_start, pos_line_start + ll.num_chars_in_line as Position);

                // Highlight the current braces if any
                let highlight_guide = trunc_i32(f64::from(model.highlight_guide_column) * vs_draw.space_width);
                ll.set_braces_highlight(range_line, model.braces, model.braces_match_style as u8, highlight_guide, braces_ignore_style);

                if left_text_overlap != 0 && (self.buffered_draw || ((self.phases_draw < PhasesDraw::Multiple) && phase.has(DrawPhase::BACK))) {
                    // Clear the left margin
                    let mut rc_spacer = rc_line;
                    rc_spacer.right = rc_spacer.left;
                    rc_spacer.left -= 1.0;
                    surface.fill_rectangle_aligned(rc_spacer, vs_draw.styles[STYLE_DEFAULT].back.into());
                }

                self.draw_line(surface, &LineDraw::new(*model, vs_draw, &ll, line_doc, line_visible, x_origin, rc_line, sub_line), phase);
                // Restore the previous styles for the brace highlights in case layout is in cache.
                ll.restore_braces_highlight(range_line, model.braces, braces_ignore_style);

                if phase.has(DrawPhase(DrawPhase::FOLD_LINES.0 | DrawPhase::CARETS.0)) {
                    let d = LineDraw::new(*model, vs_draw, &ll, line_doc, line_visible, x_origin, rc_line, sub_line);
                    if phase.has(DrawPhase::FOLD_LINES) {
                        draw_fold_lines(surface, &d);
                    }

                    if phase.has(DrawPhase::CARETS) {
                        self.draw_carets(surface, &d);
                    }
                }

                if let Some(pixmap) = pixmap {
                    let text_left = vs_draw.text_start - left_text_overlap;
                    let from = Point::from_ints(text_left, 0);
                    let rc_copy_area =
                        PRectangle::from_ints(text_left, ypos_screen, trunc_i32(rc_client.right - f64::from(vs_draw.right_margin_width)), ypos_screen + line_height);
                    pixmap.flush_drawing();
                    surface_window.copy(rc_copy_area, from, &mut **pixmap);
                }

                self.update_max_width(ll.get_position(ll.num_chars_in_line as Position));
                drop(ll);

                line_previous = Some((line_doc, shared));
                ypos_screen += line_height;
                line_visible += 1;
            }

            if phase >= DrawPhase::CARETS {
                break;
            }
            phase = phase.next();
        }

        paint_beyond_end(surface_window, model, vs_draw, if vs_draw.margin_inside { rc_client } else { rc_area }, x_origin);

        if clipping {
            surface_window.pop_clip();
        }
    }
}

/// Fills the area below the last line and continues the column limits through it.
fn paint_beyond_end(surface_window: &mut dyn Surface, model: &ModelView<'_>, vs_draw: &ViewStyle, mut rc_beyond_eof: PRectangle, x_origin: i32) {
    rc_beyond_eof.left = f64::from(vs_draw.text_start);
    rc_beyond_eof.right -= if vs_draw.margin_inside { f64::from(vs_draw.right_margin_width) } else { 0.0 };
    rc_beyond_eof.top = (model.pcs.lines_displayed() - model.viewport.top_line_of_main()).wrapping_mul(vs_draw.line_height as Line) as f64;
    if rc_beyond_eof.top >= rc_beyond_eof.bottom {
        return;
    }
    surface_window.fill_rectangle_aligned(rc_beyond_eof, vs_draw.styles[STYLE_DEFAULT].back.into());
    // Right column limit indicator
    let mut draw_edge = |column: i32, colour: ColourRGBA| {
        let edge_x = trunc_i32(f64::from(column) * vs_draw.space_width);
        rc_beyond_eof.left = f64::from(edge_x.wrapping_add(x_origin));
        rc_beyond_eof.right = rc_beyond_eof.left + 1.0;
        surface_window.fill_rectangle_aligned(rc_beyond_eof, colour.into());
    };
    match vs_draw.edge_state {
        EdgeVisualStyle::Line => draw_edge(vs_draw.the_edge.column, vs_draw.the_edge.colour),
        EdgeVisualStyle::MultiLine => {
            for edge in vs_draw.the_multi_edge.iter().filter(|edge| edge.column >= 0) {
                draw_edge(edge.column, edge.colour);
            }
        }
        _ => {}
    }
}
