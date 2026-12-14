//! Drawing and measuring text with SurfaceD2D.cxx. All text becomes UTF-16 and then a
//! layout of DirectWrite, also for drawing: explicitly creating one appears a little faster
//! than `DrawText`.

use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_TEXT_ANTIALIAS_MODE_ALIASED, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
    D2D1_TEXT_ANTIALIAS_MODE_DEFAULT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{IDWriteTextLayout, DWRITE_CLUSTER_METRICS, DWRITE_TEXT_METRICS};

use super::font::{FontDirectWrite, Format};
use super::{d2d_point, rect_f, SurfaceD2d};
use crate::sci::dbcs::{dbcs_is_lead_byte, is_dbcs_code_page};
use crate::sci::document::CP_UTF8;
use crate::sci::geometry::{ColourRGBA, Fill, PRectangle, Point, XYPosition};
use crate::sci::scintilla_types::FontQuality;
use crate::sci::surface::{Font, Surface, SurfaceMode, ThreadSafeMeasure};
use crate::sci::uni_conversion::utf8_bytes_of_lead;
use crate::sci::win32::text::text_wide;

/// The code page for the functions that take UTF-8 whatever the mode is.
pub(super) const UTF8: Option<i32> = Some(CP_UTF8);

impl SurfaceD2d {
    /// `SetFontQuality`. Without rendering parameters the target smooths text as it likes.
    fn set_font_quality(&mut self, quality: FontQuality) {
        let (Some(target), Some(params)) = (&self.target, &self.rendering_params) else {
            return;
        };
        if self.font_quality == quality {
            return;
        }
        self.font_quality = quality;
        // `DWriteMapFontQuality`
        let mode = match FontQuality(quality.0 & FontQuality::QualityMask.0) {
            FontQuality::QualityNonAntialiased => D2D1_TEXT_ANTIALIAS_MODE_ALIASED,
            FontQuality::QualityAntialiased => D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
            FontQuality::QualityLcdOptimized => D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
            _ => D2D1_TEXT_ANTIALIAS_MODE_DEFAULT,
        };
        let (default, custom) = (params.default.borrow(), params.custom.borrow());
        unsafe {
            if let Some(params) = custom.as_ref().filter(|_| mode == D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE).or(default.as_ref()) {
                target.SetTextRenderingParams(params);
            }
            target.SetTextAntialiasMode(mode);
        }
    }

    /// `DrawTextCommon`, with the colour that `with_brush` sets before it.
    #[allow(clippy::too_many_arguments, reason = "the arguments of the original function")]
    fn draw_text(&mut self, rc: PRectangle, font: &FontDirectWrite, ybase: XYPosition, text: &[u8], fore: ColourRGBA, clipped: bool, code_page: Option<i32>) {
        let Some(format) = &font.format else {
            return;
        };
        let wide = text_wide(text, code_page.unwrap_or_else(|| font.code_page_text(self.measurer.mode.code_page)));
        self.set_font_quality(font.quality);
        let Some((target, brush)) = self.with_brush(fore) else {
            return;
        };
        let Some(layout) = format.layout_within(&wide, rc.width() as f32, rc.height() as f32) else {
            return;
        };
        let origin = d2d_point!(Point::new(rc.left, ybase - XYPosition::from(font.metrics.ascent)));
        unsafe {
            if clipped {
                target.PushAxisAlignedClip(&rect_f(rc), D2D1_ANTIALIAS_MODE_ALIASED);
            }
            target.DrawTextLayout(origin, &layout, brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            if clipped {
                target.PopAxisAlignedClip();
            }
        }
    }

    /// `DrawTextNoClip`, `DrawTextClipped` and their variants for UTF-8. `colours` are those
    /// of the text and behind it.
    #[allow(clippy::too_many_arguments, reason = "the arguments of the original functions and what they differ in")]
    pub(super) fn draw_opaque_text(
        &mut self,
        rc: PRectangle,
        font: Option<&dyn Font>,
        ybase: XYPosition,
        text: &[u8],
        colours: (ColourRGBA, ColourRGBA),
        clipped: bool,
        code_page: Option<i32>,
    ) {
        if let Some(font) = FontDirectWrite::cast(font) {
            self.fill_rectangle_aligned(rc, Fill::new(colours.1));
            self.draw_text(rc, font, ybase, text, colours.0, clipped, code_page);
        }
    }

    /// `DrawTextTransparent` and its variant for UTF-8.
    pub(super) fn draw_transparent_text(
        &mut self,
        rc: PRectangle,
        font: Option<&dyn Font>,
        ybase: XYPosition,
        text: &[u8],
        fore: ColourRGBA,
        code_page: Option<i32>,
    ) {
        // Avoid drawing spaces in transparent mode
        if text.iter().all(|&ch| ch == b' ') {
            return;
        }
        if let Some(font) = FontDirectWrite::cast(font) {
            self.draw_text(rc, font, ybase, text, fore, false, code_page);
        }
    }
}

/// The part of a surface that measures. It can be used from several threads at once, as
/// DirectWrite can.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Measurer {
    pub mode: SurfaceMode,
}

impl Measurer {
    /// `MeasureWidths` and its variant for UTF-8.
    fn measure(self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition], code_page: Option<i32>) {
        let positions = &mut positions[..text.len()];
        // Zero positions to avoid random behaviour on failure.
        positions.fill(0.0);
        let Some(font) = FontDirectWrite::cast(font) else {
            return;
        };
        let code_page = code_page.unwrap_or_else(|| font.code_page_text(self.mode.code_page));
        let Some(poses) = font.format.as_ref().and_then(|format| measure_positions(format, &text_wide(text, code_page))) else {
            return;
        };

        // Map the widths given for UTF-16 characters back onto the input string
        let mut i = 0;
        let mut unit = 0;
        while i < text.len() {
            let byte_count = if code_page == CP_UTF8 {
                utf8_bytes_of_lead(text[i])
            } else if is_dbcs_code_page(code_page) && dbcs_is_lead_byte(code_page, text[i]) {
                2
            } else {
                1
            };
            if byte_count == 4 {
                // Non-BMP
                unit += 1;
            }
            let Some(&position) = poses.get(unit) else {
                break;
            };
            let end = text.len().min(i + byte_count);
            positions[i..end].fill(position);
            i = end;
            unit += 1;
        }
        // If any positions not filled in then use the last position for them
        let last = i.checked_sub(1).map_or(0.0, |last| positions[last]);
        positions[i..].fill(last);
    }

    /// `WidthText` and its variant for UTF-8.
    pub fn width(self, font: Option<&dyn Font>, text: &[u8], code_page: Option<i32>) -> XYPosition {
        let Some(font) = FontDirectWrite::cast(font) else {
            return 0.0;
        };
        let code_page = code_page.unwrap_or_else(|| font.code_page_text(self.mode.code_page));
        text_metrics(font, &text_wide(text, code_page)).map_or(1.0, |metrics| metrics.widthIncludingTrailingWhitespace.into())
    }
}

impl ThreadSafeMeasure for Measurer {
    fn measure_widths_shared(&self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.measure(font, text, positions, None);
    }

    fn measure_widths_utf8_shared(&self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.measure(font, text, positions, UTF8);
    }
}

/// `AverageCharWidth`.
pub(super) fn average_char_width(font: Option<&dyn Font>) -> XYPosition {
    const ALL_ALPHA: &[u8; 52] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let Some(font) = FontDirectWrite::cast(font) else {
        return 0.0;
    };
    text_metrics(font, &ALL_ALPHA.map(u16::from)).map_or(1.0, |metrics| (metrics.width / ALL_ALPHA.len() as f32).into())
}

fn text_metrics(font: &FontDirectWrite, text: &[u16]) -> Option<DWRITE_TEXT_METRICS> {
    let layout = font.format.as_ref()?.layout(text)?;
    let mut metrics = DWRITE_TEXT_METRICS::default();
    unsafe { layout.GetMetrics(&mut metrics) }.ok()?;
    Some(metrics)
}

/// `MeasurePositions`: where each UTF-16 unit ends.
fn measure_positions(format: &Format, text: &[u16]) -> Option<Vec<XYPosition>> {
    let clusters = cluster_metrics(&format.layout(text)?, text.len())?;
    let mut positions = Vec::with_capacity(text.len());
    let mut position = 0.0;
    // A cluster may be more than one WCHAR, such as for "ffi" which is a ligature in the Candara font
    for cluster in clusters {
        for unit in 1..=cluster.length {
            let proportion = f32::from(unit) / f32::from(cluster.length);
            positions.push(position + XYPosition::from(cluster.width * proportion));
        }
        position += XYPosition::from(cluster.width);
    }
    Some(positions)
}

/// There are at most as many clusters as units.
fn cluster_metrics(layout: &IDWriteTextLayout, units: usize) -> Option<Vec<DWRITE_CLUSTER_METRICS>> {
    let mut clusters = vec![DWRITE_CLUSTER_METRICS::default(); units];
    let mut count = 0;
    unsafe { layout.GetClusterMetrics(Some(&mut clusters), &mut count) }.ok()?;
    clusters.truncate(count as usize);
    Some(clusters)
}
