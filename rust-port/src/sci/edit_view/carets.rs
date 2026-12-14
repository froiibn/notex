// Rust port of the caret drawing of Scintilla's EditView.cxx.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::line_drawing::LineDraw;
use super::EditView;
use crate::sci::geometry::{cpp_max, ColourRGBA, PRectangle, XYPosition};
use crate::sci::position_cache::{byte, byte_slice, ScreenLine};
use crate::sci::scintilla_types::Element;
use crate::sci::surface::Surface;
use crate::sci::view_style::CaretShape;
use crate::sci::Position;

fn draw_block_caret(surface: &mut dyn Surface, d: &LineDraw<'_>, offset: Position, pos_caret: Position, mut rc_caret: PRectangle, caret_colour: ColourRGBA) {
    let (vs, ll) = (d.vs, d.ll);
    let pdoc = d.model.pdoc();
    let line_start = ll.line_start(d.sub_line) as Position;
    let mut pos_before = pos_caret;
    let mut pos_after = pdoc.move_position_outside_char(pos_caret + 1, 1, true);
    let mut num_chars_to_draw = pos_after - pos_caret;

    // Work out where the starting and ending offsets are. We need to
    // see if the previous character shares horizontal space, such as a
    // glyph / combining character. If so we'll need to draw that too.
    let mut offset_first_char = offset;
    let mut offset_last_char = offset + (pos_after - pos_caret);
    while (pos_before > 0) && ((offset_last_char - num_chars_to_draw) >= line_start) {
        if ll.get_width(offset_last_char, offset_last_char - num_chars_to_draw) > 0.0 {
            // The char does not share horizontal space
            break;
        }
        // Char shares horizontal space, update the num_chars to draw
        // Update pos_before to point to the prev char
        pos_before = pdoc.move_position_outside_char(pos_before - 1, -1, true);
        num_chars_to_draw = pos_after - pos_before;
        offset_first_char = offset - (pos_caret - pos_before);
    }

    // See if the next character shares horizontal space, if so we'll
    // need to draw that too.
    offset_first_char = offset_first_char.max(0);
    num_chars_to_draw = offset_last_char - offset_first_char;
    while (offset_last_char < ll.line_start(d.sub_line + 1) as Position) && (offset_last_char <= ll.num_chars_in_line as Position) {
        // Update pos_after to point to the 2nd next char, this is where
        // the next character ends, and 2nd next begins. We'll need
        // to compare these two
        pos_before = pos_after;
        pos_after = pdoc.move_position_outside_char(pos_after + 1, 1, true);
        offset_last_char = offset + (pos_after - pos_caret);
        if ll.get_width(offset_last_char, offset_last_char - (pos_after - pos_before)) > 0.0 {
            // The char does not share horizontal space
            break;
        }
        // Char shares horizontal space, update the num_chars to draw
        num_chars_to_draw = offset_last_char - offset_first_char;
    }

    // We now know what to draw, update the caret drawing rectangle
    rc_caret.left = ll.get_width(offset_first_char, line_start) + f64::from(d.x_origin);
    rc_caret.right = ll.get_width(offset_first_char + num_chars_to_draw, line_start) + f64::from(d.x_origin);

    // Adjust caret position to take into account any word wrapping symbols.
    if (ll.wrap_indent != 0.0) && (line_start != 0) {
        rc_caret.left += ll.wrap_indent;
        rc_caret.right += ll.wrap_indent;
    }

    // This character is where the caret block is, we override the colours
    // (inversed) for drawing the caret here.
    let style = &vs.styles[usize::from(byte(&ll.styles, offset_first_char))];
    let text = byte_slice(&ll.chars, offset_first_char, num_chars_to_draw);
    surface.draw_text_clipped(rc_caret, style.font_ref(), rc_caret.top + vs.max_ascent, text, style.back, caret_colour);
}

impl EditView {
    pub(super) fn draw_carets(&self, surface: &mut dyn Surface, d: &LineDraw<'_>) {
        let (vs, ll) = (d.vs, d.ll);
        let model = d.model.model;
        let pdoc = model.pdoc();
        // When drag is active it is the only caret drawn
        let draw_drag = model.pos_drag.is_valid();
        if !vs.selection.visible && !draw_drag {
            return;
        }
        // For each selection draw
        let carets = if draw_drag { 1 } else { model.sel.count() };
        for r in 0..carets {
            let main_caret = r == model.sel.main();
            let mut pos_caret = if draw_drag { model.pos_drag } else { model.sel.range(r).caret };
            if vs.draw_caret_inside_selection(model.in_overstrike, self.ime_caret_block_override) && !draw_drag && pos_caret > model.sel.range(r).anchor {
                if pos_caret.virtual_space() > 0 {
                    pos_caret.set_virtual_space(pos_caret.virtual_space() - 1);
                } else {
                    pos_caret.set_position(pdoc.move_position_outside_char(pos_caret.position() - 1, -1, true));
                }
            }
            let offset = (pos_caret.position() - d.pos_line_start) as i32;
            if !(ll.in_line(offset, d.sub_line) && offset <= ll.num_chars_before_eol) {
                continue;
            }
            let virtual_offset = pos_caret.virtual_space_width(d.virtual_space_width());
            let line_start = ll.line_start(d.sub_line);
            let mut xpos_caret = ll.get_width(offset as Position, line_start as Position) + virtual_offset;
            if model.bidirectional_enabled() && (pos_caret.virtual_space() == 0) {
                // Get caret point
                let screen_line = ScreenLine::new(ll, d.sub_line, vs, d.rc_line.right, self.tab_width_minimum_pixels);
                if let Some(mut sl_layout) = surface.layout(&screen_line) {
                    // In case of start of line, the cursor should be at the right
                    xpos_caret = sl_layout.x_from_position((offset - line_start) as usize) + virtual_offset;
                }
            }
            if (ll.wrap_indent != 0.0) && (line_start != 0) {
                // Wrapped
                xpos_caret += ll.wrap_indent;
            }
            let caret_blink_state = (model.caret.active && model.caret.on) || (!self.additional_carets_blink && !main_caret);
            let caret_visible_state = self.additional_carets_visible || main_caret;
            if (xpos_caret >= 0.0) && vs.is_caret_visible(main_caret) && (draw_drag || (caret_blink_state && caret_visible_state)) {
                let at_end = pos_caret.position() == pdoc.length() // At end of document
                    || (pos_caret.position() - d.pos_line_start) >= ll.num_chars_in_line as Position; // At end of line
                let mut width_overstrike_caret = if at_end {
                    vs.ave_char_width
                } else {
                    let width_char = pdoc.len_char(pos_caret.position());
                    ll.get_width((offset + width_char) as Position, offset as Position)
                };
                // Make sure block caret visible
                const MINIMUM_BLOCK_CARET_WIDTH: XYPosition = 3.0;
                width_overstrike_caret = cpp_max(width_overstrike_caret, MINIMUM_BLOCK_CARET_WIDTH);

                // Move back slightly so line caret overlaps both character cells unless at start of text area.
                const JUST_OVER_HALF: XYPosition = 0.51_f32 as XYPosition;
                let caret_width_offset = if xpos_caret > 0.0 { JUST_OVER_HALF } else { 0.0 };

                xpos_caret += f64::from(d.x_origin);
                // Dragging text, use a line caret
                let caret_shape = if draw_drag { CaretShape::Line } else { vs.caret_shape_for_mode(model.in_overstrike, main_caret) };
                let mut draw_block = false;
                let mut rc_caret = d.rc_line;
                if !draw_drag && (caret_shape == CaretShape::Bar) && self.draw_overstrike_caret {
                    // Over-strike (insert mode), use a modified bar caret
                    rc_caret.top = rc_caret.bottom - 2.0;
                    rc_caret.left = xpos_caret + 1.0;
                    rc_caret.right = rc_caret.left + width_overstrike_caret - 1.0;
                } else if !draw_drag && ((caret_shape == CaretShape::Block) || self.ime_caret_block_override) {
                    // Block caret
                    rc_caret.left = xpos_caret;
                    draw_block = !at_end && !byte(&ll.chars, offset as Position).is_ascii_control();
                    rc_caret.right = xpos_caret + if draw_block { width_overstrike_caret } else { vs.ave_char_width };
                } else {
                    // Line caret
                    rc_caret.left = (xpos_caret - caret_width_offset).round();
                    rc_caret.right = rc_caret.left + f64::from(vs.caret.width);
                }
                let caret_colour = vs.element_colour_forced(if main_caret { Element::Caret } else { Element::CaretAdditional });
                if draw_block {
                    draw_block_caret(surface, d, offset as Position, pos_caret.position(), rc_caret, caret_colour);
                } else {
                    surface.fill_rectangle_aligned(rc_caret, caret_colour.into());
                }
            }
        }
    }
}
