// Rust port of the page formatting (printing) of Scintilla's EditView.cxx.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::line_drawing::LineDraw;
use super::{DrawPhase, EditView, ModelView};
use crate::sci::edit_model::{EditModel, EditModelViewport};
use crate::sci::geometry::{trunc_i32, ColourRGBA, PRectangle, BLACK, MAXIMUM_BYTE, WHITE};
use crate::sci::position_cache::LineLayout;
use crate::sci::scintilla_types::{marker_outline, IndentView, MarginType, PrintOption, Technology, Wrap};
use crate::sci::surface::Surface;
use crate::sci::view_style::{ViewStyle, STYLE_LINE_NUMBER};
use crate::sci::{Line, Position};

/// `Sci_CharacterRangeFull`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterRangeFull {
    pub cp_min: Position,
    pub cp_max: Position,
}

/// `Scintilla::Rectangle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rectangle {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Space (3 space characters) between line numbers and text when printing.
const LINE_NUMBER_PRINT_SPACE: &str = "   ";

fn inverted_light(orig: ColourRGBA) -> ColourRGBA {
    let components = [orig.get_red(), orig.get_green(), orig.get_blue()].map(u32::from);
    let l = components.iter().sum::<u32>() / 3; // There is a better calculation for this that matches human eye
    if l == 0 {
        return WHITE;
    }
    let il = 0xff - l;
    let [r, g, b] = components.map(|component| (component * il / l).min(MAXIMUM_BYTE));
    ColourRGBA::rgb(r, g, b)
}

/// The view style modified for printing, as normally none of the transient features are
/// wanted, and which of its margins shows line numbers. Printing supports only that margin.
fn printing_style(vs: &ViewStyle, magnification: i32, colour_mode: PrintOption) -> (ViewStyle, Option<usize>) {
    let mut vs_print = ViewStyle::new_copy(vs);
    vs_print.technology = Technology::Default;

    let mut line_number_index = None;
    for (index, margin) in vs_print.ms.iter_mut().enumerate() {
        if (margin.style == MarginType::Number) && (margin.width > 0) {
            line_number_index = Some(index);
        } else {
            margin.width = 0;
        }
    }
    vs_print.fixed_column_width = 0;
    vs_print.zoom_level = magnification;
    // Don't show indentation guides
    // If this ever gets changed, cached pixmap would need to be recreated if technology != Technology::Default
    vs_print.view_indentation_guides = IndentView::None;
    // Don't show the selection when printing
    vs_print.selection.visible = false;
    vs_print.element_colours.clear();
    vs_print.element_base_colours.clear();
    vs_print.caret_line.always_show = false;
    // Don't highlight matching braces using indicators
    vs_print.brace_highlight_indicator_set = false;
    vs_print.brace_bad_light_indicator_set = false;

    // Set colours for printing according to users settings
    let count_styles = if colour_mode == PrintOption::ColourOnWhiteDefaultBG { STYLE_LINE_NUMBER } else { vs_print.styles.len() };
    for style in &mut vs_print.styles[..count_styles] {
        match colour_mode {
            PrintOption::InvertLight => {
                style.fore = inverted_light(style.fore);
                style.back = inverted_light(style.back);
            }
            PrintOption::BlackOnWhite => {
                style.fore = BLACK;
                style.back = WHITE;
            }
            PrintOption::ColourOnWhite | PrintOption::ColourOnWhiteDefaultBG => style.back = WHITE,
            _ => {}
        }
    }
    // White background for the line numbers if PrintOption::ScreenColours isn't used
    if colour_mode != PrintOption::ScreenColours {
        vs_print.styles[STYLE_LINE_NUMBER].back = WHITE;
    }

    // Printing uses different margins, so reset screen margins
    vs_print.left_margin_width = 0;
    vs_print.right_margin_width = 0;
    (vs_print, line_number_index)
}

/// What `EditView::prepare_print` found out for a page: how it looks and which lines may
/// fit on it.
pub struct PrintPage {
    draw: bool,
    chrg: CharacterRangeFull,
    rc: Rectangle,
    vs_print: ViewStyle,
    line_number_width: i32,
    line_print_start: Line,
    line_print_last: Line,
    /// The end of the text on the page, as far as which the document has to be styled.
    pub end_pos_print: Position,
}

impl EditView {
    /// Formats, and with `draw` draws, the text from the start of `chrg` that fits into
    /// `rc`. Returns the position where the next page starts. Styles the document as far
    /// as the page needs, so the model is changed.
    #[allow(clippy::too_many_arguments, reason = "mirrors the original function")]
    pub fn format_range(
        &mut self,
        draw: bool,
        chrg: CharacterRangeFull,
        rc: Rectangle,
        surface: &mut dyn Surface,
        surface_measure: &mut dyn Surface,
        model: &mut EditModel,
        viewport: &dyn EditModelViewport,
        vs: &ViewStyle,
    ) -> Position {
        let page = self.prepare_print(draw, chrg, rc, surface_measure, model, vs);
        // Ensure we are styled to where we are formatting.
        model.pdoc_mut().ensure_styled_to(page.end_pos_print);
        self.print_page(page, surface, surface_measure, &ModelView::new(model, viewport))
    }

    /// The first part of `format_range`. Before the second the caller styles the document
    /// to `end_pos_print`, for which it must not be using this view: the container may
    /// style it, and changes the view as it does so.
    pub fn prepare_print(
        &mut self,
        draw: bool,
        chrg: CharacterRangeFull,
        rc: Rectangle,
        surface_measure: &mut dyn Surface,
        model: &EditModel,
        vs: &ViewStyle,
    ) -> PrintPage {
        // Can't use measurements cached for screen
        self.pos_cache.clear();

        let (mut vs_print, line_number_index) = printing_style(vs, self.print_parameters.magnification, self.print_parameters.colour_mode);

        let tab_in_chars = model.pdoc().tab_in_chars;
        vs_print.refresh(surface_measure, tab_in_chars);
        // Determining width must happen after fonts have been realised in refresh
        let mut line_number_width = 0;
        if let Some(index) = line_number_index {
            let widest = format!("99999{LINE_NUMBER_PRINT_SPACE}");
            line_number_width = trunc_i32(surface_measure.width_text(vs_print.styles[STYLE_LINE_NUMBER].font_ref(), widest.as_bytes()));
            vs_print.ms[index].width = line_number_width;
            vs_print.refresh(surface_measure, tab_in_chars); // Recalculate fixed_column_width
        }

        // Turn off change history marker backgrounds
        const CHANGE_MARKERS: i32 = (1 << marker_outline::HISTORY_REVERTED_TO_ORIGIN)
            | (1 << marker_outline::HISTORY_SAVED)
            | (1 << marker_outline::HISTORY_MODIFIED)
            | (1 << marker_outline::HISTORY_REVERTED_TO_MODIFIED);
        vs_print.mask_in_line &= !CHANGE_MARKERS;

        let line_height = vs_print.line_height;
        let lines_in_area = ((rc.bottom - rc.top) / line_height) as Line;
        let line_print_start = model.pdoc().sci_line_from_position(chrg.cp_min);
        let line_print_max = model.pdoc().sci_line_from_position(chrg.cp_max);
        let line_print_last = (line_print_start + lines_in_area - 1).max(line_print_start).min(line_print_max);

        let mut end_pos_print = model.pdoc().length();
        if line_print_last < model.pdoc().lines_total() {
            end_pos_print = model.pdoc().line_start(line_print_last + 1);
        }

        PrintPage { draw, chrg, rc, vs_print, line_number_width, line_print_start, line_print_last, end_pos_print }
    }

    /// The second part of `format_range`, once the document is styled.
    pub fn print_page(&mut self, page: PrintPage, surface: &mut dyn Surface, surface_measure: &mut dyn Surface, model: &ModelView<'_>) -> Position {
        let PrintPage { draw, chrg, rc, vs_print, line_number_width, line_print_start, line_print_last, .. } = page;
        let line_height = vs_print.line_height;
        let pdoc = model.pdoc();
        let x_origin = vs_print.fixed_column_width + rc.left;
        let mut ypos = rc.top;

        let mut line_doc = line_print_start;

        let mut n_print_pos = chrg.cp_min;
        let mut line_visible: i32 = 0;
        let width_print =
            if self.print_parameters.wrap_state == Wrap::None { LineLayout::WRAP_WIDTH_INFINITE } else { rc.right - rc.left - vs_print.fixed_column_width };

        while line_doc <= line_print_last && ypos < rc.bottom {
            // When printing, the hdc and hdcTarget may be the same, so
            // changing the state of surface_measure may change the underlying
            // state of surface. Therefore, any cached state is discarded before
            // using each surface.
            surface_measure.flush_cached_state();

            // Copy this line and its styles from the document into local arrays
            // and determine the x position at which each character starts.
            let line_start_doc = pdoc.line_start(line_doc);
            let next_line_start = pdoc.line_start(line_doc + 1);
            let mut ll = LineLayout::new(line_doc, (next_line_start - line_start_doc + 1) as i32);
            self.layout_line(model, surface_measure, &vs_print, &mut ll, width_print);

            ll.contains_caret = false;

            let mut rc_line = PRectangle::from_ints(rc.left, ypos, rc.right - 1, ypos + line_height);

            // When document line is wrapped over multiple display lines, find where
            // to start printing from to ensure a particular position is on the first
            // line of the page.
            if line_visible == 0 {
                let start_within_line = n_print_pos - line_start_doc;
                for iwl in 0..ll.lines - 1 {
                    if ll.line_start(iwl) as Position <= start_within_line && ll.line_start(iwl + 1) as Position >= start_within_line {
                        line_visible = -iwl;
                    }
                }

                if ll.lines > 1 && start_within_line >= ll.line_start(ll.lines - 1) as Position {
                    line_visible = -(ll.lines - 1);
                }
            }

            if draw && line_number_width != 0 && (ypos + line_height <= rc.bottom) && (line_visible >= 0) {
                let number = format!("{}{LINE_NUMBER_PRINT_SPACE}", line_doc + 1);
                let style = &vs_print.styles[STYLE_LINE_NUMBER];
                let mut rc_number = rc_line;
                rc_number.right = rc_number.left + f64::from(line_number_width);
                // Right justify
                rc_number.left = rc_number.right - surface_measure.width_text(style.font_ref(), number.as_bytes());
                surface.flush_cached_state();
                surface.draw_text_no_clip(rc_number, style.font_ref(), f64::from(ypos) + vs_print.max_ascent, number.as_bytes(), style.fore, style.back);
            }

            // Draw the line
            surface.flush_cached_state();

            for iwl in 0..ll.lines {
                if ypos + line_height <= rc.bottom {
                    if line_visible >= 0 {
                        if draw {
                            rc_line.top = f64::from(ypos);
                            rc_line.bottom = f64::from(ypos + line_height);
                            self.draw_line(surface, &LineDraw::new(*model, &vs_print, &ll, line_doc, line_visible as Line, x_origin, rc_line, iwl), DrawPhase::ALL);
                        }
                        ypos += line_height;
                    }
                    line_visible += 1;
                    if iwl == ll.lines - 1 {
                        n_print_pos = next_line_start;
                    } else {
                        n_print_pos += (ll.line_start(iwl + 1) - ll.line_start(iwl)) as Position;
                    }
                }
            }

            line_doc += 1;
        }

        // Clear cache so measurements are not used for screen
        self.pos_cache.clear();

        n_print_pos
    }
}
