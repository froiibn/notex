// Rust port of the drawing contract in Scintilla's Platform.h: fonts, surfaces, screen
// line layouts and the platform queries (`Platform` namespace, `Font::Allocate`).
// Copyright 1998-2009 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Only the abstract contract lives here; the Win32 GDI and Direct2D implementations
// are stage 5 of rust-port/CPP_REMOVAL_PLAN.md. Differences that follow from Rust:
// - `const Font *` arguments that may be null are `Option<&dyn Font>`; fonts are shared
//   as `Arc<dyn Font>` (the original's `std::shared_ptr<Font>`). A platform finds its
//   own font type again through `Any`.
// - Text is `&[u8]` (the original's `std::string_view`), positions are written into a
//   slice as long as the text, and pixel data is a slice.
// - The two `Init` overloads are `init` and `init_drawing`, and the
//   `FillRectangle(PRectangle, Surface &)` overload is `fill_rectangle_pattern`.
// - The static platform functions are a `Platform` object installed with
//   `set_platform`; until one is installed `DefaultPlatform` answers.

use std::any::Any;
use std::ffi::c_void;
use std::sync::{Arc, PoisonError, RwLock};

use super::geometry::{ColourRGBA, ColourStop, Fill, FillStroke, Interval, PRectangle, Point, Stroke, XYPosition};
use super::scintilla_types::{CharacterSet, FontQuality, FontStretch, FontWeight, Supports, Technology};

/// `SurfaceID`: the platform's drawing context.
pub type SurfaceId = *mut c_void;
/// `WindowID`: the platform's window handle.
pub type WindowId = *mut c_void;

/// `localeNameDefault`.
pub const LOCALE_NAME_DEFAULT: &[u8] = b"en-us";

/// The description of a font to allocate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontParameters<'a> {
    /// The face name without its terminating NUL.
    pub face_name: &'a [u8],
    pub size: XYPosition,
    pub weight: FontWeight,
    pub italic: bool,
    pub extra_font_flag: FontQuality,
    pub technology: Technology,
    pub character_set: CharacterSet,
    pub locale_name: &'a [u8],
    pub stretch: FontStretch,
}

/// A platform font. Fonts are immutable once allocated and shared between styles and
/// layout threads.
pub trait Font: Any + Send + Sync {}

/// The text of one screen line handed to a platform that lays out bidirectional text.
pub trait IScreenLine {
    fn text(&self) -> &[u8];
    fn length(&self) -> usize;
    fn representation_count(&self) -> usize;
    fn width(&self) -> XYPosition;
    fn height(&self) -> XYPosition;
    fn tab_width(&self) -> XYPosition;
    fn tab_width_minimum_pixels(&self) -> XYPosition;
    fn font_of_position(&self, position: usize) -> Option<&dyn Font>;
    fn representation_width(&self, position: usize) -> XYPosition;
    fn tab_position_after(&self, x_position: XYPosition) -> XYPosition;
}

/// A platform layout of a screen line.
pub trait IScreenLineLayout {
    fn position_from_x(&mut self, x_distance: XYPosition, char_position: bool) -> usize;
    fn x_from_position(&mut self, caret_position: usize) -> XYPosition;
    fn find_range_intervals(&mut self, start: usize, end: usize) -> Vec<Interval>;
}

/// Parameters for surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SurfaceMode {
    pub code_page: i32,
    pub bidi_r2l: bool,
}

impl SurfaceMode {
    pub const fn new(code_page: i32, bidi_r2l: bool) -> Self {
        Self { code_page, bidi_r2l }
    }
}

/// `Surface::Ends`: the shapes of the two ends of a stadium.
pub mod ends {
    pub const SEMI_CIRCLES: i32 = 0x0;
    pub const LEFT_FLAT: i32 = 0x1;
    pub const LEFT_ANGLE: i32 = 0x2;
    pub const RIGHT_FLAT: i32 = 0x10;
    pub const RIGHT_ANGLE: i32 = 0x20;
}

/// `Surface::Ends`, as a value that may combine one left and one right shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ends(pub i32);

/// `Surface::GradientOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradientOptions {
    LeftToRight = 0,
    TopToBottom = 1,
}

/// A place to draw, mirroring the pure virtual `Surface` of Platform.h method for method.
/// A platform finds its own surface type again through `Any`.
pub trait Surface: Any {
    /// For measuring text.
    fn init(&mut self, wid: WindowId);
    /// For drawing.
    fn init_drawing(&mut self, sid: SurfaceId, wid: WindowId);
    fn allocate_pix_map(&mut self, width: i32, height: i32) -> Box<dyn Surface>;

    fn set_mode(&mut self, mode: SurfaceMode);

    fn release(&mut self);
    fn supports_feature(&mut self, feature: Supports) -> i32;
    fn initialised(&mut self) -> bool;
    fn log_pixels_y(&mut self) -> i32;
    fn pixel_divisions(&mut self) -> i32;
    fn device_height_font(&mut self, points: i32) -> i32;
    fn line_draw(&mut self, start: Point, end: Point, stroke: Stroke);
    fn poly_line(&mut self, pts: &[Point], stroke: Stroke);
    fn polygon(&mut self, pts: &[Point], fill_stroke: FillStroke);
    fn rectangle_draw(&mut self, rc: PRectangle, fill_stroke: FillStroke);
    fn rectangle_frame(&mut self, rc: PRectangle, stroke: Stroke);
    fn fill_rectangle(&mut self, rc: PRectangle, fill: Fill);
    fn fill_rectangle_aligned(&mut self, rc: PRectangle, fill: Fill);
    fn fill_rectangle_pattern(&mut self, rc: PRectangle, surface_pattern: &mut dyn Surface);
    fn rounded_rectangle(&mut self, rc: PRectangle, fill_stroke: FillStroke);
    fn alpha_rectangle(&mut self, rc: PRectangle, corner_size: XYPosition, fill_stroke: FillStroke);
    fn gradient_rectangle(&mut self, rc: PRectangle, stops: &[ColourStop], options: GradientOptions);
    /// `pixels_image` holds `width * height` RGBA pixels.
    fn draw_rgba_image(&mut self, rc: PRectangle, width: i32, height: i32, pixels_image: &[u8]);
    fn ellipse(&mut self, rc: PRectangle, fill_stroke: FillStroke);
    fn stadium(&mut self, rc: PRectangle, fill_stroke: FillStroke, ends: Ends);
    fn copy(&mut self, rc: PRectangle, from: Point, surface_source: &mut dyn Surface);

    fn layout(&mut self, screen_line: &dyn IScreenLine) -> Option<Box<dyn IScreenLineLayout>>;

    fn draw_text_no_clip(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA);
    fn draw_text_clipped(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA);
    fn draw_text_transparent(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA);
    /// Writes one position for each byte of `text`.
    fn measure_widths(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]);
    fn width_text(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition;

    fn draw_text_no_clip_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA);
    fn draw_text_clipped_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA);
    fn draw_text_transparent_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA);
    /// Writes one position for each byte of `text`.
    fn measure_widths_utf8(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]);
    fn width_text_utf8(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition;

    fn ascent(&mut self, font: Option<&dyn Font>) -> XYPosition;
    fn descent(&mut self, font: Option<&dyn Font>) -> XYPosition;
    fn internal_leading(&mut self, font: Option<&dyn Font>) -> XYPosition;
    fn height(&mut self, font: Option<&dyn Font>) -> XYPosition;
    fn average_char_width(&mut self, font: Option<&dyn Font>) -> XYPosition;

    fn set_clip(&mut self, rc: PRectangle);
    fn pop_clip(&mut self);
    fn flush_cached_state(&mut self);
    fn flush_drawing(&mut self);

    /// Measuring that several threads may share. A platform that answers
    /// `Supports::ThreadSafeMeasureWidths` provides it; the original's threads share the
    /// surface itself. Without it lines are laid out on the calling thread.
    fn thread_safe_measure(&self) -> Option<&dyn ThreadSafeMeasure> {
        None
    }
}

/// The part of a surface that layout threads use at the same time.
pub trait ThreadSafeMeasure: Sync {
    /// `Surface::measure_widths` from any thread.
    fn measure_widths_shared(&self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]);
    /// `Surface::measure_widths_utf8` from any thread.
    fn measure_widths_utf8_shared(&self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]);
}

/// The static platform functions of the original (`Platform::Chrome` and its
/// neighbours, `Font::Allocate`).
pub trait Platform: Send + Sync {
    fn chrome(&self) -> ColourRGBA;
    fn chrome_highlight(&self) -> ColourRGBA;
    /// The default font face name, without a terminating NUL.
    fn default_font(&self) -> Vec<u8>;
    fn default_font_size(&self) -> i32;
    fn double_click_time(&self) -> u32;
    fn allocate_font(&self, fp: &FontParameters<'_>) -> Arc<dyn Font>;
}

/// A font that only remembers how it was asked for, used until a platform is installed.
#[derive(Debug, Clone, PartialEq)]
pub struct DefaultFont {
    pub face_name: Vec<u8>,
    pub size: XYPosition,
    pub weight: FontWeight,
    pub italic: bool,
}

impl Font for DefaultFont {}

/// The answers of the Win32 platform layer when it cannot ask the system:
/// Verdana 8 point and the classic button face colours.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultPlatform;

impl Platform for DefaultPlatform {
    fn chrome(&self) -> ColourRGBA {
        ColourRGBA::rgb(0xF0, 0xF0, 0xF0)
    }
    fn chrome_highlight(&self) -> ColourRGBA {
        ColourRGBA::rgb(0xFF, 0xFF, 0xFF)
    }
    fn default_font(&self) -> Vec<u8> {
        b"Verdana".to_vec()
    }
    fn default_font_size(&self) -> i32 {
        8
    }
    fn double_click_time(&self) -> u32 {
        500
    }
    fn allocate_font(&self, fp: &FontParameters<'_>) -> Arc<dyn Font> {
        Arc::new(DefaultFont { face_name: fp.face_name.to_vec(), size: fp.size, weight: fp.weight, italic: fp.italic })
    }
}

static PLATFORM: RwLock<Option<Arc<dyn Platform>>> = RwLock::new(None);

/// Install the platform answering the static platform functions.
pub fn set_platform(platform: Arc<dyn Platform>) {
    *PLATFORM.write().unwrap_or_else(PoisonError::into_inner) = Some(platform);
}

/// The installed platform, or `DefaultPlatform`.
pub fn platform() -> Arc<dyn Platform> {
    PLATFORM.read().unwrap_or_else(PoisonError::into_inner).clone().unwrap_or_else(|| Arc::new(DefaultPlatform))
}
