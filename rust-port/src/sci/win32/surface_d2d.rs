// Rust port of Scintilla's SurfaceD2D.h and SurfaceD2D.cxx: drawing with Direct2D and
// DirectWrite on Windows, and of what ScintillaWin.cxx and PlatWin.cxx do with Direct2D.
// Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

//! The surface and font for the technologies that draw with Direct2D, all but
//! `Technology::Default`. `allocate` and `font::allocate` are the parts of
//! `Surface::Allocate` and `Font::Allocate` for them; `surfaces` chooses by technology.
//!
//! This file has the surface with its target, its brush and its clips. `drawing` has the
//! shapes and images, `text` drawing and measuring text, `font` the font and `layout` the
//! bidirectional layout of a line. `direct2d` loads the libraries, `targets` has the render
//! targets of a window with their device and swap chain, and `cursor` draws the reverse
//! arrow.
//!
//! # Resources
//!
//! Interfaces are those of the `windows` crate, which counts references: a clone adds one
//! and a drop releases it. A drawing context is passed around as a borrowed pointer
//! (`SurfaceId`), to which the surface adds a reference of its own. No type of that crate is
//! in an interface of the rest of the engine.
//!
//! # Differences from the original
//!
//! - After `direct2d::release`, Direct2D can be loaded again. The libraries stay loaded, as
//!   fonts and targets may still be used then. The original frees them and never makes
//!   factories again.
//! - Without a target nothing is drawn, and a pixmap for such a surface has no target
//!   either. The original uses the null pointer in `LineDraw`, `Copy`, `AllocatePixMap`,
//!   `Init` and the variant of `FillRectangle` that takes a pattern.
//! - A font or a surface of another platform: nothing is drawn or copied, and widths and
//!   metrics are 0. The original throws an exception. A font from before Direct2D was
//!   loaded has no text format, and is treated as the original treats one that the system
//!   could not make; a line layout with such a font keeps the format of its first
//!   character. The original uses the null pointer.
//! - Positions that the system does not know are 0, or the last known one. The original
//!   leaves what was there before: when measuring fails, and when the code page makes one
//!   character of several bytes. For text that ends within a character of two bytes it also
//!   writes one position too many.
//! - Popping a clip that was never set does nothing. The original counts below zero, after
//!   which `Release` pops four thousand million clips.
//! - Images whose pixels are fewer than their size says or whose size is not above 0 are
//!   not drawn. The original reads other memory.
//! - A stadium whose stroke is wider than the radius of its round end is left out when the
//!   other end is not round, as Direct2D refuses such an arc. The original draws the unfinished
//!   outline all the same, for which Direct2D then refuses everything else drawn.
//! - A line layout releases the font collections it asks fonts for. The original leaks a
//!   reference for each character.
//! - A position after the end of the text in a line layout is its end. The original throws.
//! - When the font tells no line metrics, its line spacing stays as it is. The original
//!   sets it to 0.
//! - A lost Direct3D device is replaced when the next target is made. The original uses it
//!   until the window is destroyed, and draws nothing from then on.
//! - The geometry of a cursor is made before drawing begins, so that a failure does not
//!   leave the target drawing.

mod cursor;
pub mod direct2d;
mod drawing;
pub mod font;
mod layout;
pub mod targets;
#[cfg(test)]
mod tests;
mod text;

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1BitmapRenderTarget, ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
};
use windows::Win32::Graphics::DirectWrite::IDWriteRenderingParams1;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN;
use windows_sys::Win32::System::WindowsProgramming::MulDiv;

pub use cursor::paint_arrow;

use super::dpi::dpi_for_window;
use super::{DPI_DEFAULT, POINTS_PER_INCH, USER_DEFAULT_SCREEN_DPI};
use crate::sci::geometry::{pixel_align_rectangle, ColourRGBA, ColourStop, Fill, FillStroke, PRectangle, Point, Stroke, XYPosition};
use crate::sci::scintilla_types::{FontQuality, Supports};
use crate::sci::surface::{
    Ends, Font, GradientOptions, IScreenLine, IScreenLineLayout, Surface, SurfaceId, SurfaceMode, ThreadSafeMeasure, WindowId,
};
use text::{Measurer, UTF8};

/// `Surface::Allocate` for any technology but `Technology::Default`.
pub fn allocate() -> Box<dyn Surface> {
    Box::new(SurfaceD2d::default())
}

/// `DPointFromPoint`. A macro because the type of a point is in a crate that only
/// `windows` depends on, so it has no name here.
macro_rules! d2d_point {
    ($point:expr) => {{
        let point: $crate::sci::geometry::Point = $point;
        let mut converted = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE::default().point;
        (converted.X, converted.Y) = (point.x as f32, point.y as f32);
        converted
    }};
}
use d2d_point;

/// `RectangleFromPRectangle`.
const fn rect_f(rc: PRectangle) -> D2D_RECT_F {
    D2D_RECT_F { left: rc.left as f32, top: rc.top as f32, right: rc.right as f32, bottom: rc.bottom as f32 }
}

/// `ColorFromColourAlpha`.
fn colour_f(colour: ColourRGBA) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: colour.get_red_component(),
        g: colour.get_green_component(),
        b: colour.get_blue_component(),
        a: colour.get_alpha_component(),
    }
}

/// `invalidFontQuality`.
const INVALID_FONT_QUALITY: FontQuality = FontQuality::QualityMask;

/// `RenderingParams`: how text is smoothed on the monitor of a window. Shared by its
/// surfaces, which see when they change.
#[derive(Default)]
struct RenderingParams {
    default: RefCell<Option<IDWriteRenderingParams1>>,
    /// With the user's contrast for ClearType.
    custom: RefCell<Option<IDWriteRenderingParams1>>,
}

/// `SurfaceD2D`.
struct SurfaceD2d {
    measurer: Measurer,
    /// Text measuring surface: there is neither this nor `bitmap_target`.
    /// Window surface: there is this but no `bitmap_target`.
    /// Bitmap drawing surface: both are there and the same.
    target: Option<ID2D1RenderTarget>,
    bitmap_target: Option<ID2D1BitmapRenderTarget>,
    clips_active: usize,
    brush: Option<ID2D1SolidColorBrush>,
    /// How the target was told to smooth text. `INVALID_FONT_QUALITY` when it was not.
    font_quality: FontQuality,
    log_pixels_y: i32,
    device_scale_factor: i32,
    rendering_params: Option<Rc<RenderingParams>>,
}

impl Default for SurfaceD2d {
    fn default() -> Self {
        Self {
            measurer: Measurer::default(),
            target: None,
            bitmap_target: None,
            clips_active: 0,
            brush: None,
            font_quality: INVALID_FONT_QUALITY,
            log_pixels_y: USER_DEFAULT_SCREEN_DPI as i32,
            device_scale_factor: 1,
            rendering_params: None,
        }
    }
}

impl Drop for SurfaceD2d {
    fn drop(&mut self) {
        self.clear();
    }
}

impl SurfaceD2d {
    /// The constructor for a surface with a bitmap of its own, like the target of `self`.
    fn with_bitmap(&self, width: i32, height: i32) -> Self {
        let mut surface = Self::default();
        (surface.measurer, surface.log_pixels_y) = (self.measurer, self.log_pixels_y);
        surface.rendering_params.clone_from(&self.rendering_params);
        let Some(compatible) = &self.target else {
            return surface;
        };
        let size = D2D_SIZE_F { width: width as f32, height: height as f32 };
        // An unknown format is that of the other target.
        let format = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_UNKNOWN, alphaMode: D2D1_ALPHA_MODE_IGNORE };
        let created = unsafe { compatible.CreateCompatibleRenderTarget(Some(&size), None, Some(&format), D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE) };
        if let Ok(bitmap_target) = created {
            surface.set_target(Some((*bitmap_target).clone()));
            unsafe { bitmap_target.BeginDraw() };
            surface.bitmap_target = Some(bitmap_target);
        }
        surface
    }

    /// Draw on a target, whose resolution says how many pixels there are to a unit.
    fn set_target(&mut self, target: Option<ID2D1RenderTarget>) {
        if let Some(target) = &target {
            let (mut dpi_x, mut dpi_y) = (0.0, 0.0);
            unsafe { target.GetDpi(&mut dpi_x, &mut dpi_y) };
            self.device_scale_factor = (dpi_x / DPI_DEFAULT) as i32;
        }
        self.target = target;
    }

    /// `Clear`.
    fn clear(&mut self) {
        self.brush = None;
        let clips_active = std::mem::take(&mut self.clips_active);
        let bitmap_target = self.bitmap_target.take();
        if let Some(target) = self.target.take() {
            unsafe {
                for _ in 0..clips_active {
                    target.PopAxisAlignedClip();
                }
                if bitmap_target.is_some() {
                    // There is nothing to do about a failure: the next painting makes another bitmap.
                    let _ = target.EndDraw(None, None);
                }
            }
        }
    }

    /// `SetScale`.
    fn set_scale(&mut self, wid: WindowId) {
        self.font_quality = INVALID_FONT_QUALITY;
        self.log_pixels_y = dpi_for_window(wid) as i32;
    }

    /// `D2DPenColourAlpha`: the target and a brush of a colour to draw on it with.
    fn with_brush(&mut self, colour: ColourRGBA) -> Option<(&ID2D1RenderTarget, &ID2D1SolidColorBrush)> {
        let target = self.target.as_ref()?;
        let colour = colour_f(colour);
        match &self.brush {
            Some(brush) => unsafe { brush.SetColor(&colour) },
            None => self.brush = unsafe { target.CreateSolidColorBrush(&colour, None) }.ok(),
        }
        Some((target, self.brush.as_ref()?))
    }

    /// The surface behind one of the drawing contract, if it is one of these.
    fn from_surface(surface: &mut dyn Surface) -> Option<&mut Self> {
        let surface: &mut dyn Any = surface;
        surface.downcast_mut()
    }
}

impl Surface for SurfaceD2d {
    fn init(&mut self, wid: WindowId) {
        self.clear();
        self.set_scale(wid);
    }

    fn init_drawing(&mut self, sid: SurfaceId, wid: WindowId) {
        self.clear();
        self.set_scale(wid);
        // SAFETY: a drawing context of these technologies is a render target, which the
        // caller keeps at least until this function returns.
        self.set_target(unsafe { ID2D1RenderTarget::from_raw_borrowed(&sid) }.cloned());
    }

    fn allocate_pix_map(&mut self, width: i32, height: i32) -> Box<dyn Surface> {
        Box::new(self.with_bitmap(width, height))
    }

    fn set_mode(&mut self, mode: SurfaceMode) {
        self.measurer.mode = mode;
    }

    fn release(&mut self) {
        self.clear();
    }

    fn supports_feature(&mut self, feature: Supports) -> i32 {
        i32::from(matches!(
            feature,
            Supports::LineDrawsFinal
                | Supports::FractionalStrokeWidth
                | Supports::TranslucentStroke
                | Supports::PixelModification
                | Supports::ThreadSafeMeasureWidths
        ))
    }

    fn initialised(&mut self) -> bool {
        self.target.is_some()
    }

    fn log_pixels_y(&mut self) -> i32 {
        self.log_pixels_y
    }

    fn pixel_divisions(&mut self) -> i32 {
        self.device_scale_factor
    }

    fn device_height_font(&mut self, points: i32) -> i32 {
        unsafe { MulDiv(points, self.log_pixels_y, POINTS_PER_INCH) }
    }

    fn line_draw(&mut self, start: Point, end: Point, stroke: Stroke) {
        self.stroke_line(start, end, stroke);
    }

    fn poly_line(&mut self, pts: &[Point], stroke: Stroke) {
        self.stroke_poly_line(pts, stroke);
    }

    fn polygon(&mut self, pts: &[Point], fill_stroke: FillStroke) {
        self.paint_polygon(pts, fill_stroke);
    }

    fn rectangle_draw(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        self.paint_square_rectangle(rc, fill_stroke);
    }

    fn rectangle_frame(&mut self, rc: PRectangle, stroke: Stroke) {
        self.stroke_frame(rc, stroke);
    }

    fn fill_rectangle(&mut self, rc: PRectangle, fill: Fill) {
        if let Some((target, brush)) = self.with_brush(fill.colour) {
            unsafe { target.FillRectangle(&rect_f(rc), brush) };
        }
    }

    fn fill_rectangle_aligned(&mut self, rc: PRectangle, fill: Fill) {
        self.fill_rectangle(pixel_align_rectangle(rc, self.device_scale_factor), fill);
    }

    fn fill_rectangle_pattern(&mut self, rc: PRectangle, surface_pattern: &mut dyn Surface) {
        self.fill_with_pattern(rc, surface_pattern);
    }

    fn rounded_rectangle(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        self.paint_rounded_rectangle(rc, fill_stroke);
    }

    fn alpha_rectangle(&mut self, rc: PRectangle, corner_size: XYPosition, fill_stroke: FillStroke) {
        self.paint_alpha_rectangle(rc, corner_size, fill_stroke);
    }

    fn gradient_rectangle(&mut self, rc: PRectangle, stops: &[ColourStop], options: GradientOptions) {
        self.fill_gradient(rc, stops, options);
    }

    fn draw_rgba_image(&mut self, rc: PRectangle, width: i32, height: i32, pixels_image: &[u8]) {
        self.draw_image(rc, width, height, pixels_image);
    }

    fn ellipse(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        self.paint_ellipse(rc, fill_stroke);
    }

    fn stadium(&mut self, rc: PRectangle, fill_stroke: FillStroke, ends: Ends) {
        self.paint_stadium(rc, fill_stroke, ends);
    }

    fn copy(&mut self, rc: PRectangle, from: Point, surface_source: &mut dyn Surface) {
        self.copy_from(rc, from, surface_source);
    }

    fn layout(&mut self, screen_line: &dyn IScreenLine) -> Option<Box<dyn IScreenLineLayout>> {
        Some(layout::create(screen_line))
    }

    fn draw_text_no_clip(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.draw_opaque_text(rc, font, ybase, text, (fore, back), false, None);
    }

    fn draw_text_clipped(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.draw_opaque_text(rc, font, ybase, text, (fore, back), true, None);
    }

    fn draw_text_transparent(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        self.draw_transparent_text(rc, font, ybase, text, fore, None);
    }

    fn measure_widths(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.measurer.measure_widths_shared(font, text, positions);
    }

    fn width_text(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        self.measurer.width(font, text, None)
    }

    fn draw_text_no_clip_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.draw_opaque_text(rc, font, ybase, text, (fore, back), false, UTF8);
    }

    fn draw_text_clipped_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.draw_opaque_text(rc, font, ybase, text, (fore, back), true, UTF8);
    }

    fn draw_text_transparent_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        self.draw_transparent_text(rc, font, ybase, text, fore, UTF8);
    }

    fn measure_widths_utf8(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.measurer.measure_widths_utf8_shared(font, text, positions);
    }

    fn width_text_utf8(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        self.measurer.width(font, text, UTF8)
    }

    fn ascent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        font::metrics(font).ascent.ceil().into()
    }

    fn descent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        font::metrics(font).descent.ceil().into()
    }

    fn internal_leading(&mut self, font: Option<&dyn Font>) -> XYPosition {
        font::metrics(font).internal_leading.floor().into()
    }

    fn height(&mut self, font: Option<&dyn Font>) -> XYPosition {
        let metrics = font::metrics(font);
        (metrics.ascent.ceil() + metrics.descent.ceil()).into()
    }

    fn average_char_width(&mut self, font: Option<&dyn Font>) -> XYPosition {
        text::average_char_width(font)
    }

    fn set_clip(&mut self, rc: PRectangle) {
        if let Some(target) = &self.target {
            unsafe { target.PushAxisAlignedClip(&rect_f(rc), D2D1_ANTIALIAS_MODE_ALIASED) };
            self.clips_active += 1;
        }
    }

    fn pop_clip(&mut self) {
        if let Some(target) = &self.target
            && self.clips_active > 0
        {
            unsafe { target.PopAxisAlignedClip() };
            self.clips_active -= 1;
        }
    }

    fn flush_cached_state(&mut self) {}

    fn flush_drawing(&mut self) {
        if let Some(target) = &self.target {
            // Errors stay with the target until its drawing ends.
            let _ = unsafe { target.Flush(None, None) };
        }
    }

    fn thread_safe_measure(&self) -> Option<&dyn ThreadSafeMeasure> {
        Some(&self.measurer)
    }
}
