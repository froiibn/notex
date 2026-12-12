// Rust port of the text drawing of Scintilla's EditView.cxx: the characters of a line,
// visible white space, control characters and indentation guides.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::line_drawing::{draw_text_blob, selection_foreground, LineDraw};
use super::{DrawTabArrowFn, EditView};
use crate::sci::document::ForwardRange;
use crate::sci::geometry::{cpp_max, cpp_min, trunc_i32, ColourRGBA, Interval, PRectangle, Point, Stroke, XYPosition};
use crate::sci::indicator::Indicator;
use crate::sci::per_line::level_is_header;
use crate::sci::position_cache::{byte, byte_slice, BreakFinder, BreakFor, Representation, TextSegment};
use crate::sci::scintilla_types::{
    flag_set, indic_value, Element, IndentView, IndicFlag, IndicatorStyle, PhasesDraw, RepresentationAppearance, TabDrawMode, WhiteSpace,
};
use crate::sci::surface::Surface;
use crate::sci::view_style::{ViewStyle, STYLE_CONTROL_CHAR};
use crate::sci::{Line, Position};

/// A small nudge to avoid floating point precision issues
const EPSILON: XYPosition = 0.0001_f32 as XYPosition;

fn draw_tab_arrow(surface: &mut dyn Surface, rc_tab: PRectangle, ymid: i32, vs_draw: &ViewStyle, stroke: Stroke) {
    let half_width = stroke.width / 2.0;

    let left_stroke = cpp_min(rc_tab.left + 2.0, rc_tab.right - 1.0).round() + half_width;
    let right_stroke = cpp_max(left_stroke, rc_tab.right.round() - 1.0 - half_width);
    let y_mid_aligned = f64::from(ymid) + half_width;
    let arrow_point = Point::new(right_stroke, y_mid_aligned);
    if right_stroke > left_stroke {
        // When not enough room, don't draw the arrow shaft
        surface.line_draw(Point::new(left_stroke, y_mid_aligned), arrow_point, stroke);
    }

    // Draw the arrow head if needed
    if vs_draw.tab_draw_mode == TabDrawMode::LongArrow {
        let mut ydiff = (rc_tab.height() / 2.0).floor();
        let mut xhead = right_stroke - ydiff;
        if xhead <= rc_tab.left {
            ydiff -= rc_tab.left - xhead;
            xhead = rc_tab.left;
        }
        let pts_head = [Point::new(xhead, y_mid_aligned - ydiff), arrow_point, Point::new(xhead, y_mid_aligned + ydiff)];
        surface.poly_line(&pts_head, stroke);
    }
}

/// The colours and place of a text segment, shared by what is drawn for it.
struct SegmentDraw {
    rc_segment: PRectangle,
    style_main: usize,
    text_fore: ColourRGBA,
    text_back: ColourRGBA,
    /// The line of the window is odd and so is the height of a line: dotted indent guides
    /// are then drawn offset by 1 to join together.
    offset_guide: bool,
    draw_whitespace_background: bool,
    /// Same baseline used for all text
    ybase: XYPosition,
}

/// The text colour that indicators set for a segment.
fn indicator_text_fore(d: &LineDraw<'_>, start_pos: Position, mut text_fore: ColourRGBA) -> ColourRGBA {
    for deco in d.model.pdoc().decorations.view() {
        let indicator_value = deco.value_at(start_pos);
        if indicator_value == 0 {
            continue;
        }
        let indicator: &Indicator = &d.vs.indicators[deco.indicator() as usize];
        let hover =
            indicator.is_dynamic() && ForwardRange::new(deco.start_run(start_pos), deco.end_run(start_pos)).contains_character(d.model.hover_indicator_pos);
        if hover {
            if indicator.sac_hover.style == IndicatorStyle::TextFore || indicator.sac_hover.style == IndicatorStyle::ExplorerLink {
                text_fore = indicator.sac_hover.fore;
            }
        } else if indicator.sac_normal.style == IndicatorStyle::TextFore {
            text_fore = if flag_set(indicator.flags().0, IndicFlag::ValueFore.0) {
                ColourRGBA::from_rgb(indicator_value & indic_value::MASK)
            } else {
                indicator.sac_normal.fore
            };
        }
    }
    text_fore
}

impl EditView {
    fn draw_indent_guide(&mut self, surface: &mut dyn Surface, start: XYPosition, rc_segment: PRectangle, highlight: bool, offset: bool) {
        let from = Point::from_ints(0, i32::from(offset));
        let rc_copy_area = PRectangle::new(start + 1.0, rc_segment.top, start + 2.0, rc_segment.bottom);
        let pixmap = if highlight { &mut self.pixmap_indent_guide_highlight } else { &mut self.pixmap_indent_guide };
        if let Some(pixmap) = pixmap {
            surface.copy(rc_copy_area, from, &mut **pixmap);
        }
    }

    /// Draws the indentation guides within one character.
    fn draw_indent_guides_in(&mut self, surface: &mut dyn Surface, d: &LineDraw<'_>, s: &SegmentDraw, interval_character: Interval) {
        let indent_width = f64::from(d.model.pdoc().indent_size()) * d.vs.space_width;
        let first = trunc_i32((interval_character.left + EPSILON) / indent_width);
        let last = (interval_character.right - EPSILON) / indent_width;
        for indent_count in (first..i32::MAX).take_while(|&count| f64::from(count) <= last) {
            if indent_count > 0 {
                let x_indent = (f64::from(indent_count) * indent_width).floor();
                self.draw_indent_guide(surface, x_indent + f64::from(d.x_start), s.rc_segment, f64::from(d.ll.x_highlight_guide) == x_indent, s.offset_guide);
            }
        }
    }

    /// Draws a tab, for which the background may have to be drawn too.
    fn draw_tab(&mut self, surface: &mut dyn Surface, d: &LineDraw<'_>, s: &mut SegmentDraw, i: Position, in_indentation: bool) {
        let vs = d.vs;
        if self.phases_draw == PhasesDraw::One {
            if s.draw_whitespace_background && vs.white_space_visible(in_indentation) {
                s.text_back = vs.element_colour_forced(Element::WhiteSpaceBack).opaque();
            }
            surface.fill_rectangle_aligned(s.rc_segment, s.text_back.into());
        }
        if in_indentation && vs.view_indentation_guides == IndentView::Real {
            self.draw_indent_guides_in(surface, d, s, d.ll.span_byte(i as i32));
        }
        if vs.view_whitespace != WhiteSpace::Invisible && vs.white_space_visible(in_indentation) {
            let rc_segment = s.rc_segment;
            let rc_tab = PRectangle::new(
                rc_segment.left + 1.0,
                rc_segment.top + f64::from(self.tab_arrow_height),
                rc_segment.right - 1.0,
                rc_segment.bottom - vs.max_descent,
            );
            let segment_top = trunc_i32(rc_segment.top).wrapping_add(vs.line_height / 2);
            let white_space_fore = vs.element_colour(Element::WhiteSpace).unwrap_or(s.text_fore);
            let draw: DrawTabArrowFn = self.custom_draw_tab_arrow.unwrap_or(draw_tab_arrow);
            draw(surface, rc_tab, segment_top, vs, Stroke::thin(white_space_fore));
        }
    }

    /// Draws a character that is shown as its representation.
    fn draw_representation(&self, surface: &mut dyn Surface, vs: &ViewStyle, s: &mut SegmentDraw, representation: &Representation) {
        let ctrl_chars_font = vs.styles[STYLE_CONTROL_CHAR].font_ref();
        if vs.control_char_symbol >= i32::from(b' ') {
            // Using one font for all control characters so it can be controlled independently to ensure
            // the box goes around the characters tightly. Seems to be no way to work out what height
            // is taken by an individual character - internal leading gives varying results.
            let cc = [vs.control_char_symbol as u8];
            let text: &[u8] = if cc[0] == 0 { &[] } else { &cc };
            // Inverted text
            surface.draw_text_no_clip(s.rc_segment, ctrl_chars_font, s.ybase, text, s.text_back, s.text_fore);
        } else {
            if flag_set(representation.appearance.0, RepresentationAppearance::Colour.0) {
                s.text_fore = representation.colour;
            }
            if flag_set(representation.appearance.0, RepresentationAppearance::Blob.0) {
                draw_text_blob(surface, vs, s.rc_segment, &representation.string_rep, s.text_back, s.text_fore, self.phases_draw == PhasesDraw::One);
            } else {
                surface.draw_text_transparent_utf8(s.rc_segment, ctrl_chars_font, s.ybase, &representation.string_rep, s.text_fore);
            }
        }
    }

    /// Draws the characters of a segment, or the text shown for an invisible style.
    fn draw_characters(&self, surface: &mut dyn Surface, d: &LineDraw<'_>, s: &SegmentDraw, ts: &TextSegment<'_>) {
        let style = &d.vs.styles[s.style_main];
        let font = style.font_ref();
        let transparent = self.phases_draw != PhasesDraw::One;
        if style.visible {
            let text = byte_slice(&d.ll.chars, ts.start as Position, ts.length as Position);
            if transparent {
                surface.draw_text_transparent(s.rc_segment, font, s.ybase, text, s.text_fore);
            } else {
                surface.draw_text_no_clip(s.rc_segment, font, s.ybase, text, s.text_fore, s.text_back);
            }
        } else {
            let text = style.invisible_representation_text();
            if text.is_empty() {
                return;
            }
            if transparent {
                surface.draw_text_transparent_utf8(s.rc_segment, font, s.ybase, text, s.text_fore);
            } else {
                surface.draw_text_no_clip_utf8(s.rc_segment, font, s.ybase, text, s.text_fore, s.text_back);
            }
        }
    }

    /// Draws the dots and indentation guides of the spaces in a segment.
    fn draw_spaces(&mut self, surface: &mut dyn Surface, d: &LineDraw<'_>, s: &SegmentDraw, ts: &TextSegment<'_>, in_indentation: &mut bool) {
        let (vs, ll) = (d.vs, d.ll);
        for position in ts.start..ts.end() {
            if byte(&ll.chars, position as Position) != b' ' {
                *in_indentation = false;
                continue;
            }
            if vs.view_whitespace != WhiteSpace::Invisible && vs.white_space_visible(*in_indentation) {
                let interval_space = ll.span_byte(position).offset(d.horizontal_offset());
                let xmid = (interval_space.left + interval_space.right) / 2.0;
                if (self.phases_draw == PhasesDraw::One) && s.draw_whitespace_background {
                    let rc_space = d.rc_line.with_horizontal_bounds(interval_space);
                    surface.fill_rectangle_aligned(rc_space, vs.element_colour_forced(Element::WhiteSpaceBack).opaque().into());
                }
                let half_dot_width = vs.whitespace_size / 2;
                let mut rc_dot = PRectangle::new(xmid - f64::from(half_dot_width), s.rc_segment.top + f64::from(vs.line_height / 2), 0.0, 0.0);
                rc_dot.right = rc_dot.left + f64::from(vs.whitespace_size);
                rc_dot.bottom = rc_dot.top + f64::from(vs.whitespace_size);
                surface.fill_rectangle_aligned(rc_dot, vs.element_colour(Element::WhiteSpace).unwrap_or(s.text_fore).into());
            }
            if *in_indentation && vs.view_indentation_guides == IndentView::Real {
                self.draw_indent_guides_in(surface, d, s, ll.span_byte(position));
            }
        }
    }

    pub(super) fn draw_foreground(&mut self, surface: &mut dyn Surface, d: &LineDraw<'_>) {
        let (vs, ll) = (d.vs, d.ll);
        let model = d.model.model;
        let draw_whitespace_background = vs.whitespace_background_drawn() && d.background.is_none();
        let mut in_indentation = d.sub_line == 0; // Do not handle indentation except on first subline.

        // Does not take margin into account but not significant
        let x_start_visible = d.sub_line_start - f64::from(d.x_start);
        let offset_guide = odd(d.line_visible) && odd(vs.line_height as Line);
        let ybase = d.rc_line.top + vs.max_ascent;

        // Foreground drawing loop
        let break_for = if ((self.phases_draw == PhasesDraw::One) && vs.selection_background_drawn()) || vs.selection_text_drawn() {
            BreakFor::ForegroundAndSelection
        } else {
            BreakFor::Foreground
        };
        let mut bf_fore = BreakFinder::new(ll, Some(&model.sel), d.line_range, d.pos_line_start, x_start_visible, break_for, model.pdoc(), &model.reprs, vs);

        while bf_fore.more() {
            let ts = bf_fore.next();
            let i = ts.end() as Position - 1;
            let i_doc = i + d.pos_line_start;

            let horizontal = ll.span(ts.start, ts.end()).offset(d.horizontal_offset());
            // Only try to draw if really visible - enhances performance by not calling environment to
            // draw strings that are completely past the right side of the window.
            if !d.rc_line.intersects_interval(horizontal) {
                if horizontal.left > d.rc_line.right {
                    break;
                }
                continue;
            }
            let style_main = usize::from(byte(&ll.styles, i));
            let mut text_fore = vs.styles[style_main].fore;
            // Hot-spot foreground
            let in_hotspot = model.hotspot.contains_character(i_doc);
            if in_hotspot && let Some(colour_hot_spot) = vs.element_colour(Element::HotSpotActive) {
                text_fore = colour_hot_spot;
            }
            if vs.indicators_set_fore {
                // At least one indicator sets the text colour so see if it applies to this segment
                text_fore = indicator_text_fore(d, ts.start as Position + d.pos_line_start, text_fore);
            }
            let in_selection = d.character_in_selection(i_doc);
            if let Some(selection_fore) = selection_foreground(model, vs, in_selection) {
                text_fore = selection_fore;
            }
            let mut s = SegmentDraw {
                rc_segment: d.rc_line.with_horizontal_bounds(horizontal),
                style_main,
                text_fore,
                text_back: d.text_background(in_selection, in_hotspot, style_main, i),
                offset_guide,
                draw_whitespace_background,
                ybase,
            };
            if let Some(representation) = ts.representation {
                if byte(&ll.chars, i) == b'\t' && vs.tab_draw_mode != TabDrawMode::ControlChar {
                    self.draw_tab(surface, d, &mut s, i, in_indentation);
                } else {
                    in_indentation = false;
                    self.draw_representation(surface, vs, &mut s, representation);
                }
            } else {
                self.draw_characters(surface, d, &s, &ts);
                if vs.view_whitespace != WhiteSpace::Invisible || (in_indentation && vs.view_indentation_guides != IndentView::None) {
                    self.draw_spaces(surface, d, &s, &ts, &mut in_indentation);
                }
            }
            let hotspot_underline = in_hotspot && vs.hotspot_underline;
            if hotspot_underline || vs.styles[style_main].underline {
                let mut rc_ul = s.rc_segment;
                rc_ul.top = ybase + 1.0;
                rc_ul.bottom = ybase + 2.0;
                let colour_underline = if hotspot_underline { vs.element_colour(Element::HotSpotActive).unwrap_or(s.text_fore) } else { s.text_fore };
                surface.fill_rectangle_aligned(rc_ul, colour_underline.into());
            }
        }
    }

    pub(super) fn draw_indent_guides_over_empty(&mut self, surface: &mut dyn Surface, d: &LineDraw<'_>) {
        let (vs, ll) = (d.vs, d.ll);
        let pdoc = d.model.pdoc();
        let look_both = vs.view_indentation_guides == IndentView::LookBoth;
        if !(look_both || vs.view_indentation_guides == IndentView::LookForward) || (d.sub_line != 0) {
            return;
        }
        let mut indent_space = pdoc.get_line_indentation(d.line);
        let mut x_start_text = trunc_i32(ll.get_position(pdoc.get_line_indent_position(d.line) - d.pos_line_start));

        // Find the most recent line with some text

        const LARGE_INDENT: i32 = 100_000;

        const MAX_CHECK: Line = 20;

        let mut line_last_with_text = d.line;
        while line_last_with_text > (d.line - MAX_CHECK).max(0) && pdoc.is_white_line(line_last_with_text) {
            line_last_with_text -= 1;
        }
        if line_last_with_text < d.line {
            x_start_text = LARGE_INDENT; // Don't limit to visible indentation on empty line
            // This line is empty, so use indentation of last line with text
            let mut indent_last_with_text = pdoc.get_line_indentation(line_last_with_text);
            let is_fold_header = level_is_header(pdoc.get_fold_level(line_last_with_text));
            if is_fold_header {
                // Level is one more level than parent
                indent_last_with_text = indent_last_with_text.wrapping_add(pdoc.indent_size());
            }
            // In LookForward mode, previous line only used if it is a fold header
            if look_both || is_fold_header {
                indent_space = indent_space.max(indent_last_with_text);
            }
        }

        let mut line_next_with_text = d.line;
        while line_next_with_text < (d.line + MAX_CHECK).min(pdoc.lines_total()) && pdoc.is_white_line(line_next_with_text) {
            line_next_with_text += 1;
        }
        if line_next_with_text > d.line {
            x_start_text = LARGE_INDENT; // Don't limit to visible indentation on empty line
            // This line is empty, so use indentation of first next line with text
            indent_space = indent_space.max(pdoc.get_line_indentation(line_next_with_text));
        }

        let offset_guide = odd(d.line_visible) && odd(vs.line_height as Line);
        let mut indent_pos = pdoc.indent_size();
        while indent_pos < indent_space {
            let x_indent = (f64::from(indent_pos) * vs.space_width).floor();
            if x_indent < f64::from(x_start_text) {
                self.draw_indent_guide(surface, x_indent + f64::from(d.x_start), d.rc_line, f64::from(ll.x_highlight_guide) == x_indent, offset_guide);
            }
            indent_pos += pdoc.indent_size();
        }
    }
}

const fn odd(value: Line) -> bool {
    value & 1 != 0
}
