//! The layout of a line with text in both directions (`ScreenLineLayout`). DirectWrite
//! arranges the text; tabs and the characters that are shown as something else are inline
//! objects of the width that the editor wants.

use windows::core::{implement, IUnknown, PCWSTR};
use windows::Win32::Foundation::E_POINTER;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteInlineObject, IDWriteInlineObject_Impl, IDWriteTextFormat, IDWriteTextLayout, IDWriteTextRenderer, DWRITE_BREAK_CONDITION, DWRITE_BREAK_CONDITION_NEUTRAL,
    DWRITE_HIT_TEST_METRICS, DWRITE_INLINE_OBJECT_METRICS, DWRITE_OVERHANG_METRICS, DWRITE_TEXT_RANGE,
};
use windows_core::{Ref, BOOL};

use super::font::FontDirectWrite;
use crate::sci::document::CP_UTF8;
use crate::sci::geometry::{Interval, XYPosition};
use crate::sci::surface::{IScreenLine, IScreenLineLayout};
use crate::sci::uni_conversion::utf8_bytes_of_lead;
use crate::sci::win32::text::text_wide;
use crate::scintilla_unicode::{notex_scintilla_utf16_length, notex_scintilla_utf8_position};

/// `BlobInline`: room in a line. The layouts that use it keep it alive.
#[implement(IDWriteInlineObject)]
struct BlobInline {
    width: f32,
}

impl IDWriteInlineObject_Impl for BlobInline_Impl {
    fn Draw(&self, _: *const core::ffi::c_void, _: Ref<IDWriteTextRenderer>, _: f32, _: f32, _: BOOL, _: BOOL, _: Ref<IUnknown>) -> windows::core::Result<()> {
        // These layouts are never drawn.
        Ok(())
    }

    fn GetMetrics(&self) -> windows::core::Result<DWRITE_INLINE_OBJECT_METRICS> {
        Ok(DWRITE_INLINE_OBJECT_METRICS { width: self.width, height: 2.0, baseline: 1.0, supportsSideways: false.into() })
    }

    fn GetOverhangMetrics(&self) -> windows::core::Result<DWRITE_OVERHANG_METRICS> {
        Ok(DWRITE_OVERHANG_METRICS::default())
    }

    fn GetBreakConditions(&self, before: *mut DWRITE_BREAK_CONDITION, after: *mut DWRITE_BREAK_CONDITION) -> windows::core::Result<()> {
        if before.is_null() || after.is_null() {
            return Err(E_POINTER.into());
        }
        // Since not performing 2D layout, not necessary to implement
        unsafe {
            *before = DWRITE_BREAK_CONDITION_NEUTRAL;
            *after = DWRITE_BREAK_CONDITION_NEUTRAL;
        }
        Ok(())
    }
}

/// `ScreenLineLayout`.
#[derive(Default)]
struct ScreenLineLayout {
    text: Vec<u8>,
    /// None for an empty line, where every position is 0.
    layout: Option<IDWriteTextLayout>,
}

/// The constructor of `ScreenLineLayout`.
pub(super) fn create(screen_line: &dyn IScreenLine) -> Box<dyn IScreenLineLayout> {
    Box::new(ScreenLineLayout::new(screen_line).unwrap_or_default())
}

impl ScreenLineLayout {
    fn new(screen_line: &dyn IScreenLine) -> Option<Self> {
        let text = screen_line.text();
        if text.is_empty() {
            return None;
        }
        let format = FontDirectWrite::cast(screen_line.font_of_position(0))?.format.as_ref()?;

        // Replace tabs with X to stop DirectWrite tab expansion
        let mut wide = text_wide(text, CP_UTF8);
        for unit in &mut wide {
            if *unit == u16::from(b'\t') {
                *unit = u16::from(b'X');
            }
        }

        let layout = format.layout_within(&wide, screen_line.width() as f32, screen_line.height() as f32)?;
        fill_text_layout_formats(screen_line, &layout);
        Some(Self { text: text.to_vec(), layout: Some(layout) })
    }

    /// `GetPositionInLayout`: the position in the wide character version of the text.
    fn position_in_layout(&self, position: usize) -> u32 {
        let text = &self.text[..position.min(self.text.len())];
        // SAFETY: the function reads the text of that length.
        unsafe { notex_scintilla_utf16_length(text.as_ptr(), text.len()) as u32 }
    }
}

/// Where the leading edge of a character is, and what is known about its cluster.
fn hit_test(layout: &IDWriteTextLayout, position: u32) -> (f32, DWRITE_HIT_TEST_METRICS) {
    let (mut x, mut y) = (0.0, 0.0);
    let mut metrics = DWRITE_HIT_TEST_METRICS::default();
    // A failure leaves zeros.
    let _ = unsafe { layout.HitTestTextPosition(position, false, &mut x, &mut y, &mut metrics) };
    (x, metrics)
}

/// `FillTextLayoutFormats`. Each char can have its own style, so we fill the layout with the
/// format of each char.
fn fill_text_layout_formats(screen_line: &dyn IScreenLine, layout: &IDWriteTextLayout) {
    let text = screen_line.text();
    let mut byte_position = 0;
    let mut layout_position = 0;
    while byte_position < text.len() {
        let byte_count = utf8_bytes_of_lead(text[byte_position]);
        let code_units = if byte_count == 4 { 2 } else { 1 };
        let range = DWRITE_TEXT_RANGE { startPosition: layout_position, length: code_units };

        let mut representation_width = screen_line.representation_width(byte_position);
        if representation_width == 0.0 && text[byte_position] == b'\t' {
            let x = hit_test(layout, layout_position).0.into();
            representation_width = screen_line.tab_position_after(x) - x;
        }
        if representation_width > 0.0 {
            let blob: IDWriteInlineObject = BlobInline { width: representation_width as f32 }.into();
            let _ = unsafe { layout.SetInlineObject(&blob, range) };
        }

        if let Some(format) = FontDirectWrite::cast(screen_line.font_of_position(byte_position)).and_then(|font| font.format.as_ref()) {
            set_format(layout, &format.text_format, range);
        }

        byte_position += byte_count;
        layout_position += code_units;
    }
}

/// Give a range of a layout everything that a format says about its font. What cannot be set
/// stays as it is in the format of the first character.
fn set_format(layout: &IDWriteTextLayout, format: &IDWriteTextFormat, range: DWRITE_TEXT_RANGE) {
    unsafe {
        // Both lengths are without the terminating NUL.
        let mut family_name = vec![0; format.GetFontFamilyNameLength() as usize + 1];
        if format.GetFontFamilyName(&mut family_name).is_ok() {
            let _ = layout.SetFontFamilyName(PCWSTR(family_name.as_ptr()), range);
        }
        let _ = layout.SetFontSize(format.GetFontSize(), range);
        let _ = layout.SetFontWeight(format.GetFontWeight(), range);
        let _ = layout.SetFontStyle(format.GetFontStyle(), range);
        let mut locale_name = vec![0; format.GetLocaleNameLength() as usize + 1];
        if format.GetLocaleName(&mut locale_name).is_ok() {
            let _ = layout.SetLocaleName(PCWSTR(locale_name.as_ptr()), range);
        }
        let _ = layout.SetFontStretch(format.GetFontStretch(), range);
        if let Ok(collection) = format.GetFontCollection() {
            let _ = layout.SetFontCollection(&collection, range);
        }
    }
}

impl IScreenLineLayout for ScreenLineLayout {
    /// `PositionFromX`: the text position at a distance from the left. If hitting the
    /// trailing side of a cluster, the leading edge of the following text position, unless
    /// `char_position`.
    fn position_from_x(&mut self, x_distance: XYPosition, char_position: bool) -> usize {
        let Some(layout) = &self.layout else {
            return 0;
        };
        let (mut is_trailing_hit, mut is_inside) = (BOOL::default(), BOOL::default());
        let mut metrics = DWRITE_HIT_TEST_METRICS::default();
        // A failure leaves the start of the line.
        let _ = unsafe { layout.HitTestPoint(x_distance as f32, 0.0, &mut is_trailing_hit, &mut is_inside, &mut metrics) };
        let mut position = metrics.textPosition as usize;
        if is_trailing_hit.as_bool() {
            // Uses hit-testing to align the current caret position to a whole cluster,
            // rather than residing in the middle of a base character + diacritic,
            // surrogate pair, or character + UVS.
            let (_, cluster) = hit_test(layout, metrics.textPosition);
            position = cluster.textPosition as usize;
            if !char_position {
                position += cluster.length as usize;
            }
        }
        // Get the character position in original string
        unsafe { notex_scintilla_utf8_position(self.text.as_ptr(), self.text.len(), position) }
    }

    /// `XFromPosition`: the point of the caret position.
    fn x_from_position(&mut self, caret_position: usize) -> XYPosition {
        self.layout.as_ref().map_or(0.0, |layout| hit_test(layout, self.position_in_layout(caret_position)).0.into())
    }

    /// `FindRangeIntervals`: the selection range rectangles.
    fn find_range_intervals(&mut self, start: usize, end: usize) -> Vec<Interval> {
        let Some(layout) = self.layout.as_ref().filter(|_| start != end) else {
            return Vec::new();
        };
        let start = self.position_in_layout(start);
        let length = self.position_in_layout(end).abs_diff(start);

        // Simple selection often produces just 2 hits. First try with 2 elements and if more
        // needed, allocate.
        let mut metrics = vec![DWRITE_HIT_TEST_METRICS::default(); 2];
        let mut count = metrics.len() as u32;
        // The count is right when there is not enough room, and then that is an error too.
        let mut test = |metrics: &mut Vec<_>| {
            let _ = unsafe { layout.HitTestTextRange(start, length, 0.0, 0.0, Some(metrics), &mut count) };
            count as usize
        };
        let needed = test(&mut metrics);
        if metrics.len() < needed {
            metrics.resize(needed, DWRITE_HIT_TEST_METRICS::default());
            test(&mut metrics);
        }
        metrics.truncate(count as usize);
        metrics.iter().map(|hit| Interval::new(hit.left.into(), (hit.left + hit.width).into())).collect()
    }
}
