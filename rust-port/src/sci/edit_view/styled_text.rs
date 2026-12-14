// Rust port of the styled text functions of Scintilla's EditView.cxx, used for
// annotations and text margins.
// Copyright 1998-2014 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use super::DrawPhase;
use crate::sci::document::StyledText;
use crate::sci::geometry::{cpp_max, trunc_i32, PRectangle, XYPosition};
use crate::sci::style::Style;
use crate::sci::surface::Surface;
use crate::sci::view_style::ViewStyle;

/// Text from `start` for `length` bytes, kept inside the text.
fn part<'a>(st: &StyledText<'a>, start: usize, length: usize) -> &'a [u8] {
    let text = st.text.unwrap_or(&[]);
    let start = start.min(text.len());
    &text[start..start.saturating_add(length).min(text.len())]
}

/// The style of the byte at `index` where the text has a style for each byte.
fn style_of(st: &StyledText<'_>, index: usize) -> usize {
    usize::from(st.styles.and_then(|styles| styles.get(index)).copied().unwrap_or(0))
}

pub fn valid_styled_text(vs: &ViewStyle, style_offset: usize, st: &StyledText<'_>) -> bool {
    if st.multiple_styles { (0..st.length).all(|i| vs.valid_style(style_offset + style_of(st, i))) } else { vs.valid_style(style_offset + st.style) }
}

fn width_styled_text(surface: &mut dyn Surface, vs: &ViewStyle, style_offset: usize, st: &StyledText<'_>, first: usize, len: usize) -> i32 {
    let mut width: i32 = 0;
    let mut start = 0;
    while start < len {
        let style = style_of(st, first + start);
        let mut end_segment = start;
        while (end_segment + 1 < len) && (style_of(st, first + end_segment + 1) == style) {
            end_segment += 1;
        }
        let font_text = vs.styles[style + style_offset].font_ref();
        width = width.wrapping_add(trunc_i32(surface.width_text(font_text, part(st, first + start, end_segment - start + 1))));
        start = end_segment + 1;
    }
    width
}

pub fn widest_line_width(surface: &mut dyn Surface, vs: &ViewStyle, style_offset: usize, st: &StyledText<'_>) -> i32 {
    let mut width_max = 0;
    let mut start = 0;
    while start < st.length {
        let len_line = st.line_length(start);
        let width_sub_line = if st.multiple_styles {
            width_styled_text(surface, vs, style_offset, st, start, len_line)
        } else {
            let font_text = vs.styles[style_offset + st.style].font_ref();
            trunc_i32(surface.width_text(font_text, part(st, start, len_line)))
        };
        width_max = cpp_max(width_max, width_sub_line);
        start += len_line + 1;
    }
    width_max
}

pub fn draw_text_no_clip_phase(surface: &mut dyn Surface, rc: PRectangle, style: &Style, ybase: XYPosition, text: &[u8], phase: DrawPhase) {
    let font_text = style.font_ref();
    if phase.has(DrawPhase::BACK) {
        if phase.has(DrawPhase::TEXT) {
            // Drawing both
            surface.draw_text_no_clip(rc, font_text, ybase, text, style.fore, style.back);
        } else {
            surface.fill_rectangle_aligned(rc, style.back.into());
        }
    } else if phase.has(DrawPhase::TEXT) {
        surface.draw_text_transparent(rc, font_text, ybase, text, style.fore);
    }
}

#[allow(clippy::too_many_arguments, reason = "mirrors the original function")]
pub fn draw_styled_text(surface: &mut dyn Surface, vs: &ViewStyle, style_offset: usize, rc_text: PRectangle, st: &StyledText<'_>, start: usize, length: usize, phase: DrawPhase) {
    let ybase = rc_text.top + vs.max_ascent;
    if st.multiple_styles {
        let mut x = trunc_i32(rc_text.left);
        let mut i = 0;
        while i < length {
            let mut end = i;
            let style = style_of(st, i + start);
            while end < length - 1 && style_of(st, start + end + 1) == style {
                end += 1;
            }
            let style = &vs.styles[style + style_offset];
            let text = part(st, start + i, end - i + 1);
            let width = trunc_i32(surface.width_text(style.font_ref(), text));
            let mut rc_segment = rc_text;
            rc_segment.left = f64::from(x);
            rc_segment.right = f64::from(x.wrapping_add(width).wrapping_add(1));
            draw_text_no_clip_phase(surface, rc_segment, style, ybase, text, phase);
            x = x.wrapping_add(width);
            i = end + 1;
        }
    } else {
        draw_text_no_clip_phase(surface, rc_text, &vs.styles[st.style + style_offset], ybase, part(st, start, length), phase);
    }
}
