// Rust port of the fold display text, end of line annotation and annotation drawing of
// Scintilla's EditView.cxx.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::line_drawing::{selection_background, selection_foreground, LineDraw, COLOUR_BUG};
use super::styled_text::{draw_styled_text, valid_styled_text, widest_line_width};
use super::{DrawPhase, EditView};
use crate::sci::edit_model::fold_display_text_style;
use crate::sci::geometry::{pixel_align_outside, pixel_align_rectangle, side, trunc_i32, ColourRGBA, Edge, FillStroke, PRectangle, Stroke, XYPosition};
use crate::sci::scintilla_types::{AnnotationVisible, EOLAnnotationVisible, Layer, PhasesDraw};
use crate::sci::selection::InSelection;
use crate::sci::surface::{ends, Ends, Surface};
use crate::sci::view_style::STYLE_FOLD_DISPLAY_TEXT;

/// Stadium ends require different amounts of padding to look reasonable around text.
fn end_padding(side: i32, height: XYPosition) -> XYPosition {
    const DIVISOR_ANGLE: XYPosition = 2.0; // <text>
    const DIVISOR_CIRCLE: XYPosition = 3.0; // (text)
    match side {
        ends::LEFT_FLAT | ends::RIGHT_FLAT => 1.0,
        ends::LEFT_ANGLE | ends::RIGHT_ANGLE => height / DIVISOR_ANGLE,
        // semiCircles
        _ => height / DIVISOR_CIRCLE,
    }
}

/// The space on the left and right of an end of line annotation's text.
fn stadium_padding(eol_annotation_visible: EOLAnnotationVisible, height: XYPosition) -> (XYPosition, XYPosition) {
    if eol_annotation_visible > EOLAnnotationVisible::Boxed {
        (end_padding(eol_annotation_visible.0 & 0xf, height), end_padding(eol_annotation_visible.0 & 0xf0, height))
    } else if eol_annotation_visible == EOLAnnotationVisible::Boxed {
        (1.0, 1.0)
    } else {
        (0.0, 0.0)
    }
}

impl EditView {
    /// The left of what is drawn after the end of the line.
    fn left_after_line(d: &LineDraw<'_>) -> XYPosition {
        let virtual_space = d.model.virtual_space_for_line(d.line) as XYPosition * d.virtual_space_width();
        f64::from(d.x_start) + d.ll.get_position(d.ll.num_chars_in_line as isize) - d.sub_line_start + virtual_space + d.vs.ave_char_width
    }

    pub(super) fn draw_fold_display_text(&mut self, surface: &mut dyn Surface, d: &LineDraw<'_>, phase: DrawPhase) {
        if !d.last_sub_line() {
            return;
        }
        let vs = d.vs;
        let model = d.model.model;
        let Some(fold_display_text) = model.get_fold_display_text(d.line) else {
            return;
        };

        let style = &vs.styles[STYLE_FOLD_DISPLAY_TEXT];
        let font_text = style.font_ref();
        let width_fold_display_text = trunc_i32(surface.width_text(font_text, fold_display_text));

        let eol_in_selection = if vs.selection.visible { model.line_end_in_selection(d.line) } else { InSelection::None };

        let mut rc_segment = d.rc_line;
        rc_segment.left = Self::left_after_line(d);
        rc_segment.right = rc_segment.left + f64::from(width_fold_display_text);

        let text_fore = selection_foreground(model, vs, eol_in_selection).unwrap_or(style.fore);
        let text_back = d.text_background(eol_in_selection, false, STYLE_FOLD_DISPLAY_TEXT, -1);

        if model.track_line_width {
            // Fold display text border drawn on rc_segment.right with width 1 is the last visible object of the line
            self.update_max_width(rc_segment.right + 1.0);
        }

        if phase.has(DrawPhase::BACK) {
            surface.fill_rectangle_aligned(rc_segment, text_back.into());

            // Fill Remainder of the line
            d.fill_line_remainder(surface, rc_segment.right);
        }

        if phase.has(DrawPhase::TEXT) {
            let ybase = rc_segment.top + vs.max_ascent;
            if self.phases_draw != PhasesDraw::One {
                surface.draw_text_transparent(rc_segment, font_text, ybase, fold_display_text, text_fore);
            } else {
                surface.draw_text_no_clip(rc_segment, font_text, ybase, fold_display_text, text_fore, text_back);
            }
        }

        if phase.has(DrawPhase::INDICATORS_FORE) && model.fold_display_text_style == fold_display_text_style::BOXED {
            let mut rc_box = rc_segment;
            rc_box.left = rc_segment.left.round();
            rc_box.right = rc_segment.right.round();
            surface.rectangle_frame(rc_box, Stroke::thin(text_fore));
        }

        if phase.has(DrawPhase::SELECTION_TRANSLUCENT)
            && eol_in_selection != InSelection::None
            && (d.line < model.pdoc().lines_total() - 1)
            && (vs.selection.layer != Layer::Base)
        {
            surface.fill_rectangle_aligned(rc_segment, selection_background(model, vs, eol_in_selection).into());
        }
    }

    pub(super) fn draw_eol_annotation_text(&mut self, surface: &mut dyn Surface, d: &LineDraw<'_>, phase: DrawPhase) {
        let vs = d.vs;
        if !d.last_sub_line() || vs.eol_annotation_visible == EOLAnnotationVisible::Hidden {
            return;
        }
        let model = d.model.model;
        let st_eol_annotation = model.pdoc().eol_annotation_styled_text(d.line);
        let style_offset = vs.eol_annotation_style_offset as usize;
        let Some(text) = st_eol_annotation.text.filter(|_| valid_styled_text(vs, style_offset, &st_eol_annotation)) else {
            return;
        };
        let eol_annotation_text = &text[..st_eol_annotation.length.min(text.len())];
        let style_number = st_eol_annotation.style + style_offset;
        let style = &vs.styles[style_number];
        let font_text = style.font_ref();

        let ends = Ends(vs.eol_annotation_visible.0 & 0xff);

        let (padding_left, padding_right) = stadium_padding(vs.eol_annotation_visible, d.rc_line.height());

        let width_eol_annotation_text = trunc_i32(surface.width_text_utf8(font_text, eol_annotation_text) + padding_left + padding_right);

        let mut rc_segment = d.rc_line;
        rc_segment.left = Self::left_after_line(d);

        if let Some(fold_display_text) = model.get_fold_display_text(d.line) {
            let width = trunc_i32(surface.width_text(vs.styles[STYLE_FOLD_DISPLAY_TEXT].font_ref(), fold_display_text));
            rc_segment.left += f64::from(width) + vs.ave_char_width;
        }
        rc_segment.right = rc_segment.left + f64::from(width_eol_annotation_text);

        let text_fore = style.fore;
        let text_back = d.text_background(InSelection::None, false, style_number, -1);

        if model.track_line_width {
            // EOL Annotation text border drawn on rc_segment.right with width 1 is the last visible object of the line
            self.update_max_width(rc_segment.right + 1.0);
        }

        if phase.has(DrawPhase::BACK) {
            // This fills in the whole remainder of the line even though
            // it may be double drawing. This is to allow stadiums with
            // curved or angled ends to have the area outside in the correct
            // background colour.
            surface.fill_rectangle_aligned(rc_segment, text_back.into());
            d.fill_line_remainder(surface, rc_segment.right);
        }

        let rc_text = PRectangle::new(rc_segment.left + padding_left, rc_segment.top, rc_segment.right - padding_right, rc_segment.bottom);
        let ybase = rc_text.top + vs.max_ascent;
        let one_phase = self.phases_draw == PhasesDraw::One;

        // For single phase drawing, draw the text then any box over it
        if phase.has(DrawPhase::TEXT) && one_phase {
            surface.draw_text_no_clip_utf8(rc_text, font_text, ybase, eol_annotation_text, text_fore, text_back);
        }

        // Draw any box or stadium shape
        if phase.has(DrawPhase::INDICATORS_BACK) {
            let rc_box = pixel_align_rectangle(rc_segment, 1);

            match vs.eol_annotation_visible {
                EOLAnnotationVisible::Standard => {
                    if !one_phase {
                        surface.fill_rectangle(rc_box, text_back.into());
                    }
                }
                EOLAnnotationVisible::Boxed => {
                    if one_phase {
                        // Draw a rectangular outline around the text
                        surface.rectangle_frame(rc_box, Stroke::thin(text_fore));
                    } else {
                        // Draw with a fill to fill the edges of the rectangle.
                        surface.rectangle_draw(rc_box, FillStroke::new(text_back, text_fore, 1.0));
                    }
                }
                _ => {
                    // Draw an outline around the text in one phase, else with a fill to fill
                    // the edges of the shape.
                    let fill = if one_phase { ColourRGBA::with_alpha(text_back, 0) } else { text_back };
                    surface.stadium(rc_box, FillStroke::new(fill, text_fore, 1.0), ends);
                }
            }
        }

        // For multi-phase drawing draw the text last as transparent over any box
        if phase.has(DrawPhase::TEXT) && !one_phase {
            surface.draw_text_transparent_utf8(rc_text, font_text, ybase, eol_annotation_text, text_fore);
        }
    }

    /// Draws a line of the annotation below the document line.
    pub(super) fn draw_annotation(&mut self, surface: &mut dyn Surface, d: &LineDraw<'_>, phase: DrawPhase) {
        let (vs, ll) = (d.vs, d.ll);
        let model = d.model.model;
        let pdoc = model.pdoc();
        let mut rc_segment = d.rc_line;
        let st_annotation = pdoc.annotation_styled_text(d.line);
        let style_offset = vs.annotation_style_offset as usize;
        if st_annotation.text.is_none() || !valid_styled_text(vs, style_offset, &st_annotation) {
            // No annotation to draw so show bug with COLOUR_BUG
            if phase.has(DrawPhase::BACK) {
                surface.fill_rectangle(rc_segment, COLOUR_BUG.opaque().into());
            }
            return;
        }
        if phase.has(DrawPhase::BACK) {
            surface.fill_rectangle_aligned(rc_segment, vs.styles[0].back.into());
        }
        rc_segment.left = f64::from(d.x_origin);
        let boxed_or_indented = matches!(vs.annotation_visible, AnnotationVisible::Boxed | AnnotationVisible::Indented);
        if model.track_line_width || boxed_or_indented {
            // Only care about calculating width if tracking or need to draw indented box
            let mut width_annotation = widest_line_width(surface, vs, style_offset, &st_annotation);
            if boxed_or_indented {
                width_annotation = width_annotation.wrapping_add(trunc_i32(vs.space_width * 2.0)); // Margins
                let indent = trunc_i32(f64::from(pdoc.get_line_indentation(d.line)) * vs.space_width);
                rc_segment.left = f64::from(d.x_origin.wrapping_add(indent));
                rc_segment.right = rc_segment.left + f64::from(width_annotation);
            }
            self.update_max_width(f64::from(width_annotation));
        }
        let mut start = 0;
        let mut length_annotation = st_annotation.line_length(start);
        for _ in ll.lines..d.sub_line {
            if start >= st_annotation.length {
                break;
            }
            start += length_annotation + 1;
            length_annotation = st_annotation.line_length(start);
        }
        let mut rc_text = rc_segment;
        if phase.has(DrawPhase::BACK) && boxed_or_indented {
            surface.fill_rectangle_aligned(rc_text, vs.styles[st_annotation.style_at(start) + style_offset].back.into());
            rc_text.left += vs.space_width;
        }
        draw_styled_text(surface, vs, style_offset, rc_text, &st_annotation, start, length_annotation, phase);
        if phase.has(DrawPhase::BACK) && (vs.annotation_visible == AnnotationVisible::Boxed) {
            let colour_border = vs.styles[style_offset].fore;
            let rc_border = pixel_align_outside(rc_segment, surface.pixel_divisions());
            let mut draw_side = |edge: Edge| surface.fill_rectangle(side(rc_border, edge, 1.0), colour_border.into());
            draw_side(Edge::Left);
            draw_side(Edge::Right);
            if d.sub_line == ll.lines {
                draw_side(Edge::Top);
            }
            if d.sub_line == ll.lines + pdoc.annotation_lines(d.line) - 1 {
                draw_side(Edge::Bottom);
            }
        }
    }
}
