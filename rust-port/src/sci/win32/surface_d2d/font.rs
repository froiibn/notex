//! The font of SurfaceD2D.cxx and the text layouts made with it.

use std::any::Any;
use std::ptr;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory1, IDWriteTextFormat, IDWriteTextLayout, DWRITE_FONT_STRETCH, DWRITE_FONT_STRETCH_ULTRA_CONDENSED, DWRITE_FONT_STRETCH_ULTRA_EXPANDED,
    DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_LINE_METRICS, DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows_sys::Win32::Graphics::Gdi::{CreateFontIndirectW, HFONT, LOGFONTW};

use super::direct2d;
use crate::sci::document::CP_UTF8;
use crate::sci::scintilla_types::{CharacterSet, FontQuality};
use crate::sci::surface::{Font, FontParameters};
use crate::sci::win32::text::{code_page_from_char_set, text_wide};
use crate::sci::win32::{font_win, FontWin};

/// `Font::Allocate` for any technology but `Technology::Default`.
pub fn allocate(fp: &FontParameters<'_>) -> Box<dyn FontWin> {
    Box::new(FontDirectWrite::new(fp))
}

/// What a font tells about its lines, before rounding.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Metrics {
    pub ascent: f32,
    pub descent: f32,
    pub internal_leading: f32,
}

/// The factory and the description of a font. There is none without DirectWrite, or when
/// the system could not make the font.
#[derive(Clone)]
pub(super) struct Format {
    dwrite: IDWriteFactory1,
    pub text_format: IDWriteTextFormat,
}

impl Format {
    /// Layouts for measuring are this large, so that text hardly ever reaches their end.
    const MAX_WIDTH: f32 = 10_000.0;
    const MAX_HEIGHT: f32 = 1000.0;

    fn new(fp: &FontParameters<'_>) -> Option<Self> {
        let dwrite = direct2d::load()?.dwrite;
        let face = text_zero_terminated(fp.face_name);
        let locale = text_zero_terminated(fp.locale_name);
        let weight = DWRITE_FONT_WEIGHT(fp.weight.0.clamp(1, 999));
        let style = if fp.italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL };
        let stretch = DWRITE_FONT_STRETCH(fp.stretch.0.clamp(DWRITE_FONT_STRETCH_ULTRA_CONDENSED.0, DWRITE_FONT_STRETCH_ULTRA_EXPANDED.0));
        let create = |locale| unsafe { dwrite.CreateTextFormat(PCWSTR(face.as_ptr()), None, weight, style, stretch, fp.size as f32, locale) };
        let text_format = create(PCWSTR(locale.as_ptr()))
            // Possibly a bad locale name like "/" so try "en-us".
            .or_else(|error| if error.code() == E_INVALIDARG { create(w!("en-us")) } else { Err(error) })
            .ok()?;
        unsafe { text_format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP) }.ok()?;
        Some(Self { dwrite, text_format })
    }

    /// `LayoutCreate`.
    pub fn layout_within(&self, text: &[u16], max_width: f32, max_height: f32) -> Option<IDWriteTextLayout> {
        unsafe { self.dwrite.CreateTextLayout(text, &self.text_format, max_width, max_height) }.ok()
    }

    pub fn layout(&self, text: &[u16]) -> Option<IDWriteTextLayout> {
        self.layout_within(text, Self::MAX_WIDTH, Self::MAX_HEIGHT)
    }

    /// Measure a line, and make all lines as high as that one. Changes `metrics` as far as
    /// the system knows better.
    fn unify_lines(&self, metrics: &mut Metrics) -> Option<()> {
        const MAX_LINES: usize = 2;
        let layout = self.layout(&[u16::from(b'X')])?;
        let mut lines = [DWRITE_LINE_METRICS::default(); MAX_LINES];
        let mut line_count = 0;
        unsafe { layout.GetLineMetrics(Some(&mut lines), &mut line_count) }.ok()?;
        let [DWRITE_LINE_METRICS { height, baseline, .. }, _] = lines;
        (metrics.ascent, metrics.descent) = (baseline, height - baseline);
        let mut em_height = 0.0;
        if unsafe { layout.GetFontSize(0, &mut em_height, None) }.is_ok() {
            metrics.internal_leading = height - em_height;
        }
        unsafe { self.text_format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, height, baseline) }.ok()
    }
}

/// `FontDirectWrite`.
#[derive(Clone)]
pub(super) struct FontDirectWrite {
    pub format: Option<Format>,
    pub quality: FontQuality,
    character_set: CharacterSet,
    pub metrics: Metrics,
}

impl FontDirectWrite {
    fn new(fp: &FontParameters<'_>) -> Self {
        let mut metrics = Metrics { ascent: 2.0, descent: 1.0, internal_leading: 0.0 };
        let format = Format::new(fp);
        if let Some(format) = &format {
            format.unify_lines(&mut metrics);
        }
        Self { format, quality: fp.extra_font_flag, character_set: fp.character_set, metrics }
    }

    /// `Cast`: the font behind one of the drawing contract, if it is one of these.
    pub fn cast(font: Option<&dyn Font>) -> Option<&Self> {
        let font: &dyn Any = font_win(font)?;
        font.downcast_ref()
    }

    /// `CodePageText`: the code page of text in this font, by its character set unless the
    /// document is UTF-8.
    pub fn code_page_text(&self, code_page: i32) -> i32 {
        if code_page != CP_UTF8 && self.character_set != CharacterSet::Ansi {
            code_page_from_char_set(self.character_set, code_page as u32) as i32
        } else {
            code_page
        }
    }
}

impl Font for FontDirectWrite {}

impl FontWin for FontDirectWrite {
    fn h_font(&self) -> HFONT {
        let Some(Format { text_format, .. }) = &self.format else {
            return ptr::null_mut();
        };
        let mut lf = LOGFONTW::default();
        unsafe {
            if text_format.GetFontFamilyName(&mut lf.lfFaceName).is_err() {
                return ptr::null_mut();
            }
            lf.lfWeight = text_format.GetFontWeight().0;
            lf.lfItalic = u8::from(text_format.GetFontStyle() == DWRITE_FONT_STYLE_ITALIC);
            lf.lfHeight = -(text_format.GetFontSize() as i32);
            CreateFontIndirectW(&lf)
        }
    }

    fn duplicate(&self) -> Box<dyn FontWin> {
        Box::new(self.clone())
    }

    fn get_character_set(&self) -> CharacterSet {
        self.character_set
    }
}

/// What `Ascent` and its neighbours round.
pub(super) fn metrics(font: Option<&dyn Font>) -> Metrics {
    FontDirectWrite::cast(font).map_or_else(Metrics::default, |font| font.metrics)
}

/// `WStringFromUTF8`, with the NUL that a function of the system needs.
fn text_zero_terminated(text: &[u8]) -> Vec<u16> {
    let mut wide = text_wide(text, CP_UTF8);
    wide.push(0);
    wide
}
