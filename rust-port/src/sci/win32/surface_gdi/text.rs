//! Drawing and measuring text with SurfaceGDI.cxx. Text in UTF-8 is drawn as UTF-16, and
//! text in another code page as the bytes it is: the system converts it by the character set
//! of the font.

use std::ops::Range;
use std::ptr;

use windows_sys::Win32::Foundation::SIZE;
use windows_sys::Win32::Graphics::Gdi::{
    ExtTextOutA, ExtTextOutW, GetTextExtentExPointA, GetTextExtentExPointW, GetTextExtentPoint32A, GetTextExtentPoint32W, GetTextMetricsA, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, ETO_CLIPPED, ETO_OPAQUE, ETO_OPTIONS, HFONT, OPAQUE, TEXTMETRICA, TRANSPARENT,
};

use super::font::{font_handle, font_handles, FontHandles};
use super::{colour_ref, SurfaceGdi};
use crate::sci::document::CP_UTF8;
use crate::sci::geometry::{trunc_i32, ColourRGBA, PRectangle, XYPosition};
use crate::sci::surface::Font;
use crate::sci::uni_conversion::utf8_bytes_of_lead;
use crate::sci::win32::rect_from_prectangle;
use crate::sci::win32::text::text_wide;

/// The code page for the functions that take UTF-8 whatever the mode is.
pub(super) const UTF8: i32 = CP_UTF8;
pub(super) const OPAQUE_CLIPPED: ETO_OPTIONS = ETO_OPAQUE | ETO_CLIPPED;

/// `maxWidthMeasure`.
const MAX_WIDTH_MEASURE: i32 = i32::MAX;
/// `maxLenText`. There appears to be a 16 bit string length limit in GDI on NT.
const MAX_LEN_TEXT: i32 = 65535;

/// Hangul: jamo, compatibility jamo, the extended jamo and syllables.
fn is_hangul(unit: u16) -> bool {
    matches!(unit, 0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF)
}

/// The parts of `wide` and the font each is drawn in. Hangul goes to the font for it when the
/// font has none; otherwise the whole text is one part.
fn runs(wide: &[u16], handles: FontHandles) -> Vec<(Range<usize>, HFONT)> {
    if handles.hangul.is_null() || !wide.iter().copied().any(is_hangul) {
        return vec![(0..wide.len(), handles.font)];
    }
    let mut runs: Vec<(Range<usize>, HFONT)> = Vec::new();
    for (at, &unit) in wide.iter().enumerate() {
        let font = if is_hangul(unit) { handles.hangul } else { handles.font };
        match runs.last_mut() {
            Some((range, last)) if *last == font => range.end = at + 1,
            _ => runs.push((at..at + 1, font)),
        }
    }
    runs
}

impl SurfaceGdi {
    /// `SetFont`, once it is known to be a font of GDI.
    fn select_font(&mut self, hfont: HFONT) {
        let previous = unsafe { SelectObject(self.hdc, hfont) };
        if self.font_old.is_null() {
            self.font_old = previous;
        }
    }

    /// `DrawTextCommon` and `DrawTextCommonUTF8`.
    fn text_out(&mut self, rc: PRectangle, handles: FontHandles, ybase: XYPosition, text: &[u8], options: ETO_OPTIONS, code_page: i32) {
        self.select_font(handles.font);
        let rcw = rect_from_prectangle(rc);
        let y_base = trunc_i32(ybase);
        unsafe {
            if code_page != UTF8 {
                ExtTextOutA(self.hdc, rcw.left, y_base, options, &rcw, text.as_ptr(), text.len() as u32, ptr::null());
                return;
            }
            let wide = text_wide(text, UTF8);
            let runs = runs(&wide, handles);
            if let [(_, font)] = runs[..] {
                self.select_font(font);
                ExtTextOutW(self.hdc, rcw.left, y_base, options, &rcw, wide.as_ptr(), wide.len() as u32, ptr::null());
                return;
            }
            // The background once, then each part after the one before it. The cells of the
            // Hangul font are taller than the line, so no part fills its own.
            if options & ETO_OPAQUE != 0 {
                ExtTextOutW(self.hdc, rcw.left, y_base, options, &rcw, ptr::null(), 0, ptr::null());
            }
            let mode = SetBkMode(self.hdc, TRANSPARENT as i32);
            let mut x = rcw.left;
            for (range, font) in runs {
                self.select_font(font);
                let part = &wide[range];
                ExtTextOutW(self.hdc, x, y_base, options & !ETO_OPAQUE, &rcw, part.as_ptr(), part.len() as u32, ptr::null());
                let mut size = SIZE::default();
                GetTextExtentPoint32W(self.hdc, part.as_ptr(), part.len() as i32, &mut size);
                x += size.cx;
            }
            SetBkMode(self.hdc, mode);
        }
    }

    /// The position after each unit of `wide`, as `GetTextExtentExPointW` gives them, for as
    /// many units as it gives. None when it fails.
    fn wide_positions(&mut self, wide: &[u16], handles: FontHandles) -> Option<Vec<i32>> {
        let mut positions = Vec::with_capacity(wide.len());
        for (range, font) in runs(wide, handles) {
            self.select_font(font);
            let part = &wide[range];
            let mut fit = 0;
            let mut size = SIZE::default();
            let mut poses = vec![0; part.len()];
            if unsafe { GetTextExtentExPointW(self.hdc, part.as_ptr(), part.len() as i32, MAX_WIDTH_MEASURE, &mut fit, poses.as_mut_ptr(), &mut size) } == 0 {
                // Failure
                return None;
            }
            let start = positions.last().copied().unwrap_or(0);
            let fit = usize::try_from(fit).unwrap_or(0);
            positions.extend(poses[..fit.min(part.len())].iter().map(|pose| start + pose));
            if fit < part.len() {
                break;
            }
        }
        Some(positions)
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
        options: ETO_OPTIONS,
        code_page: i32,
    ) {
        let Some(handles) = font_handles(font) else {
            return;
        };
        unsafe {
            SetTextColor(self.hdc, colour_ref(colours.0));
            SetBkColor(self.hdc, colour_ref(colours.1));
        }
        self.text_out(rc, handles, ybase, text, options, code_page);
    }

    /// `DrawTextTransparent` and its variant for UTF-8.
    pub(super) fn draw_transparent_text(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, code_page: i32) {
        let Some(handles) = font_handles(font) else {
            return;
        };
        // Avoid drawing spaces in transparent mode
        if text.iter().all(|&ch| ch == b' ') {
            return;
        }
        unsafe {
            SetTextColor(self.hdc, colour_ref(fore));
            SetBkMode(self.hdc, TRANSPARENT as i32);
        }
        self.text_out(rc, handles, ybase, text, 0, code_page);
        unsafe { SetBkMode(self.hdc, OPAQUE as i32) };
    }

    /// `MeasureWidths` and its variant for UTF-8.
    pub(super) fn measure_text(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition], code_page: i32) {
        let positions = &mut positions[..text.len()];
        // Zero positions to avoid random behaviour on failure.
        positions.fill(0.0);
        let Some(handles) = font_handles(font) else {
            return;
        };
        self.select_font(handles.font);
        // How many UTF-16 units or bytes the system knows the position of
        let mut fit = 0;
        let mut size = SIZE::default();
        let mut i = 0;
        if code_page == UTF8 {
            let wide = text_wide(text, UTF8);
            let Some(poses) = self.wide_positions(&wide, handles) else {
                return;
            };
            fit = poses.len() as i32;
            // Map the widths given for UTF-16 characters back onto the UTF-8 input string
            let mut unit = 0;
            while unit < poses.len() && i < text.len() {
                let byte_count = utf8_bytes_of_lead(text[i]);
                if byte_count == 4 {
                    // Non-BMP, but only one unit when the text ends within the character.
                    unit = (unit + 1).min(poses.len() - 1);
                }
                let end = text.len().min(i + byte_count);
                positions[i..end].fill(poses[unit].into());
                i = end;
                unit += 1;
            }
        } else {
            let mut poses = vec![0; text.len()];
            if unsafe { GetTextExtentExPointA(self.hdc, text.as_ptr(), text.len() as i32, MAX_WIDTH_MEASURE, &mut fit, poses.as_mut_ptr(), &mut size) } == 0 {
                // Eeek - a NULL DC or other foolishness could cause this.
                return;
            }
            poses.truncate(usize::try_from(fit).unwrap_or(0));
            for (position, &pose) in positions.iter_mut().zip(&poses) {
                *position = pose.into();
            }
            i = poses.len();
        }
        // If any positions not filled in then use the last position for them
        let last = usize::try_from(fit).unwrap_or(0).checked_sub(1).and_then(|last| positions.get(last)).copied().unwrap_or(0.0);
        positions[i..].fill(last);
    }

    /// `WidthText` and its variant for UTF-8.
    pub(super) fn width_of_text(&mut self, font: Option<&dyn Font>, text: &[u8], code_page: i32) -> XYPosition {
        let Some(handles) = font_handles(font) else {
            return 0.0;
        };
        self.select_font(handles.font);
        let mut size = SIZE::default();
        unsafe {
            if code_page != UTF8 {
                GetTextExtentPoint32A(self.hdc, text.as_ptr(), (text.len() as i32).min(MAX_LEN_TEXT), &mut size);
                return size.cx.into();
            }
            let wide = text_wide(text, UTF8);
            let mut width = 0;
            for (range, font) in runs(&wide, handles) {
                self.select_font(font);
                let part = &wide[range];
                GetTextExtentPoint32W(self.hdc, part.as_ptr(), part.len() as i32, &mut size);
                width += size.cx;
            }
            width.into()
        }
    }

    /// What `Ascent` and its neighbours ask for.
    pub(super) fn metrics(&mut self, font: Option<&dyn Font>) -> TEXTMETRICA {
        let mut metrics = TEXTMETRICA::default();
        if let Some(hfont) = font_handle(font) {
            self.select_font(hfont);
            unsafe { GetTextMetricsA(self.hdc, &mut metrics) };
        }
        metrics
    }
}
