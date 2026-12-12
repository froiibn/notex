// Rust port of the drawing of one screen line in Scintilla's EditView.cxx: backgrounds,
// the end of the line, selections and line states. Text, annotations, indicators and
// carets are drawn by the modules beside this one.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::{DrawPhase, EditView, ModelView};
use crate::sci::document::ForwardRange;
use crate::sci::edit_model::{fold_flag, EditModel};
use crate::sci::geometry::{clamp, cpp_min, intersection_rectangle, side, trunc_i32, ColourRGBA, Edge, Interval, PRectangle, Point, XYPosition};
use crate::sci::margin_view::{draw_wrap_marker, DrawWrapMarkerFn};
use crate::sci::per_line::{level_is_header, level_number_part};
use crate::sci::position_cache::{byte, byte_slice, control_character_string, hexits, BreakFinder, BreakFor, LineLayout, Scope, ScreenLine};
use crate::sci::scintilla_types::{
    flag_set, CaretStyle, EOLAnnotationVisible, EdgeVisualStyle, Element, Layer, MarkerSymbol, PhasesDraw, RepresentationAppearance, TabDrawMode, WhiteSpace,
    WrapVisualFlag, WrapVisualLocation, MARKER_MAX,
};
use crate::sci::selection::{InSelection, SelectionPosition, SelectionSegment};
use crate::sci::surface::Surface;
use crate::sci::uni_conversion::utf8_is_ascii;
use crate::sci::view_style::{ColourOptional, ViewStyle, STYLE_BRACE_BAD, STYLE_BRACE_LIGHT, STYLE_CONTROL_CHAR, STYLE_DEFAULT};
use crate::sci::{Line, Position};

/// Shown where nothing should have been drawn.
pub(super) const COLOUR_BUG: ColourRGBA = ColourRGBA::from_components(0xff, 0, 0xfe, 0xf0);

/// The marker numbers set in `marks`, lowest first.
pub(in crate::sci) fn marks_set(marks: i32) -> impl Iterator<Item = usize> {
    (0..=MARKER_MAX).filter(move |&bit| marks & (1_i32 << bit) != 0).map(|bit| bit as usize)
}

/// One screen line of one document line, and where and how it is drawn.
pub(super) struct LineDraw<'a> {
    pub(super) model: ModelView<'a>,
    pub(super) vs: &'a ViewStyle,
    pub(super) ll: &'a LineLayout,
    pub(super) line: Line,
    pub(super) line_visible: Line,
    pub(super) sub_line: i32,
    /// The left of the text area less the horizontal scroll.
    pub(super) x_origin: i32,
    /// `x_origin` with the indentation of wrapped lines.
    pub(super) x_start: i32,
    pub(super) rc_line: PRectangle,
    pub(super) pos_line_start: Position,
    pub(super) line_range: ForwardRange,
    pub(super) line_range_including_end: ForwardRange,
    /// The position in the document line where this screen line starts.
    pub(super) sub_line_start: XYPosition,
    /// Something that overrides the line background colour.
    pub(super) background: ColourOptional,
}

impl<'a> LineDraw<'a> {
    #[allow(clippy::too_many_arguments, reason = "collects the arguments of the original's drawing functions")]
    pub(super) fn new(model: ModelView<'a>, vs: &'a ViewStyle, ll: &'a LineLayout, line: Line, line_visible: Line, x_origin: i32, rc_line: PRectangle, sub_line: i32) -> Self {
        let line_range = ForwardRange::from_range(ll.sub_line_range(sub_line, Scope::VisibleOnly));
        Self {
            model,
            vs,
            ll,
            line,
            line_visible,
            sub_line,
            x_origin,
            x_start: x_origin.wrapping_add(if sub_line > 0 { trunc_i32(ll.wrap_indent) } else { 0 }),
            rc_line,
            pos_line_start: model.pdoc().line_start(line),
            line_range,
            line_range_including_end: ForwardRange::from_range(ll.sub_line_range(sub_line, Scope::IncludeEnd)),
            sub_line_start: ll.get_position(line_range.first()),
            background: vs.background(model.get_mark(line), model.caret.active, ll.contains_caret),
        }
    }

    pub(super) fn last_sub_line(&self) -> bool {
        self.sub_line == self.ll.lines - 1
    }

    /// From positions in the layout to the window.
    pub(super) fn horizontal_offset(&self) -> XYPosition {
        f64::from(self.x_start) - self.sub_line_start
    }

    /// The width of virtual space characters after the line.
    pub(super) fn virtual_space_width(&self) -> XYPosition {
        self.vs.styles[self.ll.end_line_style() as usize].measurements.space_width
    }

    pub(super) fn indented_by_wrap(&self) -> bool {
        (self.ll.wrap_indent != 0.0) && (self.line_range.first() != 0)
    }

    fn line_frame_opaque(&self) -> bool {
        self.vs.is_line_frame_opaque(self.model.caret.active, self.ll.contains_caret)
    }

    /// Whether a character is selected, leaving out the caret that the curses platform's
    /// terminal draws itself.
    pub(super) fn character_in_selection(&self, i_doc: Position) -> InSelection {
        if !self.vs.selection.visible {
            return InSelection::None;
        }
        let in_selection = self.model.sel.character_in_selection(i_doc);
        if flag_set(self.vs.caret.style.0, CaretStyle::Curses.0) && (in_selection == InSelection::Main) {
            return character_in_curses_selection(i_doc, self.model.model, self.vs);
        }
        in_selection
    }

    pub(super) fn text_background(&self, in_selection: InSelection, in_hotspot: bool, style_main: usize, i: Position) -> ColourRGBA {
        let (vs, ll) = (self.vs, self.ll);
        if in_selection != InSelection::None && (vs.selection.layer == Layer::Base) {
            return selection_background(self.model.model, vs, in_selection).opaque();
        }
        if (vs.edge_state == EdgeVisualStyle::Background) && (i >= ll.edge_column as Position) && (i < ll.num_chars_before_eol as Position) {
            return vs.the_edge.colour;
        }
        if in_hotspot && let Some(colour_hot_spot_back) = vs.element_colour(Element::HotSpotActiveBack) {
            return colour_hot_spot_back.opaque();
        }
        if let Some(background) = self.background
            && (style_main != STYLE_BRACE_LIGHT)
            && (style_main != STYLE_BRACE_BAD)
        {
            return background;
        }
        vs.styles[style_main].back
    }

    pub(super) fn fill_line_remainder(&self, surface: &mut dyn Surface, left: XYPosition) {
        if self.rc_line.empty() {
            return;
        }
        let vs = self.vs;
        let eol_in_selection = if vs.selection.visible && self.last_sub_line() { self.model.line_end_in_selection(self.line) } else { InSelection::None };
        let draw_eol_selection = eol_in_selection != InSelection::None && vs.selection.eol_filled && (self.line < self.model.pdoc().lines_total() - 1);

        let rc_area = clamp(self.rc_line, Edge::Left, left); // Limit to right side of line from 'left'

        let selection_back = selection_background(self.model.model, vs, eol_in_selection);
        let base = if draw_eol_selection && (vs.selection.layer == Layer::Base) { selection_back } else { self.background_after_text() };
        surface.fill_rectangle_aligned(rc_area, base.opaque().into());
        if draw_eol_selection && (vs.selection.layer != Layer::Base) {
            // This may be translucent
            surface.fill_rectangle_aligned(rc_area, selection_back.into());
        }
    }

    /// The colour of the line after its text when that is not selected.
    fn background_after_text(&self) -> ColourRGBA {
        let style_last = &self.vs.styles[self.ll.last_style() as usize];
        self.background.unwrap_or(if style_last.eol_filled { style_last.back } else { self.vs.styles[STYLE_DEFAULT].back })
    }
}

// Selection background colours are always defined, the unwrap_or is to show if bug

pub(super) fn selection_background(model: &EditModel, vs_draw: &ViewStyle, in_selection: InSelection) -> ColourRGBA {
    if in_selection == InSelection::None {
        return COLOUR_BUG; // Not selected is a bug
    }

    let mut element = Element::SelectionBack;
    if in_selection == InSelection::Additional {
        element = Element::SelectionAdditionalBack;
    }
    if !model.primary_selection {
        element = Element::SelectionSecondaryBack;
    }
    if !model.has_focus {
        if in_selection == InSelection::Additional
            && let Some(colour) = vs_draw.element_colour(Element::SelectionInactiveAdditionalBack)
        {
            return colour;
        }
        if let Some(colour) = vs_draw.element_colour(Element::SelectionInactiveBack) {
            return colour;
        }
    }
    vs_draw.element_colour(element).unwrap_or(COLOUR_BUG)
}

pub(super) fn selection_foreground(model: &EditModel, vs_draw: &ViewStyle, in_selection: InSelection) -> ColourOptional {
    if in_selection == InSelection::None {
        return None;
    }
    let mut element = Element::SelectionText;
    if in_selection == InSelection::Additional {
        element = Element::SelectionAdditionalText;
    }
    if !model.primary_selection {
        // Secondary selection
        element = Element::SelectionSecondaryText;
    }
    if !model.has_focus {
        if in_selection == InSelection::Additional
            && let Some(colour) = vs_draw.element_colour(Element::SelectionInactiveAdditionalText)
        {
            return Some(colour);
        }
        element = Element::SelectionInactiveText;
    }
    vs_draw.element_colour(element)
}

/// On the curses platform, the terminal is drawing its own caret, so if the caret is within
/// the main selection, do not draw the selection at that position.
/// Use i_doc from draw_background and draw_foreground here because TextSegment has been adjusted
/// such that, if the caret is inside the main selection, the beginning or end of that selection
/// is at the end of a text segment.
/// This function should only be called if i_doc is within the main selection.
fn character_in_curses_selection(i_doc: Position, model: &EditModel, vs_draw: &ViewStyle) -> InSelection {
    let main = model.sel.range_main();
    let pos_caret = main.caret;
    let caret_at_start = pos_caret < main.anchor && pos_caret.position() == i_doc;
    let caret_at_end = pos_caret > main.anchor
        && vs_draw.draw_caret_inside_selection(false, false)
        && model.pdoc().move_position_outside_char(pos_caret.position() - 1, -1, true) == i_doc;
    if caret_at_start || caret_at_end { InSelection::None } else { InSelection::Main }
}

/// Draw inverted text in a filled rectangle but omit the 4 corner pixels so appears rounded.
pub(super) fn draw_text_blob(surface: &mut dyn Surface, vs_draw: &ViewStyle, rc_segment: PRectangle, text: &[u8], text_back: ColourRGBA, text_fore: ColourRGBA, fill_background: bool) {
    if rc_segment.empty() {
        return;
    }
    if fill_background {
        surface.fill_rectangle_aligned(rc_segment, text_back.into());
    }
    let style = &vs_draw.styles[STYLE_CONTROL_CHAR];
    let normal_char_height = trunc_i32(style.measurements.capital_height.ceil());
    let mut rc_c_char = rc_segment;
    rc_c_char.left += 1.0;
    rc_c_char.top = rc_segment.top + vs_draw.max_ascent - f64::from(normal_char_height);
    rc_c_char.bottom = rc_segment.top + vs_draw.max_ascent + 1.0;

    // Ensure pixels to left and right coloured for central part avoiding top and bottom
    // pixels which will be drawn by draw_text_clipped_utf8.
    let rc_central = rc_c_char.inset_point(Point::new(0.0, 1.0));
    surface.fill_rectangle_aligned(rc_central, text_fore.into());

    let rc_char = rc_c_char.inset_point(Point::new(1.0, 0.0));
    // Inverted text
    surface.draw_text_clipped_utf8(rc_char, style.font_ref(), rc_segment.top + vs_draw.max_ascent, text, text_back, text_fore);
}

fn draw_marker_for_wrap(surface: &mut dyn Surface, rc_place: PRectangle, is_end_marker: bool, wrap_colour: ColourRGBA, custom: Option<DrawWrapMarkerFn>) {
    custom.unwrap_or(draw_wrap_marker)(surface, rc_place, is_end_marker, wrap_colour);
}

fn draw_wrap_indent_and_marker(surface: &mut dyn Surface, d: &LineDraw<'_>, custom_draw_wrap_marker: Option<DrawWrapMarkerFn>) {
    let vs = d.vs;
    // default background here..
    surface.fill_rectangle_aligned(d.rc_line, d.background.unwrap_or(vs.styles[STYLE_DEFAULT].back).into());

    if d.line_frame_opaque() {
        // Draw left of frame under marker
        surface.fill_rectangle_aligned(side(d.rc_line, Edge::Left, f64::from(vs.get_frame_width())), vs.element_colour_forced(Element::CaretLineBack).opaque().into());
    }

    if flag_set(vs.wrap.visual_flags.0, WrapVisualFlag::Start.0) {
        // draw continuation rect
        let mut rc_place = d.rc_line;

        rc_place.left = f64::from(d.x_origin);
        rc_place.right = rc_place.left + d.ll.wrap_indent;

        if flag_set(vs.wrap.visual_flags_location.0, WrapVisualLocation::StartByText.0) {
            rc_place.left = rc_place.right - vs.ave_char_width;
        } else {
            rc_place.right = rc_place.left + vs.ave_char_width;
        }

        draw_marker_for_wrap(surface, rc_place, false, vs.wrap_colour(), custom_draw_wrap_marker);
    }
}

fn draw_background(surface: &mut dyn Surface, d: &LineDraw<'_>) {
    let (vs, ll) = (d.vs, d.ll);
    let model = d.model.model;
    let mut in_indentation = d.sub_line == 0; // Do not handle indentation except on first subline.
    let horizontal_offset = d.horizontal_offset();
    // Does not take margin into account but not significant
    let x_start_visible = d.sub_line_start - f64::from(d.x_start);

    let break_for = if vs.selection_background_drawn() { BreakFor::Selection } else { BreakFor::Text };
    let mut bf_back = BreakFinder::new(ll, Some(&model.sel), d.line_range, d.pos_line_start, x_start_visible, break_for, model.pdoc(), &model.reprs, vs);

    let draw_whitespace_background = vs.whitespace_background_drawn() && d.background.is_none();

    // Background drawing loop
    while bf_back.more() {
        let ts = bf_back.next();
        let i = ts.end() as Position - 1;
        let i_doc = i + d.pos_line_start;

        let horizontal = ll.span(ts.start, ts.end()).offset(horizontal_offset);
        // Only try to draw if really visible - enhances performance by not calling environment to
        // draw strings that are completely past the right side of the window.
        if !horizontal.empty() && d.rc_line.intersects_interval(horizontal) {
            let rc_segment = intersection_rectangle(d.rc_line, horizontal);

            let in_selection = d.character_in_selection(i_doc);
            let in_hotspot = model.hotspot.contains_character(i_doc);
            let mut text_back = d.text_background(in_selection, in_hotspot, usize::from(byte(&ll.styles, i)), i);
            if ts.representation.is_some() {
                if byte(&ll.chars, i) == b'\t' && vs.tab_draw_mode != TabDrawMode::ControlChar {
                    // Tab display
                    if draw_whitespace_background && vs.white_space_visible(in_indentation) {
                        text_back = vs.element_colour_forced(Element::WhiteSpaceBack).opaque();
                    }
                } else {
                    // Blob display
                    in_indentation = false;
                }
            }
            surface.fill_rectangle_aligned(rc_segment, text_back.into());
            if ts.representation.is_none() && vs.view_whitespace != WhiteSpace::Invisible {
                // Normal text display
                let mut cpos = ts.start;
                while cpos < ts.end() {
                    let spaces = byte_slice(&ll.chars, cpos as Position, (ts.end() - cpos) as Position).iter().take_while(|&&ch| ch == b' ').count() as i32;
                    if spaces != 0 {
                        if draw_whitespace_background && vs.white_space_visible(in_indentation) {
                            let rc_space = intersection_rectangle(d.rc_line, ll.span(cpos, cpos + spaces).offset(horizontal_offset));
                            surface.fill_rectangle_aligned(rc_space, vs.element_colour_forced(Element::WhiteSpaceBack).opaque().into());
                        }
                        cpos += spaces;
                    } else {
                        in_indentation = false;
                        cpos += 1;
                    }
                }
            }
        } else if horizontal.left > d.rc_line.right {
            break;
        }
    }
}

fn draw_edge_line(surface: &mut dyn Surface, d: &LineDraw<'_>) {
    let vs = d.vs;
    let mut draw_edge = |column: i32, colour: ColourRGBA| {
        let mut rc_segment = d.rc_line;
        let edge_x = trunc_i32(f64::from(column) * vs.space_width);
        rc_segment.left = f64::from(edge_x.wrapping_add(d.x_start));
        if d.indented_by_wrap() {
            rc_segment.left -= d.ll.wrap_indent;
        }
        rc_segment.right = rc_segment.left + 1.0;
        surface.fill_rectangle_aligned(rc_segment, colour.into());
    };
    match vs.edge_state {
        EdgeVisualStyle::Line => draw_edge(vs.the_edge.column, vs.the_edge.colour),
        EdgeVisualStyle::MultiLine => {
            for edge in vs.the_multi_edge.iter().filter(|edge| edge.column >= 0) {
                draw_edge(edge.column, edge.colour);
            }
        }
        _ => {}
    }
}

/// The two pixels at the bottom of the line where underline markers are drawn.
fn underline_of(rc_line: PRectangle) -> PRectangle {
    PRectangle { top: rc_line.bottom - 2.0, ..rc_line }
}

/// Draw underline mark as part of background if on base layer
fn draw_mark_underline(surface: &mut dyn Surface, d: &LineDraw<'_>) {
    for marker in marks_set(d.model.get_mark(d.line)).map(|bit| &d.vs.markers[bit]) {
        if (marker.mark_type == MarkerSymbol::Underline) && (marker.layer == Layer::Base) {
            surface.fill_rectangle_aligned(underline_of(d.rc_line), marker.back.into());
        }
    }
}

fn draw_translucent_selection(surface: &mut dyn Surface, d: &LineDraw<'_>, tab_width_minimum_pixels: i32, layer: Layer) {
    let (vs, ll) = (d.vs, d.ll);
    if vs.selection.layer != layer {
        return;
    }
    let model = d.model.model;
    let horizontal_offset = d.horizontal_offset();
    // For each selection draw
    let virtual_spaces = if d.last_sub_line() { model.virtual_space_for_line(d.line) } else { 0 };
    let pos_start = SelectionPosition::at(d.pos_line_start + d.line_range.first());
    let pos_end = SelectionPosition::new(d.pos_line_start + d.line_range.last(), virtual_spaces);
    let virtual_space_range = SelectionSegment::new(pos_start, pos_end);
    for r in 0..model.sel.count() {
        let portion = model.sel.range(r).intersect(virtual_space_range);
        if portion.empty() {
            continue;
        }
        let portion_in_line = portion.subtract(d.pos_line_start);
        let selection_back = selection_background(model, vs, model.sel.range_type(r));
        let space_width = d.virtual_space_width();
        let interval_virtual = Interval::new(portion.start.virtual_space_width(space_width), portion.end.virtual_space_width(space_width));
        if model.bidirectional_enabled() {
            let portion_in_sub_line = portion_in_line.subtract(d.line_range.first());

            let screen_line = ScreenLine::new(ll, d.sub_line, vs, d.rc_line.right, tab_width_minimum_pixels);
            if let Some(mut sl_layout) = surface.layout(&screen_line) {
                for interval in sl_layout.find_range_intervals(portion_in_sub_line.start.position() as usize, portion_in_sub_line.end.position() as usize) {
                    let rc_selection = d.rc_line.with_horizontal_bounds(interval.offset(f64::from(d.x_start)));
                    surface.fill_rectangle_aligned(rc_selection, selection_back.into());
                }
            }

            if portion.end.virtual_space() != 0 {
                let x_start_virtual = ll.get_position(d.line_range.last()) + horizontal_offset;
                let rc_segment = d.rc_line.with_horizontal_bounds(interval_virtual.offset(x_start_virtual));
                surface.fill_rectangle_aligned(rc_segment, selection_back.into());
            }
        } else {
            let mut interval_segment = ll.span(portion_in_line.start.position() as i32, portion_in_line.end.position() as i32).offset(horizontal_offset);
            interval_segment.left += interval_virtual.left;
            interval_segment.right += interval_virtual.right;
            if d.indented_by_wrap()
                && (portion_in_line.start.position() == d.line_range.first())
                && model.sel.range(r).contains_character(portion.start.position() - 1)
            {
                // indentation added to x_start was truncated to int, so we do the same here
                interval_segment.left -= f64::from(trunc_i32(ll.wrap_indent));
            }
            let rc_segment = intersection_rectangle(d.rc_line, interval_segment);
            if rc_segment.right > d.rc_line.left {
                surface.fill_rectangle_aligned(rc_segment, selection_back.into());
            }
        }
    }
}

fn draw_caret_line_framed(surface: &mut dyn Surface, d: &LineDraw<'_>) {
    let (vs, rc_line) = (d.vs, d.rc_line);
    let Some(caretline_back) = vs.element_colour(Element::CaretLineBack) else {
        return;
    };

    let base = vs.caret_line.layer == Layer::Base;
    let each_sub_line = vs.caret_line.sub_line;
    let first = d.sub_line == 0;
    let last = d.last_sub_line();
    let colour_frame = if base { caretline_back.opaque() } else { caretline_back };

    let width = f64::from(vs.get_frame_width());

    // Avoid double drawing the corners by removing the left and right sides when drawing top and bottom borders
    let rc_without_left_right = rc_line.inset_point(Point::new(width, 0.0));

    let mut draw_side = |rc: PRectangle, edge: Edge| surface.fill_rectangle_aligned(side(rc, edge, width), colour_frame.into());
    if first || d.ll.wrap_indent == 0.0 || !base || each_sub_line {
        draw_side(rc_line, Edge::Left);
    }
    if first || each_sub_line {
        draw_side(rc_without_left_right, Edge::Top);
    }
    if last || !base || each_sub_line {
        draw_side(rc_line, Edge::Right);
    }
    if last || each_sub_line {
        draw_side(rc_without_left_right, Edge::Bottom);
    }
}

/// Draw any translucent whole line states
fn draw_translucent_line_state(surface: &mut dyn Surface, d: &LineDraw<'_>, layer: Layer) {
    let vs = d.vs;
    if (d.model.caret.active || vs.caret_line.always_show)
        && vs.element_colour(Element::CaretLineBack).is_some()
        && d.ll.contains_caret
        && vs.caret_line.layer == layer
    {
        if vs.caret_line.frame != 0 {
            draw_caret_line_framed(surface, d);
        } else {
            surface.fill_rectangle_aligned(d.rc_line, vs.element_colour_forced(Element::CaretLineBack).into());
        }
    }
    let marks_of_line = d.model.get_mark(d.line);
    for marker in marks_set(marks_of_line & vs.mask_draw_in_text).map(|bit| &vs.markers[bit]).filter(|marker| marker.layer == layer) {
        if marker.mark_type == MarkerSymbol::Background {
            surface.fill_rectangle_aligned(d.rc_line, marker.back_with_alpha().into());
        } else if marker.mark_type == MarkerSymbol::Underline {
            surface.fill_rectangle_aligned(underline_of(d.rc_line), marker.back_with_alpha().into());
        }
    }
    for marker in marks_set(marks_of_line & vs.mask_in_line).map(|bit| &vs.markers[bit]).filter(|marker| marker.layer == layer) {
        surface.fill_rectangle_aligned(d.rc_line, marker.back_with_alpha().into());
    }
}

pub(super) fn draw_fold_lines(surface: &mut dyn Surface, d: &LineDraw<'_>) {
    let model = d.model.model;
    let last_sub_line = d.last_sub_line();
    let expanded = model.pcs.expanded(d.line);
    let level = model.pdoc().get_fold_level(d.line);
    let level_next = model.pdoc().get_fold_level(d.line + 1);
    if level_is_header(level) && (level_number_part(level) < level_number_part(level_next)) {
        let fold_line_colour = d.vs.element_colour(Element::FoldLine).unwrap_or(d.vs.styles[STYLE_DEFAULT].fore);
        // Paint the line above the fold
        if (d.sub_line == 0) && flag_set(model.fold_flags, if expanded { fold_flag::LINE_BEFORE_EXPANDED } else { fold_flag::LINE_BEFORE_CONTRACTED }) {
            surface.fill_rectangle_aligned(side(d.rc_line, Edge::Top, 1.0), fold_line_colour.into());
        }
        // Paint the line below the fold
        if last_sub_line && flag_set(model.fold_flags, if expanded { fold_flag::LINE_AFTER_EXPANDED } else { fold_flag::LINE_AFTER_CONTRACTED }) {
            surface.fill_rectangle_aligned(side(d.rc_line, Edge::Bottom, 1.0), fold_line_colour.into());
            // If contracted fold line drawn then don't overwrite with hidden line
            // as fold lines are more specific then hidden lines.
            if !expanded {
                return;
            }
        }
    }
    if last_sub_line
        && model.pcs.visible(d.line)
        && !model.pcs.visible(d.line + 1)
        && let Some(hidden_line_colour) = d.vs.element_colour(Element::HiddenLine)
    {
        surface.fill_rectangle_aligned(side(d.rc_line, Edge::Bottom, 1.0), hidden_line_colour.into());
    }
}

impl EditView {
    /// Fill the virtual space and show selections within it.
    fn draw_virtual_space(surface: &mut dyn Surface, d: &LineDraw<'_>, x_eol: XYPosition, virtual_spaces: Position, virtual_space: XYPosition, space_width: XYPosition) {
        let (vs, ll) = (d.vs, d.ll);
        let model = d.model.model;
        let x_start = f64::from(d.x_start);
        let interval_virtual = Interval::from_left_and_width(x_eol + x_start, virtual_space);
        let background_fill = d.background.unwrap_or(vs.styles[ll.last_style() as usize].back);
        surface.fill_rectangle_aligned(d.rc_line.with_horizontal_bounds(interval_virtual), background_fill.into());
        if !(vs.selection.visible && (vs.selection.layer == Layer::Base)) {
            return;
        }
        let pos_line_end = d.pos_line_start + ll.num_chars_before_eol as Position;
        let virtual_space_range = SelectionSegment::new(SelectionPosition::at(pos_line_end), SelectionPosition::new(pos_line_end, virtual_spaces));
        for r in 0..model.sel.count() {
            let portion = model.sel.range(r).intersect(virtual_space_range);
            if !portion.empty() {
                let x_of = |sp: SelectionPosition| {
                    x_start + ll.get_position(sp.position() - d.pos_line_start) - d.sub_line_start + sp.virtual_space_width(space_width)
                };
                let mut rc_segment = d.rc_line;
                rc_segment.left = x_of(portion.start);
                rc_segment.right = x_of(portion.end);
                rc_segment.left = if rc_segment.left > d.rc_line.left { rc_segment.left } else { d.rc_line.left };
                rc_segment.right = if rc_segment.right < d.rc_line.right { rc_segment.right } else { d.rc_line.right };
                surface.fill_rectangle_aligned(rc_segment, selection_background(model, vs, model.sel.range_type(r)).opaque().into());
            }
        }
    }

    /// Draw the [CR], [LF], or [CR][LF] blobs if visible line ends are on.
    /// Returns their width.
    fn draw_eol_blobs(&self, surface: &mut dyn Surface, d: &LineDraw<'_>, eol_in_selection: InSelection, draw_eol_selection: bool, virtual_space: XYPosition) -> XYPosition {
        let (vs, ll) = (d.vs, d.ll);
        let model = d.model.model;
        let selection_back = selection_background(model, vs, eol_in_selection);
        let mut blobs_width = 0.0;
        let mut eol_pos = ll.num_chars_before_eol;
        while eol_pos < ll.num_chars_in_line {
            let style_main = usize::from(byte(&ll.styles, eol_pos as Position));
            let mut text_fore = selection_foreground(model, vs, eol_in_selection).unwrap_or(vs.styles[style_main].fore);
            let rest = byte_slice(&ll.chars, eol_pos as Position, (ll.num_chars_in_line - eol_pos) as Position);
            let repr_whole = model.reprs.representation_from_character(rest);
            let width_bytes = if repr_whole.is_some() { rest.len() as i32 } else { 1 };
            // If no representation of whole line end try first byte.
            let repr = repr_whole.or_else(|| model.reprs.representation_from_character(&rest[..rest.len().min(1)]));
            let ch_eol = rest.first().copied().unwrap_or(0);
            let hexits = hexits(i32::from(ch_eol));
            let mut appearance = RepresentationAppearance::Blob;
            let ctrl_char: &[u8] = if let Some(repr) = repr {
                appearance = repr.appearance;
                if flag_set(appearance.0, RepresentationAppearance::Colour.0) {
                    text_fore = repr.colour;
                }
                &repr.string_rep
            } else if utf8_is_ascii(ch_eol) {
                control_character_string(ch_eol).as_bytes()
            } else {
                &hexits
            };

            let rc_blob = d.rc_line.with_horizontal_bounds(ll.span(eol_pos, eol_pos + width_bytes).offset(d.horizontal_offset() + virtual_space));
            blobs_width += rc_blob.width();
            let text_back = d.text_background(eol_in_selection, false, style_main, eol_pos as Position);
            if draw_eol_selection && (vs.selection.layer == Layer::Base) {
                surface.fill_rectangle_aligned(rc_blob, selection_back.opaque().into());
            } else {
                surface.fill_rectangle_aligned(rc_blob, text_back.into());
            }
            let mut blob_text = text_back;
            if draw_eol_selection && (vs.selection.layer == Layer::UnderText) {
                surface.fill_rectangle_aligned(rc_blob, selection_back.into());
                blob_text = text_back.mixed_with_proportion(selection_back, f64::from(selection_back.get_alpha_component()));
            }
            if flag_set(appearance.0, RepresentationAppearance::Blob.0) {
                draw_text_blob(surface, vs, rc_blob, ctrl_char, blob_text, text_fore, self.phases_draw == PhasesDraw::One);
            } else {
                surface.draw_text_transparent_utf8(rc_blob, vs.styles[STYLE_CONTROL_CHAR].font_ref(), rc_blob.top + vs.max_ascent, ctrl_char, text_fore);
            }
            if draw_eol_selection && (vs.selection.layer == Layer::OverText) {
                surface.fill_rectangle_aligned(rc_blob, selection_back.into());
            }
            eol_pos += width_bytes;
        }
        blobs_width
    }

    fn draw_eol(&self, surface: &mut dyn Surface, d: &LineDraw<'_>) {
        let (vs, ll, rc_line) = (d.vs, d.ll, d.rc_line);
        let model = d.model.model;
        let x_start = f64::from(d.x_start);

        let last_sub_line = d.last_sub_line();
        let virtual_spaces = if last_sub_line { model.virtual_space_for_line(d.line) } else { 0 };
        let space_width = if last_sub_line { d.virtual_space_width() } else { 0.0 };
        let virtual_space = virtual_spaces as XYPosition * space_width;
        let x_eol = ll.get_position(d.line_range.last()) - d.sub_line_start;

        if virtual_space > 0.0 {
            Self::draw_virtual_space(surface, d, x_eol, virtual_spaces, virtual_space, space_width);
        }

        let eol_in_selection = if vs.selection.visible && last_sub_line { model.line_end_in_selection(d.line) } else { InSelection::None };
        let last_line = d.line >= (model.pdoc().lines_total() - 1);
        let draw_eol_selection = eol_in_selection != InSelection::None && !last_line;

        let selection_back = selection_background(model, vs, eol_in_selection);

        let blobs_width = if last_sub_line { self.draw_eol_blobs(surface, d, eol_in_selection, draw_eol_selection, virtual_space) } else { 0.0 };

        // Draw the eol-is-selected rectangle
        let rc_eol_is_selected = rc_line.with_horizontal_bounds(Interval::from_left_and_width(x_eol + x_start + virtual_space + blobs_width, vs.ave_char_width));
        let base = if draw_eol_selection && (vs.selection.layer == Layer::Base) { selection_back } else { d.background_after_text() };
        surface.fill_rectangle_aligned(rc_eol_is_selected, base.opaque().into());
        if draw_eol_selection && (vs.selection.layer != Layer::Base) {
            surface.fill_rectangle_aligned(rc_eol_is_selected, selection_back.into());
        }

        let draw_eol_annotation_styled_text =
            (vs.eol_annotation_visible != EOLAnnotationVisible::Hidden) && model.pdoc().eol_annotation_styled_text(d.line).text.is_some();
        if !last_sub_line || (model.get_fold_display_text(d.line).is_none() && !draw_eol_annotation_styled_text) {
            // Fill the remainder of the line
            d.fill_line_remainder(surface, rc_eol_is_selected.right);
        }

        let mut draw_wrap_mark_end = false;

        if d.sub_line + 1 < ll.lines {
            if flag_set(vs.wrap.visual_flags.0, WrapVisualFlag::End.0) {
                draw_wrap_mark_end = ll.line_start(d.sub_line + 1) != 0;
            }
            if d.line_frame_opaque() {
                // Draw right of frame under marker
                surface.fill_rectangle_aligned(side(rc_line, Edge::Right, f64::from(vs.get_frame_width())), vs.element_colour_forced(Element::CaretLineBack).opaque().into());
            }
        }

        if draw_wrap_mark_end {
            let mut rc_place = rc_line;
            let max_left = rc_line.right - vs.ave_char_width;

            if flag_set(vs.wrap.visual_flags_location.0, WrapVisualLocation::EndByText.0) {
                rc_place.left = cpp_min(x_eol + x_start + virtual_space, max_left);
                rc_place.right = rc_place.left + vs.ave_char_width;
            } else {
                // rc_line is clipped to text area
                rc_place.right = rc_line.right;
                rc_place.left = max_left;
            }
            draw_marker_for_wrap(surface, rc_place, true, vs.wrap_colour(), self.custom_draw_wrap_marker);
        }
    }

    pub(super) fn draw_line(&mut self, surface: &mut dyn Surface, d: &LineDraw<'_>, mut phase: DrawPhase) {
        if d.sub_line >= d.ll.lines {
            self.draw_annotation(surface, d, phase);
            return; // No further drawing
        }

        let clip_line = !self.buffered_draw && !self.lines_overlap();
        if clip_line {
            surface.set_clip(d.rc_line);
        }

        if (d.ll.wrap_indent != 0.0) && (d.sub_line > 0) && phase.has(DrawPhase::BACK) {
            draw_wrap_indent_and_marker(surface, d, self.custom_draw_wrap_marker);
        }

        if self.phases_draw != PhasesDraw::One {
            if phase.has(DrawPhase::BACK) {
                draw_background(surface, d);
                self.draw_fold_display_text(surface, d, DrawPhase::BACK);
                self.draw_eol_annotation_text(surface, d, DrawPhase::BACK);
                // Remove BACK to not draw again in draw_fold_display_text
                phase = phase.without(DrawPhase::BACK);
                self.draw_eol(surface, d);
                if d.line_frame_opaque() {
                    draw_caret_line_framed(surface, d);
                }
            }

            if phase.has(DrawPhase::INDICATORS_BACK) {
                self.draw_indicators(surface, d, true);
                draw_edge_line(surface, d);
                draw_mark_underline(surface, d);
            }
        }

        if phase.has(DrawPhase::TEXT) {
            if d.vs.selection.visible {
                draw_translucent_selection(surface, d, self.tab_width_minimum_pixels, Layer::UnderText);
            }
            draw_translucent_line_state(surface, d, Layer::UnderText);
            self.draw_foreground(surface, d);
        }

        if phase.has(DrawPhase::INDENTATION_GUIDES) {
            self.draw_indent_guides_over_empty(surface, d);
        }

        if phase.has(DrawPhase::INDICATORS_FORE) {
            self.draw_indicators(surface, d, false);
        }

        self.draw_fold_display_text(surface, d, phase);
        self.draw_eol_annotation_text(surface, d, phase);

        if self.phases_draw == PhasesDraw::One {
            self.draw_eol(surface, d);
            if d.line_frame_opaque() {
                draw_caret_line_framed(surface, d);
            }
            draw_edge_line(surface, d);
            draw_mark_underline(surface, d);
        }

        if d.vs.selection.visible && phase.has(DrawPhase::SELECTION_TRANSLUCENT) {
            draw_translucent_selection(surface, d, self.tab_width_minimum_pixels, Layer::OverText);
        }

        if phase.has(DrawPhase::LINE_TRANSLUCENT) {
            draw_translucent_line_state(surface, d, Layer::OverText);
        }

        if clip_line {
            surface.pop_clip();
        }
    }
}
