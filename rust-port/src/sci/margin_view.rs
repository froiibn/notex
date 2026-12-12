// Rust port of Scintilla's MarginView.h and MarginView.cxx: the appearance of the editor
// margin.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Differences that follow from Rust rather than from behaviour:
// - Reading a line's state may extend the document's storage for it and finding the
//   highlighted fold block may style the document, so painting takes `&mut EditModel`.
// - A fold margin painted before its patterns were made is left unfilled where the
//   original would dereference a null pointer.

use super::document::HighlightDelimiter;
use super::edit_model::{fold_flag, EditModel, EditModelViewport};
use super::edit_view::{draw_styled_text, draw_text_no_clip_phase, marks_set, valid_styled_text, widest_line_width, DrawPhase};
use super::geometry::{pixel_align_outside, trunc_i32, ColourRGBA, PRectangle, Point, Stroke, XYPosition, WHITE};
use super::line_marker::FoldPart;
use super::per_line::{level_is_header, level_number_part, FOLD_LEVEL_BASE, FOLD_LEVEL_WHITE_FLAG};
use super::scintilla_types::{flag_set, marker_outline, MarginType, MarkerSymbol, Supports, WrapVisualFlag};
use super::surface::Surface;
use super::view_style::{MarginStyle, ViewStyle, STYLE_DEFAULT, STYLE_LINE_NUMBER};
use super::Line;

/// A platform's replacement for drawing a wrap marker.
pub type DrawWrapMarkerFn = fn(surface: &mut dyn Surface, rc_place: PRectangle, is_end_marker: bool, wrap_colour: ColourRGBA);

pub fn draw_wrap_marker(surface: &mut dyn Surface, rc_place: PRectangle, is_end_marker: bool, wrap_colour: ColourRGBA) {
    let extra_final_pixel = if surface.supports_feature(Supports::LineDrawsFinal) != 0 { 0.0 } else { 1.0 };

    let rc_aligned = pixel_align_outside(rc_place, surface.pixel_divisions());

    let width_stroke = (rc_aligned.width() / 6.0).floor();

    const XA: XYPosition = 1.0; // gap before start
    let w = rc_aligned.width() - XA - width_stroke;

    // is_end_marker -> x-mirrored symbol for start marker

    let x0 = if is_end_marker { rc_aligned.left } else { rc_aligned.right - width_stroke };
    let y0 = rc_aligned.top;

    let dy = (rc_aligned.height() / 5.0).floor();
    let y = (rc_aligned.height() / 2.0).floor() + dy;

    let x_dir = if is_end_marker { 1.0 } else { -1.0 };
    let half_width = width_stroke / 2.0;
    let at = |x_relative: XYPosition, y_relative: XYPosition| Point::new(x0 + x_dir * x_relative + half_width, y0 + y_relative + half_width);

    // arrow head
    let head = [at(XA + dy, y - dy), at(XA, y), at(XA + dy + extra_final_pixel, y + dy + extra_final_pixel)];
    surface.poly_line(&head, Stroke::new(wrap_colour, width_stroke));

    // arrow body
    let body = [at(XA, y), at(XA + w, y), at(XA + w, y - 2.0 * dy), at(XA, y - 2.0 * dy)];
    surface.poly_line(&body, Stroke::new(wrap_colour, width_stroke));
}

/// `MarginView` draws the margins.
pub struct MarginView {
    pub pixmap_sel_margin: Option<Box<dyn Surface>>,
    pub pixmap_sel_pattern: Option<Box<dyn Surface>>,
    pub pixmap_sel_pattern_offset1: Option<Box<dyn Surface>>,
    /// Highlight current folding block
    pub highlight_delimiter: HighlightDelimiter,

    /// Right-most pixel padding of wrap markers.
    pub wrap_marker_padding_right: i32,
    /// Some platforms, notably curses, do not support the native drawing of wrap markers.
    /// Allow those platforms to override it.
    pub custom_draw_wrap_marker: Option<DrawWrapMarkerFn>,
}

impl Default for MarginView {
    fn default() -> Self {
        Self::new()
    }
}

const fn level_is_whitespace(level: i32) -> bool {
    level & FOLD_LEVEL_WHITE_FLAG != 0
}

fn substitute_marker_if_empty(marker_check: usize, marker_default: usize, vs: &ViewStyle) -> usize {
    if vs.markers[marker_check].mark_type == MarkerSymbol::Empty { marker_default } else { marker_check }
}

const fn tail_from_next_level(level_next_num: i32) -> usize {
    if level_next_num > FOLD_LEVEL_BASE { marker_outline::FOLDER_MID_TAIL } else { marker_outline::FOLDER_TAIL }
}

/// The folding marker of a line, as a marker mask.
#[allow(clippy::too_many_arguments, reason = "mirrors the original function")]
fn folding_mark(
    level: i32,
    level_next: i32,
    first_sub_line: bool,
    last_sub_line: bool,
    is_expanded: bool,
    need_white_closure: bool,
    folder_open_mid: usize,
    folder_end: usize,
) -> i32 {
    let level_num = level_number_part(level);
    let level_next_num = level_number_part(level_next);
    let inside = level_num > FOLD_LEVEL_BASE;

    let marker = if level_is_header(level) {
        if first_sub_line && level_num < level_next_num {
            if level_num == FOLD_LEVEL_BASE {
                Some(if is_expanded { marker_outline::FOLDER_OPEN } else { marker_outline::FOLDER })
            } else {
                Some(if is_expanded { folder_open_mid } else { folder_end })
            }
        } else if inside || (!first_sub_line && level_num < level_next_num && is_expanded) {
            Some(marker_outline::FOLDER_SUB)
        } else {
            None
        }
    } else if level_is_whitespace(level) {
        if need_white_closure {
            Some(if level_is_whitespace(level_next) { marker_outline::FOLDER_SUB } else { tail_from_next_level(level_next_num) })
        } else if inside {
            Some(if level_next_num < level_num { tail_from_next_level(level_next_num) } else { marker_outline::FOLDER_SUB })
        } else {
            None
        }
    } else if inside {
        let closes = level_next_num < level_num && !level_is_whitespace(level_next) && last_sub_line;
        Some(if closes { tail_from_next_level(level_next_num) } else { marker_outline::FOLDER_SUB })
    } else {
        None
    };

    marker.map_or(0, |marker| 1_i32 << marker)
}

fn part_for_fold_highlight(highlight_delimiter: &HighlightDelimiter, line_doc: Line, first_sub_line: bool, head_with_tail: bool, is_expanded: bool) -> FoldPart {
    if highlight_delimiter.is_fold_block_highlighted(line_doc) {
        if highlight_delimiter.is_body_of_fold_block(line_doc) {
            return FoldPart::Body;
        }
        if highlight_delimiter.is_head_of_fold_block(line_doc) {
            if first_sub_line {
                return if head_with_tail { FoldPart::HeadWithTail } else { FoldPart::Head };
            }
            if is_expanded || head_with_tail {
                return FoldPart::Body;
            }
        } else if highlight_delimiter.is_tail_of_fold_block(line_doc) {
            return FoldPart::Tail;
        }
    }
    FoldPart::Undefined
}

const fn part_for_bar(mark_before: bool, mark_after: bool) -> FoldPart {
    match (mark_before, mark_after) {
        (true, true) => FoldPart::Body,
        (true, false) => FoldPart::Tail,
        (false, true) => FoldPart::Head,
        (false, false) => FoldPart::HeadWithTail,
    }
}

/// The text of a line number margin, which can show fold levels or line states instead.
fn line_number_text(model: &mut EditModel, line_doc: Line) -> String {
    if flag_set(model.fold_flags, fold_flag::LEVEL_NUMBERS) {
        let lev = model.pdoc().get_fold_level(line_doc);
        return format!(
            "{}{} {:03X} {:03X}",
            if level_is_header(lev) { 'H' } else { '_' },
            if level_is_whitespace(lev) { 'W' } else { '_' },
            level_number_part(lev),
            lev as u32 >> 16
        );
    }
    if flag_set(model.fold_flags, fold_flag::LINE_STATE) {
        return format!("{:0X}", model.pdoc_mut().get_line_state(line_doc));
    }
    if line_doc >= 0 { (line_doc + 1).to_string() } else { String::new() }
}

impl MarginView {
    pub fn new() -> Self {
        Self {
            pixmap_sel_margin: None,
            pixmap_sel_pattern: None,
            pixmap_sel_pattern_offset1: None,
            highlight_delimiter: HighlightDelimiter::default(),
            wrap_marker_padding_right: 3,
            custom_draw_wrap_marker: None,
        }
    }

    pub fn drop_graphics(&mut self) {
        self.pixmap_sel_margin = None;
        self.pixmap_sel_pattern = None;
        self.pixmap_sel_pattern_offset1 = None;
    }

    pub fn refresh_pix_maps(&mut self, surface_window: &mut dyn Surface, vs_draw: &ViewStyle) {
        if self.pixmap_sel_pattern.is_some() && self.pixmap_sel_pattern_offset1.is_some() {
            return;
        }
        const PATTERN_SIZE: i32 = 8;
        let mut sel_pattern = surface_window.allocate_pix_map(PATTERN_SIZE, PATTERN_SIZE);
        let mut sel_pattern_offset1 = surface_window.allocate_pix_map(PATTERN_SIZE, PATTERN_SIZE);
        // This complex procedure is to reproduce the checkerboard dithered pattern used by windows
        // for scroll bars and Visual Studio for its selection margin. The colour of this pattern is half
        // way between the chrome colour and the chrome highlight colour making a nice transition
        // between the window chrome and the content area. And it works in low colour depths.
        let rc_pattern = PRectangle::from_ints(0, 0, PATTERN_SIZE, PATTERN_SIZE);

        // Initialize default colours based on the chrome colour scheme.  Typically the highlight is white.
        // When the user has chosen an unusual chrome colour scheme just use the highlight edge colour.
        let colour_default = if vs_draw.selbarlight == WHITE { vs_draw.selbar } else { vs_draw.selbarlight };
        // The fold margin colours override the defaults.
        let colour_fm_fill = vs_draw.foldmargin_colour.unwrap_or(colour_default);
        let colour_fm_stripes = vs_draw.foldmargin_highlight_colour.unwrap_or(vs_draw.selbarlight);

        sel_pattern.fill_rectangle(rc_pattern, colour_fm_fill.into());
        sel_pattern_offset1.fill_rectangle(rc_pattern, colour_fm_stripes.into());
        for y in 0..PATTERN_SIZE {
            for x in (y % 2..PATTERN_SIZE).step_by(2) {
                let rc_pixel = PRectangle::from_ints(x, y, x + 1, y + 1);
                sel_pattern.fill_rectangle(rc_pixel, colour_fm_stripes.into());
                sel_pattern_offset1.fill_rectangle(rc_pixel, colour_fm_fill.into());
            }
        }
        sel_pattern.flush_drawing();
        sel_pattern_offset1.flush_drawing();
        self.pixmap_sel_pattern = Some(sel_pattern);
        self.pixmap_sel_pattern_offset1 = Some(sel_pattern_offset1);
    }

    /// Work out whether the top line is whitespace located after a
    /// lessening of fold level which implies a 'fold tail' but which should not
    /// be displayed until the last of a sequence of whitespace.
    fn top_line_needs_white_closure(model: &EditModel, visible_line: Line) -> bool {
        let pdoc = model.pdoc();
        let mut line_back = model.pcs.doc_from_display(visible_line);
        let level = pdoc.get_fold_level(line_back);
        if !level_is_whitespace(level) {
            return false;
        }
        let mut level_prev = level;
        while (line_back > 0) && level_is_whitespace(level_prev) {
            line_back -= 1;
            level_prev = pdoc.get_fold_level(line_back);
        }
        !level_is_header(level_prev) && level_number_part(level) < level_number_part(level_prev)
    }

    #[allow(clippy::too_many_arguments, reason = "mirrors the original function")]
    pub fn paint_one_margin(
        &self,
        surface: &mut dyn Surface,
        rc: PRectangle,
        rc_one_margin: PRectangle,
        margin_style: &MarginStyle,
        model: &mut EditModel,
        viewport: &dyn EditModelViewport,
        vs: &ViewStyle,
    ) {
        let pt_origin = viewport.get_visible_origin_in_main();
        let line_height = f64::from(vs.line_height);
        let line_start_paint = (rc_one_margin.top + pt_origin.y) as Line / vs.line_height as Line;
        let mut visible_line = viewport.top_line_of_main() + line_start_paint;
        let mut ypos_screen = (line_start_paint * vs.line_height as Line) as f64 - pt_origin.y;
        let mut need_white_closure = margin_style.shows_folding() && Self::top_line_needs_white_closure(model, visible_line);

        // Old code does not know about new markers needed to distinguish all cases
        let folder_open_mid = substitute_marker_if_empty(marker_outline::FOLDER_OPEN_MID, marker_outline::FOLDER_OPEN, vs);
        let folder_end = substitute_marker_if_empty(marker_outline::FOLDER_END, marker_outline::FOLDER, vs);

        while (visible_line < model.pcs.lines_displayed()) && ypos_screen < rc.bottom {
            let line_doc = model.pcs.doc_from_display(visible_line);
            let last_visible_line = model.pcs.display_last_from_doc(line_doc);
            let first_sub_line = visible_line == model.pcs.display_from_doc(line_doc);
            let last_sub_line = visible_line == last_visible_line;

            let mut marks = model.get_mark(line_doc);
            if !first_sub_line {
                // Mask off non-continuing marks
                marks &= vs.mask_draw_wrapped;
            }

            let mut head_with_tail = false;
            let mut is_expanded = false;

            if margin_style.shows_folding() {
                // Decide which fold indicator should be displayed
                let pdoc = model.pdoc();
                let level = pdoc.get_fold_level(line_doc);
                let level_next = pdoc.get_fold_level(line_doc + 1);
                is_expanded = model.pcs.expanded(line_doc);

                marks |= folding_mark(level, level_next, first_sub_line, last_sub_line, is_expanded, need_white_closure, folder_open_mid, folder_end);

                let level_num = level_number_part(level);

                // Change need_white_closure and head_with_tail if needed
                if level_is_header(level) {
                    need_white_closure = false;
                    if !is_expanded {
                        let first_followup_line = model.pcs.doc_from_display(model.pcs.display_from_doc(line_doc + 1));
                        let second_followup_line_level_num = level_number_part(pdoc.get_fold_level(first_followup_line + 1));
                        if level_is_whitespace(pdoc.get_fold_level(first_followup_line)) && (level_num > second_followup_line_level_num) {
                            need_white_closure = true;
                        }

                        if self.highlight_delimiter.is_fold_block_highlighted(first_followup_line) {
                            head_with_tail = true;
                        }
                    }
                } else if level_is_whitespace(level) {
                    need_white_closure = need_white_closure && level_is_whitespace(level_next);
                } else if level_num > FOLD_LEVEL_BASE && level_number_part(level_next) < level_num {
                    need_white_closure = level_is_whitespace(level_next);
                }
            }

            let rc_marker = PRectangle::new(rc_one_margin.left, ypos_screen, rc_one_margin.right, ypos_screen + line_height);
            let style_number = &vs.styles[STYLE_LINE_NUMBER];
            match margin_style.style {
                MarginType::Number => {
                    if first_sub_line {
                        let number = line_number_text(model, line_doc);
                        let mut rc_number = rc_marker;
                        // Right justify
                        let width = surface.width_text(style_number.font_ref(), number.as_bytes());
                        rc_number.left = rc_number.right - width - f64::from(vs.margin_number_padding);
                        draw_text_no_clip_phase(surface, rc_number, style_number, rc_number.top + vs.max_ascent, number.as_bytes(), DrawPhase::ALL);
                    } else if flag_set(vs.wrap.visual_flags.0, WrapVisualFlag::Margin.0) {
                        let mut rc_wrap_marker = rc_marker;
                        rc_wrap_marker.right -= f64::from(self.wrap_marker_padding_right);
                        rc_wrap_marker.left = rc_wrap_marker.right - style_number.measurements.ave_char_width;
                        self.custom_draw_wrap_marker.unwrap_or(draw_wrap_marker)(surface, rc_wrap_marker, false, style_number.fore);
                    }
                }
                MarginType::Text | MarginType::RText => {
                    let st_margin = model.pdoc().margin_styled_text(line_doc);
                    let style_offset = vs.margin_style_offset as usize;
                    if st_margin.text.is_some() && valid_styled_text(vs, style_offset, &st_margin) {
                        let back = vs.styles[st_margin.style_at(0) + style_offset].back;
                        if first_sub_line {
                            surface.fill_rectangle(rc_marker, back.into());
                            let mut rc_text = rc_marker;
                            if margin_style.style == MarginType::RText {
                                let width = widest_line_width(surface, vs, style_offset, &st_margin);
                                rc_text.left = rc_text.right - f64::from(width) - 3.0;
                            }
                            draw_styled_text(surface, vs, style_offset, rc_text, &st_margin, 0, st_margin.length, DrawPhase::ALL);
                        } else {
                            // if we're displaying annotation lines, colour the margin to match the associated document line
                            let annotation_lines = model.pdoc().annotation_lines(line_doc) as Line;
                            if annotation_lines != 0 && (visible_line > last_visible_line - annotation_lines) {
                                surface.fill_rectangle(rc_marker, back.into());
                            }
                        }
                    }
                }
                _ => {}
            }

            marks &= margin_style.mask;

            // Draw all the bar markers first so they are underneath as they often cover
            // multiple lines for change history and other markers mark individual lines.
            for mark_bit in marks_set(marks).filter(|&bit| vs.markers[bit].mark_type == MarkerSymbol::Bar) {
                let mask = 1_i32 << mark_bit;
                let mark_before = !first_sub_line || (model.get_mark(line_doc - 1) & mask) != 0;
                let mark_after = !last_sub_line || (model.get_mark(line_doc + 1) & mask) != 0;
                vs.markers[mark_bit].draw(surface, rc_marker, style_number.font_ref(), part_for_bar(mark_before, mark_after), margin_style.style);
            }
            // Draw all the other markers over the bar markers
            for mark_bit in marks_set(marks).filter(|&bit| vs.markers[bit].mark_type != MarkerSymbol::Bar) {
                let part = if margin_style.shows_folding() {
                    part_for_fold_highlight(&self.highlight_delimiter, line_doc, first_sub_line, head_with_tail, is_expanded)
                } else {
                    FoldPart::Undefined
                };
                vs.markers[mark_bit].draw(surface, rc_marker, style_number.font_ref(), part, margin_style.style);
            }

            visible_line += 1;
            ypos_screen += line_height;
        }
    }

    /// The part of `paint_margin` before a margin's markers and text.
    pub fn paint_margin_background(&mut self, surface: &mut dyn Surface, rc_one_margin: PRectangle, margin_style: &MarginStyle, pt_origin: Point, vs: &ViewStyle) {
        if margin_style.style != MarginType::Number && margin_style.shows_folding() {
            // Required because of special way brush is created for selection margin
            // Ensure patterns line up when scrolling with separate margin view
            // by choosing correctly aligned variant.
            let invert_phase = trunc_i32(pt_origin.y) & 1 != 0;
            let pattern = if invert_phase { &mut self.pixmap_sel_pattern } else { &mut self.pixmap_sel_pattern_offset1 };
            if let Some(pattern) = pattern {
                surface.fill_rectangle_pattern(rc_one_margin, &mut **pattern);
            }
        } else {
            let colour = match margin_style.style {
                MarginType::Back => vs.styles[STYLE_DEFAULT].back,
                MarginType::Fore => vs.styles[STYLE_DEFAULT].fore,
                MarginType::Colour => margin_style.back,
                _ => vs.styles[STYLE_LINE_NUMBER].back,
            };
            surface.fill_rectangle(rc_one_margin, colour.into());
        }
    }

    /// `PaintMargin` in one call. Finding the highlighted fold block may have the container
    /// style the document, so an editor, whose view the container may change while doing
    /// that, takes the same steps itself (`Editor::paint_sel_margin`).
    #[allow(clippy::too_many_arguments, reason = "mirrors the original function")]
    pub fn paint_margin(
        &mut self,
        surface: &mut dyn Surface,
        top_line: Line,
        rc: PRectangle,
        rc_margin: PRectangle,
        model: &mut EditModel,
        viewport: &dyn EditModelViewport,
        vs: &ViewStyle,
    ) {
        let mut rc_one_margin = rc_margin;
        rc_one_margin.right = rc_margin.left;
        if rc_one_margin.bottom < rc.bottom {
            rc_one_margin.bottom = rc.bottom;
        }

        let pt_origin = viewport.get_visible_origin_in_main();
        for margin_style in vs.ms.iter().filter(|margin_style| margin_style.width > 0) {
            rc_one_margin.left = rc_one_margin.right;
            rc_one_margin.right = rc_one_margin.left + f64::from(margin_style.width);

            self.paint_margin_background(surface, rc_one_margin, margin_style, pt_origin, vs);

            if margin_style.shows_folding() && self.highlight_delimiter.is_enabled() {
                let last_line = model.pcs.doc_from_display(top_line + viewport.lines_on_screen()) + 1;
                let line_caret = model.pdoc().sci_line_from_position(model.sel.main_caret());
                model.pdoc_mut().get_highlight_delimiters(&mut self.highlight_delimiter, line_caret, last_line);
            }

            self.paint_one_margin(surface, rc, rc_one_margin, margin_style, model, viewport, vs);
        }

        let mut rc_blank_margin = rc_margin;
        rc_blank_margin.left = rc_one_margin.right;
        surface.fill_rectangle(rc_blank_margin, vs.styles[STYLE_DEFAULT].back.into());
    }
}
