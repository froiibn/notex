// Rust port of Scintilla's SurfaceGDI.h and SurfaceGDI.cxx: drawing to GDI on Windows.
// Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! The surface and font for `Technology::Default`. `allocate` and `font::allocate` are
//! `SurfaceGDI_Allocate` and `FontGDI_Allocate`: what `SurfaceFactory::allocate` and the
//! font factory of `Win32Platform` answer for that technology. Other technologies are up to
//! the caller.
//!
//! This file has the device context with the objects selected in it, the lines and simple
//! shapes; `drawing` has the shapes that are drawn into a bitmap first, `text` the text and
//! `font` the font.
//!
//! # Resources
//!
//! The surface deletes the pens, brushes, bitmap and device context that it makes, and puts
//! back the objects that it found selected. As in the original, a device context of the
//! caller keeps the text alignment and the colours that were set last.
//!
//! # Differences from the original
//!
//! - `flush_cached_state` deletes the pen and the brush and puts the previous ones back.
//!   The original only forgets them: they are never deleted, and when something else is
//!   drawn before `Release`, that leaves them selected. Printing flushes the surface for
//!   each line.
//! - Objects that could not be selected, because there is no device context, are deleted.
//! - A font or a surface of another platform: nothing is drawn or copied, and widths and
//!   metrics are 0. The original throws an exception, for transparent text with the
//!   background mode left transparent.
//! - Metrics are 0 when the system does not know them. The original returns what was in
//!   memory.
//! - Text that ends within a character of four bytes: the position of the last character
//!   is used again for the bytes that are there. The original reads a position that was not
//!   written.
//! - A face name of 32 or more UTF-16 units is cut to the 31 that fit. The original throws
//!   for more than 32 and gives the system 32 without a terminating NUL.
//! - A gradient without stops is transparent, and images with fewer pixels than their
//!   size says or with a size below 0 are not drawn. The original reads other memory.
//! - Nothing is blended into a rectangle whose bottom is above its top. The original asks
//!   the system to, which does nothing but is recorded in an enhanced metafile.

mod drawing;
pub mod font;
#[cfg(test)]
mod tests;
mod text;

use std::any::Any;
use std::ptr;

use windows_sys::core::s;
use windows_sys::Win32::Foundation::COLORREF;
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreatePatternBrush, CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, Ellipse, ExtCreatePen, ExtTextOutA,
    FillRect, FrameRect, GetDeviceCaps, IntersectClipRect, LineTo, MoveToEx, Polygon, Polyline, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkColor, SetTextAlign,
    BS_SOLID, DT_RASDISPLAY, ETO_OPAQUE, HDC, HGDIOBJ, LOGBRUSH, LOGPIXELSY, PS_ENDCAP_ROUND, PS_GEOMETRIC, PS_INSIDEFRAME, PS_JOIN_MITER, SRCCOPY, TA_BASELINE,
    TECHNOLOGY,
};
use windows_sys::Win32::System::WindowsProgramming::MulDiv;

use super::dpi::dpi_for_window;
use super::{rect_from_prectangle, win_point_from_point, POINTS_PER_INCH, USER_DEFAULT_SCREEN_DPI};
use crate::sci::geometry::{
    lround, pixel_align_rectangle, trunc_i32, ColourRGBA, ColourStop, Fill, FillStroke, PRectangle, Point, Stroke, XYPosition,
};
use crate::sci::scintilla_types::Supports;
use crate::sci::surface::{Ends, Font, GradientOptions, IScreenLine, IScreenLineLayout, Surface, SurfaceId, SurfaceMode, WindowId};

/// `SurfaceGDI_Allocate`: a surface for `Technology::Default`.
pub fn allocate() -> Box<dyn Surface> {
    Box::new(SurfaceGdi::default())
}

/// `OpaqueRGB` as GDI wants it.
const fn colour_ref(colour: ColourRGBA) -> COLORREF {
    colour.opaque_rgb() as COLORREF
}

/// An object of the surface that is selected in its device context, and the one that was
/// there before. Both are null when there is none.
struct Selected {
    object: HGDIOBJ,
    old: HGDIOBJ,
}

impl Default for Selected {
    fn default() -> Self {
        Self { object: ptr::null_mut(), old: ptr::null_mut() }
    }
}

impl Selected {
    /// Select a new object, which belongs to the surface from now on. The last one has to
    /// be released before.
    fn select(&mut self, hdc: HDC, object: HGDIOBJ) {
        debug_assert!(self.object.is_null());
        *self = Self { object, old: unsafe { SelectObject(hdc, object) } };
    }

    /// Put the old object back and delete the one of the surface.
    fn release(&mut self, hdc: HDC) {
        let Self { object, old } = std::mem::take(self);
        unsafe {
            if !old.is_null() {
                SelectObject(hdc, old);
            }
            if !object.is_null() {
                DeleteObject(object);
            }
        }
    }
}

/// `SurfaceGDI`.
struct SurfaceGdi {
    mode: SurfaceMode,
    hdc: HDC,
    hdc_owned: bool,
    pen: Selected,
    brush: Selected,
    /// Fonts are not deleted as they are owned by a `FontGdi`.
    font_old: HGDIOBJ,
    bitmap: Selected,
    log_pixels_y: i32,
}

impl Default for SurfaceGdi {
    fn default() -> Self {
        Self {
            mode: SurfaceMode::default(),
            hdc: ptr::null_mut(),
            hdc_owned: false,
            pen: Selected::default(),
            brush: Selected::default(),
            font_old: ptr::null_mut(),
            bitmap: Selected::default(),
            log_pixels_y: USER_DEFAULT_SCREEN_DPI as i32,
        }
    }
}

impl Drop for SurfaceGdi {
    fn drop(&mut self) {
        self.clear();
    }
}

impl SurfaceGdi {
    /// A surface with a bitmap of its own, for a device like that of another.
    fn with_bitmap(hdc_compatible: HDC, width: i32, height: i32, mode: SurfaceMode, log_pixels_y: i32) -> Self {
        let mut surface = Self::default();
        (surface.mode, surface.log_pixels_y, surface.hdc_owned) = (mode, log_pixels_y, true);
        unsafe {
            surface.hdc = CreateCompatibleDC(hdc_compatible);
            surface.bitmap.select(surface.hdc, CreateCompatibleBitmap(hdc_compatible, width, height));
            SetTextAlign(surface.hdc, TA_BASELINE);
        }
        surface
    }

    /// `Clear`. A device context of the caller stays in use.
    fn clear(&mut self) {
        let hdc = self.hdc;
        self.pen.release(hdc);
        self.brush.release(hdc);
        let font_old = std::mem::replace(&mut self.font_old, ptr::null_mut());
        if !font_old.is_null() {
            unsafe { SelectObject(hdc, font_old) };
        }
        self.bitmap.release(hdc);
        if std::mem::take(&mut self.hdc_owned) {
            unsafe { DeleteDC(hdc) };
            self.hdc = ptr::null_mut();
        }
    }

    /// `PenColour`.
    fn pen_colour(&mut self, fore: ColourRGBA, width_stroke: XYPosition) {
        self.pen.release(self.hdc);
        let pen_width = lround(width_stroke);
        let pen_colour = colour_ref(fore);
        let pen = unsafe {
            if width_stroke > 1.0 {
                let brush_parameters = LOGBRUSH { lbStyle: BS_SOLID, lbColor: pen_colour, lbHatch: 0 };
                ExtCreatePen((PS_GEOMETRIC | PS_ENDCAP_ROUND | PS_JOIN_MITER) as u32, pen_width as u32, &brush_parameters, 0, ptr::null())
            } else {
                CreatePen(PS_INSIDEFRAME, pen_width, pen_colour)
            }
        };
        self.pen.select(self.hdc, pen);
    }

    /// `BrushColour`.
    fn brush_colour(&mut self, back: ColourRGBA) {
        self.brush.release(self.hdc);
        self.brush.select(self.hdc, unsafe { CreateSolidBrush(colour_ref(back)) });
    }

    /// The surface behind one of the drawing contract, if it is one of these.
    fn from_surface(surface: &mut dyn Surface) -> Option<&mut Self> {
        let surface: &mut dyn Any = surface;
        surface.downcast_mut()
    }
}

impl Surface for SurfaceGdi {
    fn init(&mut self, wid: WindowId) {
        self.clear();
        self.hdc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
        self.hdc_owned = true;
        unsafe { SetTextAlign(self.hdc, TA_BASELINE) };
        self.log_pixels_y = dpi_for_window(wid) as i32;
    }

    fn init_drawing(&mut self, sid: SurfaceId, wid: WindowId) {
        self.clear();
        self.hdc = sid;
        unsafe { SetTextAlign(self.hdc, TA_BASELINE) };
        // Windows on screen are scaled but printers are not.
        let printing = unsafe { GetDeviceCaps(self.hdc, TECHNOLOGY as i32) } != DT_RASDISPLAY as i32;
        self.log_pixels_y = if printing { unsafe { GetDeviceCaps(self.hdc, LOGPIXELSY as i32) } } else { dpi_for_window(wid) as i32 };
    }

    fn allocate_pix_map(&mut self, width: i32, height: i32) -> Box<dyn Surface> {
        Box::new(Self::with_bitmap(self.hdc, width, height, self.mode, self.log_pixels_y))
    }

    fn set_mode(&mut self, mode: SurfaceMode) {
        self.mode = mode;
    }

    fn release(&mut self) {
        self.clear();
    }

    fn supports_feature(&mut self, feature: Supports) -> i32 {
        i32::from(feature == Supports::PixelModification)
    }

    fn initialised(&mut self) -> bool {
        !self.hdc.is_null()
    }

    fn log_pixels_y(&mut self) -> i32 {
        self.log_pixels_y
    }

    fn pixel_divisions(&mut self) -> i32 {
        // Win32 uses device pixels.
        1
    }

    fn device_height_font(&mut self, points: i32) -> i32 {
        unsafe { MulDiv(points, self.log_pixels_y, POINTS_PER_INCH) }
    }

    fn line_draw(&mut self, start: Point, end: Point, stroke: Stroke) {
        self.pen_colour(stroke.colour, stroke.width);
        unsafe {
            MoveToEx(self.hdc, lround(start.x.floor()), lround(start.y.floor()), ptr::null_mut());
            LineTo(self.hdc, lround(end.x.floor()), lround(end.y.floor()));
        }
    }

    fn poly_line(&mut self, pts: &[Point], stroke: Stroke) {
        if pts.len() <= 1 {
            return;
        }
        self.pen_colour(stroke.colour, stroke.width);
        let outline: Vec<_> = pts.iter().copied().map(win_point_from_point).collect();
        unsafe { Polyline(self.hdc, outline.as_ptr(), outline.len() as i32) };
    }

    fn polygon(&mut self, pts: &[Point], fill_stroke: FillStroke) {
        self.pen_colour(fill_stroke.stroke.colour, fill_stroke.stroke.width);
        self.brush_colour(fill_stroke.fill.colour);
        let outline: Vec<_> = pts.iter().copied().map(win_point_from_point).collect();
        unsafe { Polygon(self.hdc, outline.as_ptr(), outline.len() as i32) };
    }

    fn rectangle_draw(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        self.rectangle_frame(rc, fill_stroke.stroke);
        self.fill_rectangle(rc.inset(fill_stroke.stroke.width), fill_stroke.fill);
    }

    fn rectangle_frame(&mut self, rc: PRectangle, stroke: Stroke) {
        self.brush_colour(stroke.colour);
        unsafe { FrameRect(self.hdc, &rect_from_prectangle(rc), self.brush.object) };
    }

    fn fill_rectangle(&mut self, rc: PRectangle, fill: Fill) {
        if fill.colour.is_opaque() {
            // Using ExtTextOut rather than a FillRect ensures that no dithering occurs.
            // There is no need to allocate a brush either.
            let rcw = rect_from_prectangle(rc);
            unsafe {
                SetBkColor(self.hdc, colour_ref(fill.colour));
                ExtTextOutA(self.hdc, rcw.left, rcw.top, ETO_OPAQUE, &rcw, s!(""), 0, ptr::null());
            }
        } else {
            self.alpha_rectangle(rc, 0.0, FillStroke::both(fill.colour, 1.0));
        }
    }

    fn fill_rectangle_aligned(&mut self, rc: PRectangle, fill: Fill) {
        self.fill_rectangle(pixel_align_rectangle(rc, 1), fill);
    }

    fn fill_rectangle_pattern(&mut self, rc: PRectangle, surface_pattern: &mut dyn Surface) {
        let bitmap = Self::from_surface(surface_pattern).map_or(ptr::null_mut(), |surface| surface.bitmap.object);
        unsafe {
            let brush = if bitmap.is_null() {
                // Something is wrong so display in red
                CreateSolidBrush(colour_ref(ColourRGBA::rgb(0xff, 0, 0)))
            } else {
                CreatePatternBrush(bitmap)
            };
            FillRect(self.hdc, &rect_from_prectangle(rc), brush);
            DeleteObject(brush);
        }
    }

    fn rounded_rectangle(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        const CORNER_SIZE: i32 = 8;
        self.pen_colour(fill_stroke.stroke.colour, fill_stroke.stroke.width);
        self.brush_colour(fill_stroke.fill.colour);
        let rcw = rect_from_prectangle(rc);
        unsafe { RoundRect(self.hdc, rcw.left.wrapping_add(1), rcw.top, rcw.right.wrapping_sub(1), rcw.bottom, CORNER_SIZE, CORNER_SIZE) };
    }

    fn alpha_rectangle(&mut self, rc: PRectangle, corner_size: XYPosition, fill_stroke: FillStroke) {
        self.blend_rectangle(rc, corner_size, fill_stroke);
    }

    fn gradient_rectangle(&mut self, rc: PRectangle, stops: &[ColourStop], options: GradientOptions) {
        self.blend_gradient(rc, stops, options);
    }

    fn draw_rgba_image(&mut self, rc: PRectangle, width: i32, height: i32, pixels_image: &[u8]) {
        self.blend_image(rc, width, height, pixels_image);
    }

    fn ellipse(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        self.pen_colour(fill_stroke.stroke.colour, fill_stroke.stroke.width);
        self.brush_colour(fill_stroke.fill.colour);
        let rcw = rect_from_prectangle(rc);
        unsafe { Ellipse(self.hdc, rcw.left, rcw.top, rcw.right, rcw.bottom) };
    }

    fn stadium(&mut self, rc: PRectangle, fill_stroke: FillStroke, _ends: Ends) {
        // The rectangle is just a placeholder in the original too.
        self.rectangle_draw(rc, fill_stroke);
    }

    fn copy(&mut self, rc: PRectangle, from: Point, surface_source: &mut dyn Surface) {
        let Some(source) = Self::from_surface(surface_source) else {
            return;
        };
        let [left, top, width, height, from_x, from_y] = [rc.left, rc.top, rc.width(), rc.height(), from.x, from.y].map(trunc_i32);
        unsafe { BitBlt(self.hdc, left, top, width, height, source.hdc, from_x, from_y, SRCCOPY) };
    }

    fn layout(&mut self, _screen_line: &dyn IScreenLine) -> Option<Box<dyn IScreenLineLayout>> {
        None
    }

    fn draw_text_no_clip(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.draw_opaque_text(rc, font, ybase, text, (fore, back), ETO_OPAQUE, self.mode.code_page);
    }

    fn draw_text_clipped(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.draw_opaque_text(rc, font, ybase, text, (fore, back), text::OPAQUE_CLIPPED, self.mode.code_page);
    }

    fn draw_text_transparent(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        self.draw_transparent_text(rc, font, ybase, text, fore, self.mode.code_page);
    }

    fn measure_widths(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.measure_text(font, text, positions, self.mode.code_page);
    }

    fn width_text(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        self.width_of_text(font, text, self.mode.code_page)
    }

    fn draw_text_no_clip_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.draw_opaque_text(rc, font, ybase, text, (fore, back), ETO_OPAQUE, text::UTF8);
    }

    fn draw_text_clipped_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.draw_opaque_text(rc, font, ybase, text, (fore, back), text::OPAQUE_CLIPPED, text::UTF8);
    }

    fn draw_text_transparent_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        self.draw_transparent_text(rc, font, ybase, text, fore, text::UTF8);
    }

    fn measure_widths_utf8(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.measure_text(font, text, positions, text::UTF8);
    }

    fn width_text_utf8(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        self.width_of_text(font, text, text::UTF8)
    }

    fn ascent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metrics(font).tmAscent.into()
    }

    fn descent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metrics(font).tmDescent.into()
    }

    fn internal_leading(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metrics(font).tmInternalLeading.into()
    }

    fn height(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metrics(font).tmHeight.into()
    }

    fn average_char_width(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metrics(font).tmAveCharWidth.into()
    }

    fn set_clip(&mut self, rc: PRectangle) {
        let rcw = rect_from_prectangle(rc);
        unsafe {
            SaveDC(self.hdc);
            IntersectClipRect(self.hdc, rcw.left, rcw.top, rcw.right, rcw.bottom);
        }
    }

    fn pop_clip(&mut self) {
        unsafe { RestoreDC(self.hdc, -1) };
    }

    fn flush_cached_state(&mut self) {
        self.pen.release(self.hdc);
        self.brush.release(self.hdc);
    }

    fn flush_drawing(&mut self) {}
}
