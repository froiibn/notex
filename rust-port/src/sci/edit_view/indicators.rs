// Rust port of the indicator drawing of Scintilla's EditView.cxx: the document's
// decorations, matching braces and change history.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::line_drawing::LineDraw;
use super::EditView;
use crate::sci::document::ForwardRange;
use crate::sci::edit_model::change_history_option;
use crate::sci::geometry::{cpp_max, PRectangle};
use crate::sci::indicator::IndicatorState;
use crate::sci::position_cache::ScreenLine;
use crate::sci::scintilla_types::{flag_set, indicator_numbers};
use crate::sci::surface::Surface;
use crate::sci::view_style::{ViewStyle, STYLE_BRACE_BAD, STYLE_BRACE_LIGHT};
use crate::sci::Position;

/// Whether matching braces are shown with an indicator instead of a style.
pub(super) fn braces_shown_by_indicator(vs: &ViewStyle, braces_match_style: i32) -> bool {
    (vs.brace_highlight_indicator_set && (braces_match_style == STYLE_BRACE_LIGHT as i32))
        || (vs.brace_bad_light_indicator_set && (braces_match_style == STYLE_BRACE_BAD as i32))
}

/// A run of one indicator within a line, in positions of the line.
struct IndicatorRun {
    indicator: usize,
    start: Position,
    end: Position,
    second_character: Position,
    state: IndicatorState,
    value: i32,
}

impl EditView {
    fn draw_indicator(&self, surface: &mut dyn Surface, d: &LineDraw<'_>, run: &IndicatorRun) {
        let (vs, ll, rc_line) = (d.vs, d.ll, d.rc_line);
        let x_start = f64::from(d.x_start);
        // Differs from the sub line start of the line when that begins past the visible characters.
        let horizontal_offset = x_start - ll.get_position(ll.line_start(d.sub_line) as Position);

        let text_bottom = rc_line.top + vs.max_ascent;
        let rc_indic = PRectangle::new(
            ll.x_in_line(run.start) + horizontal_offset,
            text_bottom,
            ll.x_in_line(run.end) + horizontal_offset,
            cpp_max(text_bottom + 3.0, rc_line.bottom),
        );

        let mut rectangles = vec![rc_indic];
        if d.model.bidirectional_enabled() {
            let screen_line = ScreenLine::new(ll, d.sub_line, vs, rc_line.right - x_start, self.tab_width_minimum_pixels);
            if let Some(mut sl_layout) = surface.layout(&screen_line) {
                let first = d.line_range.first();
                rectangles = sl_layout
                    .find_range_intervals((run.start - first) as usize, (run.end - first) as usize)
                    .into_iter()
                    .map(|interval| PRectangle { left: interval.left + x_start, right: interval.right + x_start, ..rc_indic })
                    .collect();
            }
        }

        for rc in rectangles {
            let mut rc_first_character = rc;
            // Allow full descent space for character indicators
            rc_first_character.bottom = rc_line.top + vs.max_ascent + vs.max_descent;
            rc_first_character.right = if run.second_character >= 0 {
                ll.x_in_line(run.second_character) + horizontal_offset
            } else {
                // Indicator continued from earlier line so make an empty box and don't draw
                rc_first_character.left
            };
            vs.indicators[run.indicator].draw(surface, rc, rc_line, rc_first_character, run.state, run.value);
        }
    }

    pub(super) fn draw_indicators(&self, surface: &mut dyn Surface, d: &LineDraw<'_>, under: bool) {
        // Draw decorators
        let (vs, ll) = (d.vs, d.ll);
        let model = d.model.model;
        let pdoc = model.pdoc();
        let pos_line_start = d.pos_line_start;
        let pos_start = pos_line_start + ll.line_start(d.sub_line) as Position;
        let pos_line_end = pos_line_start + d.line_range_including_end.last();
        // The start of the character after the one at `pos`, in the line
        let second_after = |pos: Position| pdoc.move_position_outside_char(pos + 1, 1, true) - pos_line_start;

        for deco in pdoc.decorations.view() {
            let Some(look) = vs.indicator(deco.indicator()).filter(|look| look.under == under) else {
                continue;
            };
            let mut start_pos = pos_start;
            while start_pos < pos_line_end {
                let range_run = ForwardRange::new(deco.start_run(start_pos), deco.end_run(start_pos));
                let end_pos = range_run.last().min(pos_line_end);
                if end_pos <= start_pos {
                    // The runs end before the text does when a document became read-only
                    // in the notification before a deletion, which is then not made. The
                    // original draws this for ever.
                    break;
                }
                let value = deco.value_at(start_pos);
                if value != 0 {
                    let hover = look.is_dynamic() && range_run.contains_character(model.hover_indicator_pos);
                    let run = IndicatorRun {
                        indicator: deco.indicator() as usize,
                        start: start_pos - pos_line_start,
                        end: end_pos - pos_line_start,
                        second_character: second_after(range_run.first()),
                        state: if hover { IndicatorState::Hover } else { IndicatorState::Normal },
                        value,
                    };
                    self.draw_indicator(surface, d, &run);
                }
                start_pos = end_pos;
            }
        }

        let plain_run = |indicator: usize, start: Position, end: Position, second_character: Position| IndicatorRun {
            indicator,
            start,
            end,
            second_character,
            state: IndicatorState::Normal,
            value: 1,
        };

        // Use indicators to highlight matching braces
        if braces_shown_by_indicator(vs, model.braces_match_style) {
            let light = model.braces_match_style == STYLE_BRACE_LIGHT as i32;
            let brace_indicator = if light { vs.brace_highlight_indicator } else { vs.brace_bad_light_indicator } as usize;
            if under == vs.indicators[brace_indicator].under {
                let range_line = ForwardRange::new(pos_start, pos_line_end);
                for brace in model.braces {
                    let brace_offset = brace - pos_line_start;
                    if range_line.contains_character(brace) && brace_offset < ll.num_chars_in_line as Position {
                        let brace_end = second_after(brace);
                        self.draw_indicator(surface, d, &plain_run(brace_indicator, brace_offset, brace_end, brace_end));
                    }
                }
            }
        }

        if flag_set(model.change_history_option, change_history_option::INDICATORS) {
            // Draw editions
            const INDEX_HISTORY: usize = indicator_numbers::HISTORY_REVERTED_TO_ORIGIN_INSERTION;
            // Draw insertions
            let mut start_pos = pos_start;
            while start_pos < pos_line_end {
                let end_pos = pdoc.edition_end_run(start_pos).min(pos_line_end);
                let edition = pdoc.edition_at(start_pos);
                if edition != 0 {
                    let indicator = (edition - 1) as usize * 2 + INDEX_HISTORY;
                    self.draw_indicator(surface, d, &plain_run(indicator, start_pos - pos_line_start, end_pos - pos_line_start, second_after(start_pos)));
                }
                start_pos = end_pos;
            }
            // Draw deletions
            let mut start_pos = pos_start;
            while start_pos <= pos_line_end {
                let editions = pdoc.edition_deletes_at(start_pos);
                let second = second_after(start_pos);
                for edition in (0..4).filter(|edition| editions & (1 << edition) != 0) {
                    self.draw_indicator(surface, d, &plain_run(edition * 2 + INDEX_HISTORY + 1, start_pos - pos_line_start, second, second));
                }
                start_pos = pdoc.edition_next_delete(start_pos);
            }
        }
    }
}
