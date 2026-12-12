//! Differential tests of the Rust port of Scintilla's view layer (`src/sci`: geometry,
//! surface, style, indicator, line_marker, xpm, view_style, position_cache) against the
//! originals compiled unchanged (`tests/native_sci_view_oracle.cxx`). Seeded random
//! scripts of integers, reals and text drive both sides; each side draws on the same
//! recording surface with synthetic font metrics and returns a log of doubles. The logs
//! (every surface call with its arguments, every result and state snapshot) and the
//! fonts allocated must agree bit for bit.
//!
//! Scintilla is Copyright 1998-2024 by Neil Hodgson <neilh@scintilla.org>; its
//! License.txt describes the conditions under which it may be distributed.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::sci::document::{Document, ForwardRange, Range};
use crate::sci::geometry::{
    clamp, intersection, intersection_rectangle, pixel_align, pixel_align_ceil, pixel_align_floor, pixel_align_outside, pixel_align_point,
    pixel_align_rectangle, side, ColourRGBA, ColourStop, Edge, Fill, FillStroke, Interval, PRectangle, Point, Stroke, XYPosition,
};
use crate::sci::indicator::{Indicator, IndicatorState};
use crate::sci::line_marker::{FoldPart, LineMarker};
use crate::sci::position_cache::{
    control_character_string, create_position_cache, hexits, BreakFinder, BreakFor, LineLayout, LineLayoutCache, PointEnd,
    Scope, ScreenLine, SignificantLines, SingleByteWidths, SpecialRepresentations, TabStopProvider, ValidLevel,
};
use crate::sci::scintilla_types::{
    Alpha, CaretStyle, CharacterSet, Element, FontQuality, FontStretch, FontWeight, IndicFlag, IndicatorStyle, Layer, LineCache, MarginType, MarkerSymbol,
    RepresentationAppearance, Supports, TabDrawMode, Technology, WhiteSpace, Wrap, WrapIndentMode, WrapVisualFlag, WrapVisualLocation,
};
use crate::sci::style::{CaseForce, Style};
use crate::sci::selection::{Selection, SelectionPosition, SelectionRange};
use crate::sci::surface::{set_platform, Ends, Font, FontParameters, GradientOptions, IScreenLine, IScreenLineLayout, Platform, Surface, SurfaceId, SurfaceMode, ThreadSafeMeasure, WindowId};
use crate::sci::view_style::{CaretShape, ColourOptional, MarginStyle, ViewStyle};
use crate::sci::xpm::{RgbaImage, RgbaImageSet, Xpm};
use crate::sci::{Line, Position};

unsafe extern "C" {
    fn notex_view_oracle_run(kind: i32, ints: *const i64, n_ints: usize, reals: *const f64, n_reals: usize, text: *const u8, n_text: usize) -> i32;
    fn notex_view_oracle_log(which: i32, length: *mut usize) -> *const f64;
}

/// The completion list and the call tip, which draw on this file's recording surface.
#[path = "sci_popup_oracle_reference.rs"]
mod sci_popup_oracle_reference;

/// Deterministic generator (SplitMix64) so failures reproduce from the seed.
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }

    pub(super) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub(super) fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }

    pub(super) fn range(&mut self, low: i64, high: i64) -> i64 {
        if high <= low { low } else { low + self.below((high - low + 1) as usize) as i64 }
    }

    pub(super) fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    /// A real with a few fractional bits, in `low..=high`.
    pub(super) fn real(&mut self, low: f64, high: f64) -> f64 {
        let steps = ((high - low) * 4.0) as i64;
        low + self.range(0, steps) as f64 / 4.0
    }

    pub(super) fn fine(&mut self, low: f64, high: f64) -> f64 {
        low + (self.next() >> 11) as f64 / (1u64 << 53) as f64 * (high - low)
    }

    pub(super) fn colour(&mut self) -> i64 {
        i64::from(self.next() as u32 as i32)
    }
}

/// The inputs of one run: read in order by both sides.
#[derive(Default, Clone)]
pub(super) struct Script {
    pub(super) ints: Vec<i64>,
    pub(super) reals: Vec<f64>,
    pub(super) text: Vec<u8>,
}

impl Script {
    pub(super) fn i(&mut self, v: i64) -> &mut Self {
        self.ints.push(v);
        self
    }
    pub(super) fn r(&mut self, v: f64) -> &mut Self {
        self.reals.push(v);
        self
    }
    pub(super) fn t(&mut self, bytes: &[u8]) -> &mut Self {
        self.ints.push(bytes.len() as i64);
        self.text.extend_from_slice(bytes);
        self
    }
    pub(super) fn rect(&mut self, rc: PRectangle) -> &mut Self {
        self.r(rc.left).r(rc.top).r(rc.right).r(rc.bottom)
    }
}

pub(super) struct Reader<'a> {
    s: &'a Script,
    pub(super) i: usize,
    pub(super) r: usize,
    pub(super) t: usize,
}

impl<'a> Reader<'a> {
    pub(super) fn new(s: &'a Script) -> Self {
        Self { s, i: 0, r: 0, t: 0 }
    }
    pub(super) fn i(&mut self) -> i64 {
        let v = self.s.ints.get(self.i).copied().unwrap_or(0);
        self.i += 1;
        v
    }
    pub(super) fn int(&mut self) -> i32 {
        self.i() as i32
    }
    pub(super) fn b(&mut self) -> bool {
        self.i() != 0
    }
    pub(super) fn r(&mut self) -> f64 {
        let v = self.s.reals.get(self.r).copied().unwrap_or(0.0);
        self.r += 1;
        v
    }
    pub(super) fn rect(&mut self) -> PRectangle {
        let (l, t, r, b) = (self.r(), self.r(), self.r(), self.r());
        PRectangle::new(l, t, r, b)
    }
    pub(super) fn colour(&mut self) -> ColourRGBA {
        ColourRGBA::new(self.i() as i32)
    }
    pub(super) fn t(&mut self) -> &'a [u8] {
        let length = self.i() as usize;
        let start = self.t.min(self.s.text.len());
        let end = (start + length).min(self.s.text.len());
        self.t = end;
        &self.s.text[start..end]
    }
}

// Shared state of the Rust side, as the harness keeps it in globals.
thread_local! {
    pub(super) static LOG: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
    pub(super) static ALLOCATIONS: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
    pub(super) static PIXEL_DIVISIONS: Cell<i32> = const { Cell::new(1) };
    /// How the surface answers; the edit view oracle changes it.
    pub(super) static PLATFORM: Cell<SurfacePlatform> = const { Cell::new(SurfacePlatform { features: u32::MAX, quiet_measuring: false, quiet_fonts: false, screen_line_layout: None }) };
}

pub(super) type ScreenLineLayoutFn = fn(&dyn IScreenLine) -> Box<dyn IScreenLineLayout>;

#[derive(Clone, Copy)]
pub(super) struct SurfacePlatform {
    /// A bit for each supported feature.
    pub(super) features: u32,
    /// Leave measuring out of the log and allow it from several threads.
    pub(super) quiet_measuring: bool,
    /// Leave the questions about fonts out of the log: the original asks them in an
    /// order that depends on addresses when the fonts have several names.
    pub(super) quiet_fonts: bool,
    pub(super) screen_line_layout: Option<ScreenLineLayoutFn>,
}

/// The default font name and size the test platform reports; the oracle's start out
/// as "Verdana" and 8 too.
static DEFAULT_FONT: Mutex<(Vec<u8>, i32)> = Mutex::new((Vec::new(), 8));

pub(super) fn l(v: f64) {
    LOG.with(|log| log.borrow_mut().push(v));
}
pub(super) fn li(v: i64) {
    l(v as f64);
}
pub(super) fn lb(v: bool) {
    li(i64::from(v));
}
pub(super) fn lrect(rc: PRectangle) {
    l(rc.left);
    l(rc.top);
    l(rc.right);
    l(rc.bottom);
}
pub(super) fn lcolour(c: ColourRGBA) {
    l(f64::from(c.as_integer() as u32));
}
pub(super) fn ltext(t: &[u8]) {
    li(t.len() as i64);
    for &c in t {
        li(i64::from(c));
    }
}
fn lfill_stroke(fs: FillStroke) {
    lcolour(fs.fill.colour);
    lcolour(fs.stroke.colour);
    l(fs.stroke.width);
}
pub(super) fn log_len() -> usize {
    LOG.with(|log| log.borrow().len())
}
pub(super) fn log_truncate(length: usize) {
    LOG.with(|log| log.borrow_mut().truncate(length));
}

fn fnv(data: &[u8], mut hash: u32) -> u32 {
    for &b in data {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}
const FNV_START: u32 = 2_166_136_261;

struct RecordingFont {
    face: Vec<u8>,
    size: f64,
    weight: i32,
    italic: bool,
    stretch: i32,
    id: u32,
}

impl Font for RecordingFont {}

impl RecordingFont {
    fn new(fp: &FontParameters<'_>) -> Self {
        let mut h = fnv(fp.face_name, FNV_START);
        h = fnv(&[0], h);
        h = fnv(&fp.size.to_le_bytes(), h);
        h = fnv(&fp.weight.0.to_le_bytes(), h);
        h = fnv(&[u8::from(fp.italic)], h);
        h = fnv(&fp.extra_font_flag.0.to_le_bytes(), h);
        h = fnv(&fp.technology.0.to_le_bytes(), h);
        h = fnv(&fp.character_set.0.to_le_bytes(), h);
        h = fnv(fp.locale_name, h);
        h = fnv(&[0], h);
        h = fnv(&fp.stretch.0.to_le_bytes(), h);
        Self { face: fp.face_name.to_vec(), size: fp.size, weight: fp.weight.0, italic: fp.italic, stretch: fp.stretch.0, id: h }
    }
}

fn recording(font: Option<&dyn Font>) -> Option<&RecordingFont> {
    font.and_then(|font| (font as &dyn Any).downcast_ref::<RecordingFont>())
}

pub(super) fn font_id(font: Option<&dyn Font>) -> f64 {
    recording(font).map_or(0.0, |font| f64::from(font.id))
}

pub(super) struct Metrics {
    size: f64,
    weight: i32,
    italic: bool,
    stretch: i32,
    mono: bool,
}

pub(super) fn metrics_of(font: Option<&dyn Font>) -> Metrics {
    match recording(font) {
        Some(rf) => Metrics { size: rf.size, weight: rf.weight, italic: rf.italic, stretch: rf.stretch, mono: rf.face.starts_with(b"Mono") },
        None => Metrics { size: 10.0, weight: 400, italic: false, stretch: 5, mono: false },
    }
}

pub(super) fn byte_width(m: &Metrics, b: u8) -> f64 {
    if m.mono {
        return m.size * 0.625;
    }
    let f = match b {
        b' ' => 0.3125,
        b'\t' => 0.5,
        b'0'..=b'9' => 0.5625,
        b'A'..=b'Z' => 0.6875,
        b'a'..=b'z' => 0.5,
        0..0x20 => 0.25,
        0x80.. => 0.4375 + f64::from(b & 7) * 0.0625,
        _ => 0.375,
    };
    m.size * f + if m.italic { 0.125 } else { 0.0 }
}

fn ascent_of(m: &Metrics) -> f64 {
    m.size * 0.8 + f64::from(m.weight - 400) / 1000.0
}
fn descent_of(m: &Metrics) -> f64 {
    m.size * 0.25 + if m.italic { 0.5 } else { 0.0 }
}

/// Logs a question about a font.
fn asked(op: f64, font: Option<&dyn Font>) {
    if !PLATFORM.get().quiet_fonts {
        l(op);
        l(font_id(font));
    }
}

pub(super) struct RecordingSurface;

impl RecordingSurface {
    fn draw_text_common(op: f64, rc: PRectangle, font: Option<&dyn Font>, ybase: f64, text: &[u8], fore: ColourRGBA) {
        l(op);
        lrect(rc);
        l(font_id(font));
        l(ybase);
        ltext(text);
        lcolour(fore);
    }
    fn measure(op: f64, font: Option<&dyn Font>, text: &[u8], positions: &mut [f64]) {
        if !PLATFORM.get().quiet_measuring {
            l(op);
            l(font_id(font));
            ltext(text);
        }
        Self::measure_quietly(font, text, positions);
    }
    fn measure_quietly(font: Option<&dyn Font>, text: &[u8], positions: &mut [f64]) {
        let m = metrics_of(font);
        let mut x = 0.0;
        for (position, &b) in positions.iter_mut().zip(text) {
            x += byte_width(&m, b);
            *position = x;
        }
    }
    fn width(op: f64, font: Option<&dyn Font>, text: &[u8]) -> f64 {
        if !PLATFORM.get().quiet_fonts {
            asked(op, font);
            ltext(text);
        }
        let m = metrics_of(font);
        let mut x = 0.0;
        for &b in text {
            x += byte_width(&m, b);
        }
        x
    }
}

impl Surface for RecordingSurface {
    fn init(&mut self, _wid: WindowId) {
        l(100.0);
    }
    fn init_drawing(&mut self, _sid: SurfaceId, _wid: WindowId) {
        l(101.0);
    }
    fn allocate_pix_map(&mut self, width: i32, height: i32) -> Box<dyn Surface> {
        l(102.0);
        li(i64::from(width));
        li(i64::from(height));
        Box::new(RecordingSurface)
    }
    fn set_mode(&mut self, mode: SurfaceMode) {
        l(103.0);
        li(i64::from(mode.code_page));
        lb(mode.bidi_r2l);
    }
    fn release(&mut self) {
        l(104.0);
    }
    fn supports_feature(&mut self, feature: Supports) -> i32 {
        if !PLATFORM.get().quiet_measuring {
            l(105.0);
            li(i64::from(feature.0));
        }
        ((PLATFORM.get().features >> feature.0) & 1) as i32
    }
    fn initialised(&mut self) -> bool {
        l(106.0);
        true
    }
    fn log_pixels_y(&mut self) -> i32 {
        l(107.0);
        96
    }
    fn pixel_divisions(&mut self) -> i32 {
        l(108.0);
        PIXEL_DIVISIONS.with(Cell::get)
    }
    fn device_height_font(&mut self, points: i32) -> i32 {
        if !PLATFORM.get().quiet_fonts {
            l(109.0);
            li(i64::from(points));
        }
        points * 4 / 3
    }
    fn line_draw(&mut self, start: Point, end: Point, stroke: Stroke) {
        l(1.0);
        l(start.x);
        l(start.y);
        l(end.x);
        l(end.y);
        lcolour(stroke.colour);
        l(stroke.width);
    }
    fn poly_line(&mut self, pts: &[Point], stroke: Stroke) {
        l(2.0);
        li(pts.len() as i64);
        for pt in pts {
            l(pt.x);
            l(pt.y);
        }
        lcolour(stroke.colour);
        l(stroke.width);
    }
    fn polygon(&mut self, pts: &[Point], fill_stroke: FillStroke) {
        l(3.0);
        li(pts.len() as i64);
        for pt in pts {
            l(pt.x);
            l(pt.y);
        }
        lfill_stroke(fill_stroke);
    }
    fn rectangle_draw(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        l(4.0);
        lrect(rc);
        lfill_stroke(fill_stroke);
    }
    fn rectangle_frame(&mut self, rc: PRectangle, stroke: Stroke) {
        l(5.0);
        lrect(rc);
        lcolour(stroke.colour);
        l(stroke.width);
    }
    fn fill_rectangle(&mut self, rc: PRectangle, fill: Fill) {
        l(6.0);
        lrect(rc);
        lcolour(fill.colour);
    }
    fn fill_rectangle_aligned(&mut self, rc: PRectangle, fill: Fill) {
        l(7.0);
        lrect(rc);
        lcolour(fill.colour);
    }
    fn fill_rectangle_pattern(&mut self, rc: PRectangle, _surface_pattern: &mut dyn Surface) {
        l(8.0);
        lrect(rc);
    }
    fn rounded_rectangle(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        l(9.0);
        lrect(rc);
        lfill_stroke(fill_stroke);
    }
    fn alpha_rectangle(&mut self, rc: PRectangle, corner_size: XYPosition, fill_stroke: FillStroke) {
        l(10.0);
        lrect(rc);
        l(corner_size);
        lfill_stroke(fill_stroke);
    }
    fn gradient_rectangle(&mut self, rc: PRectangle, stops: &[ColourStop], options: GradientOptions) {
        l(11.0);
        lrect(rc);
        li(stops.len() as i64);
        for stop in stops {
            l(stop.position);
            lcolour(stop.colour);
        }
        li(options as i64);
    }
    fn draw_rgba_image(&mut self, rc: PRectangle, width: i32, height: i32, pixels_image: &[u8]) {
        l(12.0);
        lrect(rc);
        li(i64::from(width));
        li(i64::from(height));
        let count = if width > 0 && height > 0 { width as usize * height as usize * 4 } else { 0 };
        assert!(pixels_image.len() >= count, "image of {width}x{height} with {} bytes", pixels_image.len());
        li(i64::from(fnv(&pixels_image[..count], FNV_START)));
    }
    fn ellipse(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        l(13.0);
        lrect(rc);
        lfill_stroke(fill_stroke);
    }
    fn stadium(&mut self, rc: PRectangle, fill_stroke: FillStroke, ends: Ends) {
        l(14.0);
        lrect(rc);
        lfill_stroke(fill_stroke);
        li(i64::from(ends.0));
    }
    fn copy(&mut self, rc: PRectangle, from: Point, _surface_source: &mut dyn Surface) {
        l(15.0);
        lrect(rc);
        l(from.x);
        l(from.y);
    }
    fn layout(&mut self, screen_line: &dyn IScreenLine) -> Option<Box<dyn IScreenLineLayout>> {
        l(16.0);
        PLATFORM.get().screen_line_layout.map(|layout| layout(screen_line))
    }
    fn thread_safe_measure(&self) -> Option<&dyn ThreadSafeMeasure> {
        if PLATFORM.get().quiet_measuring { Some(self) } else { None }
    }
    fn draw_text_no_clip(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        Self::draw_text_common(20.0, rc, font, ybase, text, fore);
        lcolour(back);
    }
    fn draw_text_clipped(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        Self::draw_text_common(21.0, rc, font, ybase, text, fore);
        lcolour(back);
    }
    fn draw_text_transparent(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        Self::draw_text_common(22.0, rc, font, ybase, text, fore);
    }
    fn measure_widths(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        Self::measure(23.0, font, text, positions);
    }
    fn width_text(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        Self::width(24.0, font, text)
    }
    fn draw_text_no_clip_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        Self::draw_text_common(25.0, rc, font, ybase, text, fore);
        lcolour(back);
    }
    fn draw_text_clipped_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        Self::draw_text_common(26.0, rc, font, ybase, text, fore);
        lcolour(back);
    }
    fn draw_text_transparent_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        Self::draw_text_common(27.0, rc, font, ybase, text, fore);
    }
    fn measure_widths_utf8(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        // Whether a font is monospaced, a question about a font
        if PLATFORM.get().quiet_fonts && text.starts_with(b"Ayfi !") {
            Self::measure_quietly(font, text, positions);
        } else {
            Self::measure(28.0, font, text, positions);
        }
    }
    fn width_text_utf8(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        Self::width(29.0, font, text)
    }
    fn ascent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        asked(30.0, font);
        ascent_of(&metrics_of(font))
    }
    fn descent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        asked(31.0, font);
        descent_of(&metrics_of(font))
    }
    fn internal_leading(&mut self, font: Option<&dyn Font>) -> XYPosition {
        asked(32.0, font);
        metrics_of(font).size * 0.1
    }
    fn height(&mut self, font: Option<&dyn Font>) -> XYPosition {
        asked(33.0, font);
        let m = metrics_of(font);
        ascent_of(&m) + descent_of(&m)
    }
    fn average_char_width(&mut self, font: Option<&dyn Font>) -> XYPosition {
        asked(34.0, font);
        let m = metrics_of(font);
        m.size * 0.55 + f64::from(m.stretch) * 0.1
    }
    fn set_clip(&mut self, rc: PRectangle) {
        l(35.0);
        lrect(rc);
    }
    fn pop_clip(&mut self) {
        l(36.0);
    }
    fn flush_cached_state(&mut self) {
        l(37.0);
    }
    fn flush_drawing(&mut self) {
        l(38.0);
    }
}

impl ThreadSafeMeasure for RecordingSurface {
    fn measure_widths_shared(&self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        Self::measure_quietly(font, text, positions);
    }
    fn measure_widths_utf8_shared(&self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        Self::measure_quietly(font, text, positions);
    }
}

pub(super) struct TestPlatform;

impl Platform for TestPlatform {
    fn chrome(&self) -> ColourRGBA {
        ColourRGBA::rgb(0xF0, 0xF0, 0xF0)
    }
    fn chrome_highlight(&self) -> ColourRGBA {
        ColourRGBA::rgb(0xFF, 0xFF, 0xFF)
    }
    fn default_font(&self) -> Vec<u8> {
        DEFAULT_FONT.lock().unwrap().0.clone()
    }
    fn default_font_size(&self) -> i32 {
        DEFAULT_FONT.lock().unwrap().1
    }
    fn double_click_time(&self) -> u32 {
        500
    }
    fn allocate_font(&self, fp: &FontParameters<'_>) -> Arc<dyn Font> {
        let font = RecordingFont::new(fp);
        ALLOCATIONS.with(|allocations| allocations.borrow_mut().push(f64::from(font.id)));
        Arc::new(font)
    }
}

pub(super) fn set_default_font(name: &[u8], size: i32) {
    *DEFAULT_FONT.lock().unwrap() = (name.to_vec(), size);
}

fn font_from_script(s: &mut Reader<'_>) -> Arc<dyn Font> {
    let face = s.t().to_vec();
    let size = s.r();
    let weight = FontWeight(s.int());
    let italic = s.b();
    let locale = s.t().to_vec();
    let stretch = FontStretch(s.int());
    TestPlatform.allocate_font(&FontParameters {
        face_name: &face,
        size,
        weight,
        italic,
        extra_font_flag: FontQuality::QualityDefault,
        technology: Technology::Default,
        character_set: CharacterSet::Default,
        locale_name: &locale,
        stretch,
    })
}

#[derive(Debug)]
pub(super) struct Outcome {
    pub(super) status: i32,
    pub(super) log: Vec<f64>,
    pub(super) allocations: Vec<f64>,
}

fn oracle(kind: i32, s: &Script) -> Outcome {
    let status = unsafe { notex_view_oracle_run(kind, s.ints.as_ptr(), s.ints.len(), s.reals.as_ptr(), s.reals.len(), s.text.as_ptr(), s.text.len()) };
    oracle_outcome(status)
}

/// What the last run of the oracle left.
pub(super) fn oracle_outcome(status: i32) -> Outcome {
    let read = |which| {
        let mut length = 0;
        let data = unsafe { notex_view_oracle_log(which, &mut length) };
        if length == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(data, length) }.to_vec() }
    };
    Outcome { status, log: read(0), allocations: read(1) }
}

fn port(kind: i32, s: &Script) -> Outcome {
    set_platform(Arc::new(TestPlatform));
    LOG.with(|log| log.borrow_mut().clear());
    ALLOCATIONS.with(|allocations| allocations.borrow_mut().clear());
    let mut r = Reader::new(s);
    let status = match kind {
        1 => run_geometry(&mut r),
        2 => run_indicator(&mut r),
        3 => run_marker(&mut r),
        4 => run_xpm(&mut r),
        5 => run_view_style(&mut r),
        6 => run_layout(&mut r),
        7 => run_position_cache(&mut r),
        8 => run_line_layout_cache(&mut r),
        9 => run_representations(&mut r),
        _ => 0,
    };
    let mut allocations = ALLOCATIONS.with(|allocations| allocations.borrow().clone());
    allocations.sort_by(f64::total_cmp);
    Outcome { status, log: LOG.with(|log| log.borrow().clone()), allocations }
}

/// Runs a script on both sides and compares; returns the size of the log.
fn compare(kind: i32, s: &Script, what: &str) -> usize {
    compare_outcomes(&oracle(kind, s), &port(kind, s), what)
}

pub(super) fn compare_outcomes(expected: &Outcome, actual: &Outcome, what: &str) -> usize {
    assert_eq!(expected.status, actual.status, "{what}: status");
    if let Some(index) = (0..expected.log.len().max(actual.log.len())).find(|&i| expected.log.get(i).map(|v| v.to_bits()) != actual.log.get(i).map(|v| v.to_bits())) {
        let from = index.saturating_sub(12);
        panic!(
            "{what}: logs differ at {index} (lengths {} and {})\n original: {:?}\n port:     {:?}",
            expected.log.len(),
            actual.log.len(),
            &expected.log[from.min(expected.log.len())..(index + 12).min(expected.log.len())],
            &actual.log[from.min(actual.log.len())..(index + 12).min(actual.log.len())]
        );
    }
    assert_eq!(expected.allocations, actual.allocations, "{what}: fonts allocated");
    expected.log.len()
}

// ---------------------------------------------------------------- 1: geometry

fn run_geometry(s: &mut Reader<'_>) -> i32 {
    let count = s.int();
    for _ in 0..count {
        match s.int() {
            0 => {
                let rc = s.rect();
                let edge = match s.int() {
                    0 => Edge::Left,
                    1 => Edge::Top,
                    2 => Edge::Bottom,
                    _ => Edge::Right,
                };
                let position = s.r();
                lrect(clamp(rc, edge, position));
                lrect(side(rc, edge, position));
            }
            1 => {
                let a = Interval::new(s.r(), s.r());
                let b = Interval::new(s.r(), s.r());
                let r = intersection(a, b);
                l(r.left);
                l(r.right);
                let rc = s.rect();
                lrect(intersection_rectangle(rc, b));
                lb(a.intersects(b));
                lb(a.empty());
                l(a.width());
                lb(rc.intersects_interval(b));
                lb(rc.empty());
                lb(rc.contains(Point::new(a.left, a.right)));
                lb(rc.contains_whole_pixel(Point::new(a.left, a.right)));
            }
            2 => {
                let xy = s.r();
                let divisions = s.int();
                l(pixel_align(xy, divisions));
                l(pixel_align_floor(xy, divisions));
                l(pixel_align_ceil(xy, divisions));
                let rc = s.rect();
                lrect(pixel_align_rectangle(rc, divisions));
                lrect(pixel_align_outside(rc, divisions));
                let pt = pixel_align_point(Point::new(xy, rc.top), divisions);
                l(pt.x);
                l(pt.y);
            }
            3 => {
                let a = s.colour();
                let b = s.colour();
                let proportion = s.r();
                lcolour(a.mixed_with(b));
                lcolour(a.mixed_with_proportion(b, proportion));
                lcolour(a.opaque());
                lcolour(a.without_alpha());
                lb(a.is_opaque());
                l(f64::from(a.get_red_component()));
                l(f64::from(a.get_green_component()));
                l(f64::from(a.get_blue_component()));
                l(f64::from(a.get_alpha_component()));
                let alpha = s.i() as u32;
                lcolour(ColourRGBA::with_alpha(a, alpha));
                lcolour(ColourRGBA::from_ip_rgb(s.i() as isize));
                lcolour(ColourRGBA::grey(alpha, s.i() as u32));
            }
            _ => {}
        }
    }
    0
}

fn edge_real(rng: &mut Rng) -> f64 {
    match rng.below(6) {
        0 => rng.real(-50.0, 50.0),
        1 => rng.fine(-100.0, 100.0),
        2 => f64::from(rng.range(-3, 3) as i32) + 0.5,
        3 => rng.real(-1.0, 1.0),
        4 => rng.fine(-1e6, 1e6),
        _ => rng.real(0.0, 20.0),
    }
}

fn random_rect(rng: &mut Rng) -> PRectangle {
    PRectangle::new(edge_real(rng), edge_real(rng), edge_real(rng), edge_real(rng))
}

#[test]
fn geometry_matches_original() {
    let mut steps = 0;
    for seed in 0..60u64 {
        let mut rng = Rng::new(seed);
        let mut s = Script::default();
        let count = 200;
        s.i(count);
        for _ in 0..count {
            let op = rng.range(0, 3);
            s.i(op);
            match op {
                0 => {
                    // Clamp uses std::clamp, whose result for reversed bounds differs
                    // between standard libraries, so the rectangle is in order.
                    let rc = random_rect(&mut rng);
                    let ordered = PRectangle::new(rc.left.min(rc.right), rc.top.min(rc.bottom), rc.left.max(rc.right), rc.top.max(rc.bottom));
                    s.rect(ordered).i(rng.range(0, 3)).r(edge_real(&mut rng));
                }
                1 => {
                    for _ in 0..4 {
                        s.r(edge_real(&mut rng));
                    }
                    s.rect(random_rect(&mut rng));
                }
                2 => {
                    s.r(edge_real(&mut rng)).i(rng.range(1, 4)).rect(random_rect(&mut rng));
                }
                _ => {
                    s.i(rng.colour()).i(rng.colour()).r(rng.fine(-0.5, 1.5));
                    s.i(rng.range(0, 300)).i(rng.next() as i64).i(rng.range(0, 300));
                }
            }
        }
        steps += count;
        compare(1, &s, &format!("geometry seed {seed}"));
    }
    eprintln!("geometry: {steps} steps");
}

// ---------------------------------------------------------------- 2: indicators

fn run_indicator(s: &mut Reader<'_>) -> i32 {
    let mut surface = RecordingSurface;
    let style = IndicatorStyle(s.int());
    let fore = s.colour();
    let under = s.b();
    let fill_alpha = s.int();
    let outline_alpha = s.int();
    let mut indicator = Indicator::new(style, fore, under, fill_alpha, outline_alpha);
    indicator.sac_hover.style = IndicatorStyle(s.int());
    indicator.sac_hover.fore = s.colour();
    indicator.attributes = IndicFlag(s.int());
    indicator.stroke_width = s.r();
    let rc = s.rect();
    let rc_line = s.rect();
    let rc_character = s.rect();
    let state = if s.b() { IndicatorState::Hover } else { IndicatorState::Normal };
    let value = s.int();
    lb(indicator.is_dynamic());
    lb(indicator.overrides_text_fore());
    indicator.draw(&mut surface, rc, rc_line, rc_character, state, value);
    0
}

/// Rectangles that are not reversed, so the original neither throws nor loops forever.
fn ordered_rect(rng: &mut Rng, max_width: f64) -> PRectangle {
    let left = rng.real(-20.0, 300.0);
    let top = rng.real(-20.0, 300.0);
    let width = if rng.chance(10) { 0.0 } else { rng.fine(0.0, max_width) };
    let height = rng.real(0.0, 40.0);
    PRectangle::new(left, top, left + width, top + height)
}

#[test]
fn indicators_match_original() {
    let mut steps = 0;
    let mut values = 0;
    for seed in 0..4000u64 {
        let mut rng = Rng::new(seed);
        let style = rng.range(0, 24);
        let hover_style = if rng.chance(70) { style } else { rng.range(0, 24) };
        let stroke = rng.range(50, 1000) as f64 / 100.0;
        let pixel_divisions = rng.range(1, 2) as i32;
        let (rc, rc_line, rc_character) = loop {
            let max_width = if rng.chance(20) { 2500.0 } else { 120.0 };
            let rc = ordered_rect(&mut rng, max_width);
            let mut rc_line = ordered_rect(&mut rng, 10.0);
            rc_line.left = rc.left;
            rc_line.right = rc.right;
            if rng.chance(30) {
                rc_line.top = rc.top - 3.0;
                rc_line.bottom = rc.bottom + 2.0;
            }
            let rc_character = if rng.chance(15) { PRectangle::new(5.0, 0.0, 5.05, 4.0) } else { ordered_rect(&mut rng, 30.0) };
            // DotBox loops forever on a box one pixel wide or tall.
            let mut rc_box = pixel_align_outside(rc_line, pixel_divisions);
            let rc_aligned = pixel_align_outside(rc, pixel_divisions);
            rc_box.left = rc_aligned.left;
            rc_box.right = rc_aligned.right;
            rc_box.top += 1.0;
            let width = (rc_box.width() as i32).min(4000);
            let height = rc_box.height() as i32;
            if width != 1 && height != 1 && width >= 0 && height >= 0 {
                break (rc, rc_line, rc_character);
            }
        };
        let mut s = Script::default();
        s.i(style).i(rng.colour()).i(rng.range(0, 1)).i(rng.range(0, 256)).i(rng.range(0, 256));
        s.i(hover_style).i(rng.colour()).i(rng.range(0, 1)).r(stroke);
        s.rect(rc).rect(rc_line).rect(rc_character).i(rng.range(0, 1)).i(rng.colour());
        PIXEL_DIVISIONS.with(|cell| cell.set(pixel_divisions));
        set_oracle_pixel_divisions(pixel_divisions);
        values += compare(2, &s, &format!("indicator seed {seed} style {style}"));
        steps += 1;
    }
    PIXEL_DIVISIONS.with(|cell| cell.set(1));
    set_oracle_pixel_divisions(1);
    eprintln!("indicators: {steps} draws, {values} logged values");
}

/// Sets the pixel divisions the oracle's recording surface reports (script kind 0).
fn set_oracle_pixel_divisions(pixel_divisions: i32) {
    let mut s = Script::default();
    s.i(i64::from(pixel_divisions));
    let _ = oracle(0, &s);
}

// ---------------------------------------------------------------- 3: markers

fn run_marker(s: &mut Reader<'_>) -> i32 {
    let mut surface = RecordingSurface;
    let mut marker = LineMarker { mark_type: MarkerSymbol(s.int()), ..LineMarker::default() };
    marker.fore = s.colour();
    marker.back = s.colour();
    marker.back_selected = s.colour();
    marker.stroke_width = s.r();
    marker.alpha = Alpha(s.int());
    marker.layer = Layer(s.int());
    match s.int() {
        1 => {
            let text = s.t();
            if marker.set_xpm_text(text).is_err() {
                return 1;
            }
        }
        2 => {
            let count = s.int();
            let lines: Vec<&[u8]> = (0..count).map(|_| s.t()).collect();
            if marker.set_xpm_lines(&lines).is_err() {
                return 1;
            }
        }
        3 => {
            let width = s.r();
            let height = s.r();
            let scale = s.r() as f32;
            let pixels = s.t();
            marker.set_rgba_image(Point::new(width, height), scale, Some(pixels));
        }
        _ => {}
    }
    if s.b() {
        marker.mark_type = MarkerSymbol(s.int());
    }
    let font = font_from_script(s);
    let rc_whole = s.rect();
    let part = match s.int() {
        1 => FoldPart::Head,
        2 => FoldPart::Body,
        3 => FoldPart::Tail,
        4 => FoldPart::HeadWithTail,
        _ => FoldPart::Undefined,
    };
    let margin_style = MarginType(s.int());
    lcolour(marker.back_with_alpha());
    li(i64::from(marker.mark_type.0));
    let copy = marker.clone();
    copy.draw(&mut surface, rc_whole, Some(&*font), part, margin_style);
    0
}

fn hex2(rng: &mut Rng) -> String {
    format!("{:02X}", rng.below(256))
}

/// A well formed XPM image as its lines.
fn xpm_lines(rng: &mut Rng) -> Vec<Vec<u8>> {
    let width = rng.range(0, 12);
    let height = rng.range(0, 10);
    let n_colours = rng.range(1, 5) as usize;
    let codes: Vec<u8> = {
        let pool = b" .+@#$%&*=-;>,')!~{]^/(_:<[}|1234567890abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ`\xA0\xC1\xFE";
        let mut codes = Vec::new();
        while codes.len() < n_colours {
            let c = pool[rng.below(pool.len())];
            if !codes.contains(&c) {
                codes.push(c);
            }
        }
        codes
    };
    let chars_per_pixel = if rng.chance(5) { 2 } else { 1 };
    let mut lines = vec![format!("{width} {height} {n_colours} {chars_per_pixel}").into_bytes()];
    for &code in &codes {
        let mut line = vec![code];
        if rng.chance(25) {
            line.extend_from_slice(b"\tc None");
        } else {
            line.extend_from_slice(format!(" c #{}{}{}", hex2(rng), hex2(rng), hex2(rng)).as_bytes());
        }
        lines.push(line);
    }
    for y in 0..height {
        let last = y == height - 1;
        let length = if last { rng.range(0, width) } else { rng.range(0, width * 2) };
        let row: Vec<u8> = (0..length).map(|_| codes[rng.below(codes.len())]).collect();
        lines.push(row);
    }
    lines
}

fn xpm_text(rng: &mut Rng, lines: &[Vec<u8>]) -> Vec<u8> {
    let mut text = b"/* XPM */\nstatic char * image[] = {\n".to_vec();
    for (i, line) in lines.iter().enumerate() {
        text.push(b'"');
        text.extend_from_slice(line);
        text.push(b'"');
        if i + 1 < lines.len() {
            text.extend_from_slice(b",\n");
        }
    }
    text.extend_from_slice(b"};\n");
    if rng.chance(10) {
        // Malformed: drop the tail so the strings run short.
        let cut = rng.below(text.len());
        text.truncate(cut.max(9));
    }
    text
}

fn font_script(s: &mut Script, rng: &mut Rng) {
    let faces: [&[u8]; 4] = [b"Verdana", b"Mono Sans", b"Segoe UI", b""];
    s.t(faces[rng.below(faces.len())]).r(rng.real(4.0, 30.0)).i([400, 600, 700, 300][rng.below(4)]).i(rng.range(0, 1)).t(b"en-us").i(rng.range(1, 9));
}

#[test]
fn markers_match_original() {
    let mut steps = 0;
    let mut values = 0;
    let characters = [0x41, 0x2022, 0x7F, 0x10348, 0xE9, 0x110000, 0x1F600];
    for seed in 0..4000u64 {
        let mut rng = Rng::new(seed);
        let mut s = Script::default();
        let mark_type = match rng.below(10) {
            0 => 10000 + characters[rng.below(characters.len())],
            1 => rng.range(34, 60),
            _ => rng.range(0, 33),
        };
        let pixel_divisions = rng.range(1, 2) as i32;
        s.i(mark_type).i(rng.colour()).i(rng.colour()).i(rng.colour()).r(rng.range(25, 600) as f64 / 100.0);
        s.i([0, 255, 256, 128][rng.below(4)]).i(rng.range(0, 2));
        let image = rng.range(0, 3);
        s.i(image);
        match image {
            1 => {
                let lines = xpm_lines(&mut rng);
                let text = xpm_text(&mut rng, &lines);
                s.t(&text);
            }
            2 => {
                let lines = xpm_lines(&mut rng);
                s.i(lines.len() as i64);
                for line in &lines {
                    s.t(line);
                }
            }
            3 => {
                let width = rng.range(0, 9);
                let height = rng.range(0, 9);
                let pixels: Vec<u8> = (0..width * height * 4).map(|_| rng.next() as u8).collect();
                s.r(width as f64 + if rng.chance(20) { 0.75 } else { 0.0 }).r(height as f64).r([1.0, 2.0, 1.5][rng.below(3)]).t(&pixels);
            }
            _ => {}
        }
        let retype = rng.chance(10);
        s.i(i64::from(retype));
        if retype {
            s.i(if rng.chance(50) { 25 } else { 30 });
        }
        font_script(&mut s, &mut rng);
        let left = rng.real(-5.0, 100.0);
        let top = rng.real(-5.0, 100.0);
        s.rect(PRectangle::new(left, top, left + rng.real(0.0, 40.0), top + rng.real(0.0, 40.0)));
        s.i(rng.range(0, 4)).i(rng.range(0, 6));
        PIXEL_DIVISIONS.with(|cell| cell.set(pixel_divisions));
        set_oracle_pixel_divisions(pixel_divisions);
        values += compare(3, &s, &format!("marker seed {seed} type {mark_type}"));
        steps += 1;
    }
    PIXEL_DIVISIONS.with(|cell| cell.set(1));
    set_oracle_pixel_divisions(1);
    eprintln!("markers: {steps} draws, {values} logged values");
}

// ---------------------------------------------------------------- 4: XPM

fn log_xpm(xpm: &Xpm, rc_draw: PRectangle) {
    li(i64::from(xpm.get_width()));
    li(i64::from(xpm.get_height()));
    for y in -1..=xpm.get_height() {
        for x in -1..=xpm.get_width() {
            lcolour(xpm.pixel_at(x, y));
        }
    }
    let mut surface = RecordingSurface;
    let drawn = xpm.clone();
    drawn.draw(&mut surface, rc_draw);
    let image = RgbaImage::from_xpm(xpm);
    li(i64::from(image.get_width()));
    li(i64::from(image.get_height()));
    li(i64::from(image.count_bytes()));
    li(i64::from(fnv(&image.pixels()[..image.count_bytes().max(0) as usize], FNV_START)));
    if image.count_bytes() > 0 {
        let mut bgra = vec![0u8; image.count_bytes() as usize];
        RgbaImage::bgra_from_rgba(&mut bgra, image.pixels(), image.count_bytes() as usize / 4);
        li(i64::from(fnv(&bgra, FNV_START)));
    }
}

fn run_xpm(s: &mut Reader<'_>) -> i32 {
    let rc_draw = s.rect();
    let result = if s.int() == 0 {
        Xpm::from_text(s.t())
    } else {
        let count = s.int();
        let lines: Vec<&[u8]> = (0..count).map(|_| s.t()).collect();
        Xpm::from_lines(&lines)
    };
    match result {
        Ok(xpm) => {
            li(0);
            log_xpm(&xpm, rc_draw);
        }
        Err(_) => li(1),
    }
    let mut set = RgbaImageSet::new();
    li(i64::from(set.get_height()));
    li(i64::from(set.get_width()));
    let images = s.int();
    for _ in 0..images {
        let ident = s.int();
        let width = s.int();
        let height = s.int();
        set.add_image(ident, Box::new(RgbaImage::new(width, height, 1.0, None)));
        li(i64::from(set.get_height()));
        li(i64::from(set.get_width()));
        li(set.get(s.int()).map_or(-1, |image| i64::from(image.get_width())));
    }
    set.clear();
    li(i64::from(set.get_height()));
    li(i64::from(set.get_width()));
    0
}

#[test]
fn xpm_matches_original() {
    let mut steps = 0;
    let mut values = 0;
    for seed in 0..3000u64 {
        let mut rng = Rng::new(seed);
        let mut s = Script::default();
        let left = rng.real(-10.0, 50.0);
        let top = rng.real(-10.0, 50.0);
        s.rect(PRectangle::new(left, top, left + rng.real(0.0, 30.0), top + rng.real(0.0, 30.0)));
        let mut lines = xpm_lines(&mut rng);
        if rng.chance(5) {
            // A negative size: the original throws.
            lines[0] = format!("-{} 3 1 1", rng.range(1, 5)).into_bytes();
            lines.truncate(1);
            lines.push(b"a c #102030".to_vec());
        }
        if rng.below(2) == 0 {
            s.i(0);
            let text = xpm_text(&mut rng, &lines);
            s.t(&text);
        } else {
            s.i(1).i(lines.len() as i64);
            for line in &lines {
                s.t(line);
            }
        }
        let images = rng.range(0, 5);
        s.i(images);
        for _ in 0..images {
            s.i(rng.range(0, 4)).i(rng.range(0, 20)).i(rng.range(0, 20)).i(rng.range(0, 5));
        }
        values += compare(4, &s, &format!("xpm seed {seed}"));
        steps += 1;
    }
    eprintln!("xpm: {steps} images, {values} logged values");
}

// ---------------------------------------------------------------- 5: view style

fn log_style(style: &Style) {
    li(i64::from(style.spec.size));
    li(i64::from(style.spec.weight.0));
    lb(style.spec.italic);
    li(i64::from(style.spec.stretch.0));
    li(i64::from(style.spec.character_set.0));
    li(i64::from(style.spec.extra_font_flag.0));
    lb(style.spec.check_monospaced);
    ltext(style.spec.font_name.as_deref().unwrap_or(b"<null>"));
    let m = &style.measurements;
    l(m.ascent);
    l(m.descent);
    l(m.capital_height);
    l(m.ave_char_width);
    l(m.monospace_character_width);
    l(m.space_width);
    lb(m.monospace_ascii);
    li(i64::from(m.size_zoomed));
    lcolour(style.fore);
    lcolour(style.back);
    lb(style.eol_filled);
    lb(style.underline);
    li(style.case_force.0.into());
    lb(style.visible);
    lb(style.changeable);
    lb(style.hotspot);
    ltext(style.invisible_representation_text());
    l(font_id(style.font_ref()));
}

fn log_optional(colour: ColourOptional) {
    lb(colour.is_some());
    lcolour(colour.unwrap_or(ColourRGBA::new(0)));
}

const ELEMENT_VALUES: [i32; 23] = [0, 1, 2, 3, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 40, 41, 50, 60, 61, 70, 71, 80, 81];

fn caret_shape_value(shape: CaretShape) -> i64 {
    match shape {
        CaretShape::Invisible => 0,
        CaretShape::Line => 1,
        CaretShape::Block => 2,
        CaretShape::Bar => 3,
    }
}

fn log_view_style(vs: &ViewStyle) {
    li(vs.styles.len() as i64);
    for style in &vs.styles {
        log_style(style);
    }
    li(i64::from(vs.next_extended_style));
    li(i64::from(vs.largest_marker_height));
    for marker in &vs.markers {
        li(i64::from(marker.mark_type.0));
        lcolour(marker.fore);
        lcolour(marker.back);
        lcolour(marker.back_selected);
        li(i64::from(marker.layer.0));
        li(i64::from(marker.alpha.0));
        l(marker.stroke_width);
    }
    for indicator in &vs.indicators {
        li(i64::from(indicator.sac_normal.style.0));
        lcolour(indicator.sac_normal.fore);
        li(i64::from(indicator.sac_hover.style.0));
        lcolour(indicator.sac_hover.fore);
        lb(indicator.under);
        li(i64::from(indicator.fill_alpha));
        li(i64::from(indicator.outline_alpha));
        li(i64::from(indicator.attributes.0));
        l(indicator.stroke_width);
    }
    lb(vs.indicators_dynamic);
    lb(vs.indicators_set_fore);
    li(i64::from(vs.technology.0));
    li(i64::from(vs.line_height));
    li(i64::from(vs.line_overlap));
    l(vs.max_ascent);
    l(vs.max_descent);
    l(vs.ave_char_width);
    l(vs.space_width);
    l(vs.tab_width);
    lb(vs.selection.visible);
    li(i64::from(vs.selection.layer.0));
    lb(vs.selection.eol_filled);
    li(i64::from(vs.control_char_symbol));
    l(vs.control_char_width);
    lcolour(vs.selbar);
    lcolour(vs.selbarlight);
    log_optional(vs.foldmargin_colour);
    log_optional(vs.foldmargin_highlight_colour);
    lb(vs.hotspot_underline);
    li(i64::from(vs.left_margin_width));
    li(i64::from(vs.right_margin_width));
    li(i64::from(vs.mask_in_line));
    li(i64::from(vs.mask_draw_in_text));
    li(i64::from(vs.mask_draw_wrapped));
    for m in &vs.ms {
        li(i64::from(m.style.0));
        lcolour(m.back);
        li(i64::from(m.width));
        li(i64::from(m.mask));
        lb(m.sensitive);
        li(i64::from(m.cursor.0));
        lb(m.shows_folding());
    }
    li(i64::from(vs.fixed_column_width));
    lb(vs.margin_inside);
    li(i64::from(vs.text_start));
    li(i64::from(vs.zoom_level));
    li(i64::from(vs.view_whitespace.0));
    li(i64::from(vs.tab_draw_mode.0));
    li(i64::from(vs.whitespace_size));
    li(i64::from(vs.view_indentation_guides.0));
    lb(vs.view_eol);
    li(i64::from(vs.caret.style.0));
    li(i64::from(vs.caret.width));
    li(i64::from(vs.caret_line.layer.0));
    lb(vs.caret_line.always_show);
    lb(vs.caret_line.sub_line);
    li(i64::from(vs.caret_line.frame));
    lb(vs.some_styles_protected);
    lb(vs.some_styles_force_case);
    li(i64::from(vs.extra_font_flag.0));
    li(i64::from(vs.extra_ascent));
    li(i64::from(vs.extra_descent));
    li(i64::from(vs.margin_style_offset));
    li(i64::from(vs.annotation_visible.0));
    li(i64::from(vs.annotation_style_offset));
    li(i64::from(vs.eol_annotation_visible.0));
    li(i64::from(vs.eol_annotation_style_offset));
    lb(vs.brace_highlight_indicator_set);
    li(i64::from(vs.brace_highlight_indicator));
    lb(vs.brace_bad_light_indicator_set);
    li(i64::from(vs.brace_bad_light_indicator));
    li(i64::from(vs.edge_state.0));
    li(i64::from(vs.the_edge.column));
    lcolour(vs.the_edge.colour);
    li(vs.the_multi_edge.len() as i64);
    for edge in &vs.the_multi_edge {
        li(i64::from(edge.column));
        lcolour(edge.colour);
    }
    li(i64::from(vs.margin_number_padding));
    li(i64::from(vs.ctrl_char_padding));
    li(i64::from(vs.last_seg_italics_offset));
    li(i64::from(vs.autoc_style));
    for e in ELEMENT_VALUES {
        let element = Element(e);
        log_optional(vs.element_colour(element));
        lcolour(vs.element_colour_forced(element));
        lb(vs.element_allows_translucent(element));
        lb(vs.element_is_set(element));
    }
    li(i64::from(vs.wrap.state.0));
    li(i64::from(vs.wrap.visual_flags.0));
    li(i64::from(vs.wrap.visual_flags_location.0));
    li(i64::from(vs.wrap.visual_start_indent));
    li(i64::from(vs.wrap.indent_mode.0));
    ltext(&vs.locale_name);
    lb(vs.protection_active());
    li(i64::from(vs.external_margin_width()));
    li(i64::from(vs.get_frame_width()));
    for x in (-40..=60).step_by(3) {
        li(i64::from(vs.margin_from_location(Point::from_ints(x, 0))));
    }
    for i in 0..8u32 {
        let marks = if i == 0 { 0 } else { 0x9E37_79B9u32.wrapping_mul(i) as i32 };
        for flags in 0..4 {
            log_optional(vs.background(marks, flags & 1 != 0, flags & 2 != 0));
        }
    }
    for flags in 0..4 {
        lb(vs.is_line_frame_opaque(flags & 1 != 0, flags & 2 != 0));
        lb(vs.draw_caret_inside_selection(flags & 1 != 0, flags & 2 != 0));
        li(caret_shape_value(vs.caret_shape_for_mode(flags & 1 != 0, flags & 2 != 0)));
    }
    lb(vs.selection_background_drawn());
    lb(vs.selection_text_drawn());
    lb(vs.whitespace_background_drawn());
    lb(vs.white_space_visible(false));
    lb(vs.white_space_visible(true));
    lcolour(vs.wrap_colour());
    lb(vs.is_block_caret_style());
    lb(vs.is_caret_visible(false));
    lb(vs.is_caret_visible(true));
    lb(vs.valid_style(0));
    lb(vs.valid_style(vs.styles.len()));
}

/// Names the styles without a font name when the fonts have several names (see the
/// oracle: which font the original gives them is then arbitrary).
pub(super) fn name_nameless_styles(vs: &mut ViewStyle) {
    let mut names: Vec<&[u8]> = vs.styles.iter().filter_map(|style| style.spec.font_name.as_deref()).collect();
    names.sort_unstable();
    names.dedup();
    if names.len() < 2 {
        return;
    }
    for i in 0..vs.styles.len() {
        if vs.styles[i].spec.font_name.is_none() {
            vs.set_style_font_name(i, Some(b"Nameless"));
        }
    }
}

fn run_view_style(s: &mut Reader<'_>) -> i32 {
    let name = s.t().to_vec();
    let size = s.int();
    set_default_font(&name, size);
    PIXEL_DIVISIONS.with(|cell| cell.set(s.int()));
    let mut vs = ViewStyle::new(s.i() as usize);
    let mut surface = RecordingSurface;
    let ops = s.int();
    for _ in 0..ops {
        let op = s.int();
        let index = s.i() as usize;
        let markers = vs.markers.len();
        let indicators = vs.indicators.len();
        let margins = vs.ms.len();
        match op {
            0 => {
                let name = s.t();
                if index < vs.styles.len() {
                    vs.set_style_font_name(index, Some(name));
                }
            }
            1 => {
                let v = s.int();
                if let Some(style) = vs.styles.get_mut(index) {
                    style.spec.size = v;
                }
            }
            2 => {
                let v = s.int();
                if let Some(style) = vs.styles.get_mut(index) {
                    style.spec.weight = FontWeight(v);
                }
            }
            3 => {
                let v = s.b();
                if let Some(style) = vs.styles.get_mut(index) {
                    style.spec.italic = v;
                }
            }
            4 => {
                let v = s.int();
                if let Some(style) = vs.styles.get_mut(index) {
                    style.spec.stretch = FontStretch(v);
                }
            }
            5 => {
                let v = s.int();
                if let Some(style) = vs.styles.get_mut(index) {
                    style.spec.character_set = CharacterSet(v);
                }
            }
            6 => {
                let v = s.b();
                if let Some(style) = vs.styles.get_mut(index) {
                    style.spec.check_monospaced = v;
                }
            }
            7 => {
                let v = match s.int() {
                    0 => CaseForce::Mixed,
                    1 => CaseForce::Upper,
                    2 => CaseForce::Lower,
                    _ => CaseForce::Camel,
                };
                if let Some(style) = vs.styles.get_mut(index) {
                    style.case_force = v;
                }
            }
            8 => {
                let v = s.b();
                if let Some(style) = vs.styles.get_mut(index) {
                    style.visible = v;
                }
            }
            9 => {
                let v = s.b();
                if let Some(style) = vs.styles.get_mut(index) {
                    style.changeable = v;
                }
            }
            10 => {
                let fore = s.colour();
                let back = s.colour();
                if let Some(style) = vs.styles.get_mut(index) {
                    style.fore = fore;
                    style.back = back;
                }
            }
            11 => {
                let m = s.int();
                let w = s.int();
                let mask = s.int();
                vs.ms[index % margins] = MarginStyle::new(MarginType(m), w, mask);
            }
            12 => vs.markers[index % markers].mark_type = MarkerSymbol(s.int()),
            13 => {
                let t = s.int();
                let c = s.colour();
                let ind = &mut vs.indicators[index % indicators];
                ind.sac_hover.style = IndicatorStyle(t);
                ind.sac_hover.fore = c;
            }
            14 => {
                let t = s.int();
                let c = s.colour();
                let ind = &mut vs.indicators[index % indicators];
                ind.set_style(IndicatorStyle(t));
                ind.set_fore(c);
            }
            15 => {
                vs.extra_ascent = s.int();
                vs.extra_descent = s.int();
            }
            16 => vs.zoom_level = s.int(),
            17 => vs.control_char_symbol = s.int(),
            18 => {
                vs.margin_inside = s.b();
                vs.left_margin_width = s.int();
                vs.right_margin_width = s.int();
            }
            19 => {
                vs.extra_font_flag = FontQuality(s.int());
                vs.technology = Technology(s.int());
            }
            20 => {
                let name = s.t();
                vs.set_font_locale_name(name);
            }
            21 => vs.autoc_style = s.int(),
            22 => {
                let c = s.colour();
                lb(vs.set_element_colour(Element(index as i32), c));
            }
            23 => lb(vs.reset_element(Element(index as i32))),
            24 => {
                let v = s.int();
                vs.set_element_rgb(Element(index as i32), v);
            }
            25 => {
                let v = s.int();
                vs.set_element_alpha(Element(index as i32), v);
            }
            26 => {
                let c = s.colour();
                lb(vs.set_element_base(Element(index as i32), c));
            }
            27 => {
                let w = s.i() as usize;
                let lp = s.i() as isize;
                lb(vs.set_element_colour_optional(Element(index as i32), w, lp));
            }
            28 => {
                lb(vs.set_wrap_state(Wrap(s.int())));
                lb(vs.set_wrap_visual_flags(WrapVisualFlag(s.int())));
                lb(vs.set_wrap_visual_flags_location(WrapVisualLocation(s.int())));
                lb(vs.set_wrap_visual_start_indent(s.int()));
                lb(vs.set_wrap_indent_mode(WrapIndentMode(s.int())));
            }
            29 => {
                vs.caret.style = CaretStyle(s.int());
                vs.caret.width = s.int();
            }
            30 => {
                vs.caret_line.layer = Layer(s.int());
                vs.caret_line.always_show = s.b();
                vs.caret_line.frame = s.int();
            }
            31 => {
                let n = s.int();
                li(i64::from(vs.allocate_extended_styles(n)));
            }
            32 => vs.release_all_extended_styles(),
            33 => vs.clear_styles(),
            34 => vs.reset_default_style(),
            35 => vs.ensure_style(index),
            36 => {
                let column = s.int();
                let colour = s.colour();
                vs.add_multi_edge(column, colour);
            }
            37 => {
                let layer = s.int();
                let back = s.colour();
                let m = &mut vs.markers[index % markers];
                m.layer = Layer(layer);
                m.back = back;
            }
            38 => {
                vs.view_whitespace = WhiteSpace(s.int());
                vs.tab_draw_mode = TabDrawMode(s.int());
            }
            39 => {
                // Only the resulting state is compared (see the oracle).
                let tab_in_chars = s.int();
                let before = log_len();
                name_nameless_styles(&mut vs);
                vs.refresh(&mut surface, tab_in_chars);
                log_truncate(before);
            }
            40 => vs.calc_largest_marker_height(),
            41 => vs.selection.layer = Layer(s.int()),
            42 => {
                let text = s.t();
                let _ = vs.markers[index % markers].set_xpm_text(text);
            }
            43 => {
                let w = s.r();
                let h = s.r();
                vs.markers[index % markers].set_rgba_image(Point::new(w, h), 1.0, None);
            }
            _ => {}
        }
    }
    log_view_style(&vs);
    let copy = ViewStyle::new_copy(&vs);
    log_view_style(&copy);
    0
}

fn view_style_script(rng: &mut Rng, ops: usize) -> Script {
    let names: [&[u8]; 3] = [b"Verdana", b"Mono Code", b"Segoe UI"];
    let mut s = Script::default();
    s.t(names[rng.below(names.len())]).i(rng.range(6, 14)).i(rng.range(1, 2)).i([256, 256, 300, 40][rng.below(4)]);
    s.i(ops as i64);
    let refresh_at = rng.below(ops.max(1));
    for k in 0..ops {
        let op = if k == refresh_at || rng.chance(8) { 39 } else { rng.range(0, 43) };
        let index = match op {
            22..=27 => ELEMENT_VALUES[rng.below(ELEMENT_VALUES.len())] as i64,
            35 => rng.range(0, 300),
            _ => {
                if rng.chance(30) {
                    rng.range(32, 39)
                } else {
                    rng.range(0, 260)
                }
            }
        };
        s.i(op).i(index);
        match op {
            0 => {
                s.t(names[rng.below(names.len())]);
            }
            1 => {
                s.i(rng.range(1, 40) * 50);
            }
            2 => {
                s.i([400, 700, 600, 100, 900][rng.below(5)]);
            }
            3 | 6 | 8 | 9 => {
                s.i(rng.range(0, 1));
            }
            4 => {
                s.i(rng.range(1, 9));
            }
            5 => {
                s.i([0, 1, 128, 129, 1000][rng.below(5)]);
            }
            7 => {
                s.i(rng.range(0, 3));
            }
            10 => {
                s.i(rng.colour()).i(rng.colour());
            }
            11 => {
                s.i(rng.range(0, 6)).i(rng.range(-2, 30)).i(rng.colour());
            }
            12 => {
                s.i(rng.range(0, 33));
            }
            13 | 14 => {
                s.i(rng.range(0, 23)).i(rng.colour());
            }
            15 => {
                s.i(rng.range(-6, 6)).i(rng.range(-6, 6));
            }
            16 => {
                s.i(rng.range(-12, 20));
            }
            17 => {
                s.i([0, 31, 32, 46, 126, 256, 288][rng.below(7)]);
            }
            18 => {
                s.i(rng.range(0, 1)).i(rng.range(0, 10)).i(rng.range(0, 10));
            }
            19 => {
                s.i(rng.range(0, 3)).i(rng.range(0, 4));
            }
            20 => {
                s.t([&b"en-us"[..], b"ko-kr", b""][rng.below(3)]);
            }
            21 => {
                s.i([32, 32, 38, 40, 5, -1][rng.below(6)]);
            }
            22 | 26 => {
                s.i(rng.colour());
            }
            24 => {
                s.i(rng.colour());
            }
            25 => {
                s.i(rng.range(-10, 400));
            }
            27 => {
                s.i(rng.range(0, 1)).i(rng.next() as i64);
            }
            28 => {
                s.i(rng.range(0, 3)).i(rng.range(0, 7)).i(rng.range(0, 3)).i(rng.range(0, 8)).i(rng.range(0, 3));
            }
            29 => {
                s.i([0, 1, 2, 3, 0x10, 0x11, 0x12, 0x20, 0x22, 0x30, 0x102, 0x131][rng.below(12)]).i(rng.range(0, 3));
            }
            30 => {
                s.i(rng.range(0, 2)).i(rng.range(0, 1)).i(rng.range(0, 6));
            }
            31 => {
                s.i(rng.range(0, 40));
            }
            36 => {
                s.i(rng.range(0, 120)).i(rng.colour());
            }
            37 => {
                s.i(rng.range(0, 2)).i(rng.colour());
            }
            38 => {
                s.i(rng.range(0, 3)).i(rng.range(0, 2));
            }
            39 => {
                s.i(rng.range(1, 8));
            }
            41 => {
                s.i(rng.range(0, 2));
            }
            42 => {
                let lines = xpm_lines(rng);
                let text = xpm_text(rng, &lines);
                s.t(&text);
            }
            43 => {
                s.r(rng.range(0, 30) as f64).r(rng.range(0, 30) as f64);
            }
            _ => {}
        }
    }
    s
}

#[test]
fn view_style_matches_original() {
    let mut steps = 0;
    let mut values = 0;
    for seed in 0..400u64 {
        let mut rng = Rng::new(seed);
        let ops = rng.range(1, 60) as usize;
        let s = view_style_script(&mut rng, ops);
        values += compare(5, &s, &format!("view style seed {seed}"));
        steps += ops;
    }
    set_oracle_pixel_divisions(1);
    eprintln!("view style: {steps} operations, {values} logged values");
}

// ---------------------------------------------------------------- 6: layout

struct TabStops;

impl TabStopProvider for TabStops {
    fn next_tabstop_pos(&self, line: Line, x: XYPosition, tab_width: XYPosition) -> XYPosition {
        (((x + 2.0 + (line % 3) as f64) / tab_width).floor() + 1.0) * tab_width
    }
}

fn log_layout(ll: &LineLayout, s: &mut Reader<'_>) {
    li(i64::from(ll.lines));
    li(i64::from(ll.num_chars_in_line));
    li(i64::from(ll.num_chars_before_eol));
    li(i64::from(ll.max_line_length));
    for i in 0..=ll.num_chars_in_line {
        l(ll.get_position(i as Position));
    }
    for line in -1..=ll.lines {
        li(i64::from(ll.line_start(line)));
        li(if line >= 0 && line < ll.lines { i64::from(ll.line_length(line)) } else { 0 });
        li(i64::from(ll.line_last_visible(line, Scope::VisibleOnly)));
        li(i64::from(ll.line_last_visible(line, Scope::IncludeEnd)));
        let r = ll.sub_line_range(line, Scope::IncludeEnd);
        li(r.start as i64);
        li(r.end as i64);
    }
    for pos in 0..=ll.num_chars_in_line {
        for pe in 0..4 {
            li(i64::from(ll.sub_line_from_position(pos, PointEnd(pe))));
            let pt = ll.point_from_position(pos, 17, PointEnd(pe));
            l(pt.x);
            l(pt.y);
        }
        lb(ll.in_line(pos, ll.sub_line_from_position(pos, PointEnd::start)));
        l(ll.x_in_line(pos as Position));
    }
    l(ll.x_in_line(ll.num_chars_in_line as Position + 3));
    li(i64::from(ll.end_line_style()));
    li(i64::from(ll.last_style()));
    let probes = s.int();
    for _ in 0..probes {
        let x = s.r();
        let start = s.i() as Position;
        let range = Range::new(start, s.i() as Position);
        li(i64::from(ll.find_before(x, range)));
        li(i64::from(ll.find_position_from_x(x, range, false)));
        li(i64::from(ll.find_position_from_x(x, range, true)));
    }
}

pub(super) fn selection_from_script(s: &mut Reader<'_>) -> Selection {
    let count = s.int();
    let mut selection = Selection::new();
    for r in 0..count {
        let caret_position = s.i() as Position;
        let caret = SelectionPosition::new(caret_position, s.i() as Position);
        let anchor_position = s.i() as Position;
        let anchor = SelectionPosition::new(anchor_position, s.i() as Position);
        let range = SelectionRange::new(caret, anchor);
        if r == 0 {
            selection.set_selection(range);
        } else {
            selection.add_selection_without_trim(range);
        }
    }
    let wanted = s.i() as usize;
    if wanted < selection.count() {
        selection.set_main(wanted);
    }
    selection
}

fn run_layout(s: &mut Reader<'_>) -> i32 {
    set_default_font(b"Verdana", 8);
    PIXEL_DIVISIONS.with(|cell| cell.set(1));
    let mut doc = Document::new(0);
    doc.set_dbcs_code_page(s.int());
    let text = s.t();
    doc.insert_string(0, text).expect("insert");
    let styles = s.t();
    doc.start_styling(0);
    doc.set_styles(styles.len() as Position, styles);
    let decorations = s.int();
    for _ in 0..decorations {
        doc.decoration_set_current_indicator(s.int());
        let position = s.i() as Position;
        let value = s.int();
        doc.decoration_fill_range(position, value, s.i() as Position);
    }
    let line = s.i() as Line;
    let pos_line_start = doc.line_start(line);
    let pos_line_end = doc.line_start(line + 1);
    let line_length = (pos_line_end - pos_line_start) as i32;
    let num_chars_before_eol = (doc.line_end(line) - pos_line_start) as i32;

    let mut vs = ViewStyle::default();
    vs.tab_draw_mode = TabDrawMode(s.int());
    vs.tab_width = s.r();
    vs.last_seg_italics_offset = s.int();
    let italic_style = s.int() as usize;
    vs.styles[italic_style].spec.italic = true;
    vs.caret.style = CaretStyle(s.int());
    let fore_indicator = s.int() as usize;
    vs.indicators[fore_indicator].sac_normal.style = IndicatorStyle::TextFore;
    vs.indicators_set_fore = s.b();

    let mut ll = LineLayout::new(line, s.int());
    let wanted = s.int();
    ll.re_set(line, line_length.max(wanted) as Position);
    ll.num_chars_in_line = line_length;
    ll.num_chars_before_eol = num_chars_before_eol;
    ll.edge_column = s.int();
    for i in 0..line_length as usize {
        ll.chars[i] = doc.char_at(pos_line_start + i as Position);
        ll.styles[i] = doc.style_index_at(pos_line_start + i as Position) as u8;
    }
    ll.chars[line_length as usize] = 0;
    ll.styles[line_length as usize] = s.int() as u8;
    ll.clear_positions();
    for i in 0..line_length {
        ll.set_value(i, s.r() as f32);
    }
    ll.calculate_positions(line, &TabStops, &vs);
    ll.wrap_indent = s.r();
    let wrap_state = s.int();
    if wrap_state != 0 {
        let width = s.r();
        ll.wrap_line(&doc, pos_line_start, Wrap(wrap_state), width);
    } else {
        // As EditView::LayoutLine does without wrapping.
        ll.lines = 1;
    }
    ll.validity = ValidLevel::Lines;
    log_layout(&ll, s);

    // Braces
    let braces = [s.i() as Position, s.i() as Position];
    let match_style = s.int() as u8;
    let ignore_style = s.b();
    let range_line = ForwardRange::new(pos_line_start, pos_line_start + line_length as Position);
    ll.set_braces_highlight(range_line, braces, match_style, 7, ignore_style);
    li(i64::from(ll.x_highlight_guide));
    li(i64::from(ll.brace_previous_styles[0]));
    li(i64::from(ll.brace_previous_styles[1]));
    for i in 0..=line_length as usize {
        li(i64::from(ll.styles[i]));
    }
    ll.restore_braces_highlight(range_line, braces, ignore_style);
    li(i64::from(ll.x_highlight_guide));
    for i in 0..=line_length as usize {
        li(i64::from(ll.styles[i]));
    }

    // Screen lines
    ll.ensure_bidi_data();
    if let Some(bidi) = &mut ll.bidi_data {
        for i in 0..=line_length as usize {
            bidi.width_reprs[i] = if i % 3 == 0 { 0.0 } else { i as f64 * 0.5 };
        }
    }
    vs.line_height = 15;
    vs.ctrl_char_padding = 3;
    for sub_line in 0..ll.lines {
        let screen_line = ScreenLine::new(&ll, sub_line, &vs, 400.5, 2);
        ltext(screen_line.text());
        li(screen_line.length() as i64);
        li(screen_line.representation_count() as i64);
        l(screen_line.width());
        l(screen_line.height());
        l(screen_line.tab_width());
        l(screen_line.tab_width_minimum_pixels());
        for p in 0..screen_line.length() {
            l(screen_line.representation_width(p));
        }
        l(screen_line.tab_position_after(f64::from(sub_line) * 13.5 + 2.25));
    }

    // Break finder
    let mut reprs = SpecialRepresentations::default();
    reprs.set_default_representations(doc.dbcs_code_page);
    let custom = s.int();
    for _ in 0..custom {
        let bytes = s.t();
        let value = s.t();
        reprs.set_representation(bytes, value);
    }
    let selection = selection_from_script(s);
    let break_for = BreakFor(s.int());
    let x_start = s.r();
    let mut singles: SingleByteWidths = [0.0; 256];
    let single_count = s.int();
    for _ in 0..single_count {
        let b = s.int();
        singles[(b & 0xFF) as usize] = s.r() as f32;
    }
    // As EditView does, once for each sub line with the sub line's range in the line.
    for sub_line in 0..ll.lines {
        let line_range = ForwardRange::from_range(ll.sub_line_range(sub_line, Scope::VisibleOnly));
        let mut bf = BreakFinder::new(&ll, Some(&selection), line_range, pos_line_start, x_start, break_for, &doc, &reprs, &vs);
        let mut guard = 0;
        while bf.more() && guard < 100_000 {
            guard += 1;
            if bf.set_next_single_byte_width(&singles) {
                li(-1);
                continue;
            }
            let ts = bf.next();
            li(i64::from(ts.start));
            li(i64::from(ts.length));
            li(i64::from(ts.end()));
            ltext(ts.representation.map_or(&b"<none>"[..], |r| r.string_rep.as_slice()));
        }
    }
    for i in 0..=line_length {
        l(ll.get_position(i as Position));
    }
    0
}

const CODE_PAGES: [i64; 7] = [0, 65001, 65001, 932, 936, 949, 950];

fn random_text(rng: &mut Rng, code_page: i64, length: usize) -> Vec<u8> {
    let mut text = Vec::new();
    while text.len() < length {
        match rng.below(16) {
            0 => text.extend_from_slice(b"\r\n"),
            1 => text.push(b'\n'),
            2 => text.push(b'\r'),
            3 | 4 => text.push(b' '),
            5 => text.push(b'\t'),
            6 => text.push(rng.range(0, 31) as u8),
            7 if code_page == 65001 => {
                let samples: [&str; 8] = ["é", "한", "😀", "e\u{301}", "\u{2028}", "\u{85}", "ﬁ", "\u{feff}"];
                text.extend_from_slice(samples[rng.below(samples.len())].as_bytes());
            }
            8 if code_page != 0 && code_page != 65001 => {
                text.push(rng.range(0x81, 0xFE) as u8);
                text.push(rng.range(0x40, 0xFE) as u8);
            }
            9 => text.push(rng.range(0x80, 0xFF) as u8),
            10 => text.extend_from_slice(b",.;:-"),
            _ => {
                let word_length = rng.range(1, 12);
                for _ in 0..word_length {
                    text.push(b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJ0123456789"[rng.below(46)]);
                }
            }
        }
    }
    text
}

fn layout_script(rng: &mut Rng) -> Script {
    let mut s = Script::default();
    let code_page = CODE_PAGES[rng.below(CODE_PAGES.len())];
    s.i(code_page);
    let long = rng.chance(15);
    let length = if long { rng.range(300, 900) } else { rng.range(0, 160) };
    let text = random_text(rng, code_page, length as usize);
    s.t(&text);
    let mut styles = Vec::new();
    while styles.len() < text.len() {
        let longest = if rng.chance(30) { 3 } else { 40 };
        let run = rng.range(1, longest) as usize;
        let style = rng.range(0, 6) as u8;
        styles.extend(std::iter::repeat_n(style, run));
    }
    styles.truncate(text.len());
    s.t(&styles);
    let decorations = rng.range(0, 4);
    s.i(decorations);
    for _ in 0..decorations {
        s.i(rng.range(0, 12)).i(rng.range(0, text.len() as i64)).i(rng.range(1, 3)).i(rng.range(0, 30));
    }
    // The script needs the line's length to choose positions in it.
    let line_length = {
        let mut doc = Document::new(0);
        doc.set_dbcs_code_page(code_page as i32);
        doc.insert_string(0, &text).expect("insert");
        let line = rng.range(0, doc.lines_total() as i64 - 1);
        s.i(line);
        (doc.line_start(line as Line + 1) - doc.line_start(line as Line)) as i64
    };
    s.i(rng.range(0, 2)).r([8.0, 16.0, 31.5][rng.below(3)]).i(rng.range(0, 4)).i(rng.range(0, 6)).i([1, 0x20, 0x21, 2][rng.below(4)]);
    s.i(rng.range(0, 11)).i(rng.range(0, 1));
    s.i(rng.range(0, 50)).i(rng.range(0, 1000));
    s.i(rng.range(-1, 200));
    s.i(rng.range(0, 6));
    // One width for each byte of the line.
    for _ in 0..line_length {
        let w = match rng.below(6) {
            0 => 0.0,
            1 => rng.fine(0.0, 30.0),
            2 => 7.0,
            _ => rng.real(1.0, 12.0),
        };
        s.r(w);
    }
    s.r([0.0, 0.0, 8.0, 12.5][rng.below(4)]);
    let wrap_state = rng.range(0, 3);
    s.i(wrap_state);
    if wrap_state != 0 {
        s.r(rng.real(-5.0, 120.0));
    }
    let probes = 12;
    s.i(probes);
    for _ in 0..probes {
        s.r(rng.real(-10.0, 900.0));
        let a = rng.range(0, line_length);
        let b = rng.range(a, line_length);
        s.i(a).i(b);
    }
    s.i(rng.range(-2, text.len() as i64 + 2)).i(rng.range(-2, text.len() as i64 + 2)).i(rng.range(0, 255)).i(rng.range(0, 1));
    let custom = rng.range(0, 3);
    let samples: [&[u8]; 6] = [b"\r\n", b"a", b"\t", b"ab", b"\xc3\xa9", b"\xe2\x80\xa8"];
    s.i(custom);
    for _ in 0..custom {
        s.t(samples[rng.below(samples.len())]).t(b"REP");
    }
    let ranges = rng.range(0, 4);
    s.i(ranges);
    let length = text.len() as i64;
    for _ in 0..ranges {
        s.i(rng.range(0, length)).i(rng.range(0, 3)).i(rng.range(0, length)).i(rng.range(0, 3));
    }
    s.i(rng.range(0, 4));
    s.i(rng.range(0, 3)).r([0.0, 0.0, 15.5, 200.0][rng.below(4)]);
    let singles = rng.range(0, 5);
    s.i(singles);
    for _ in 0..singles {
        s.i(rng.range(0, 31)).r(rng.real(0.0, 9.0));
    }
    s
}

/// The layout script reads values whose count depends on the document, so the
/// generator writes generous lists; both sides read only what they need.
#[test]
fn layout_matches_original() {
    let mut steps = 0;
    let mut values = 0;
    for seed in 0..3000u64 {
        let mut rng = Rng::new(seed);
        let s = layout_script(&mut rng);
        values += compare(6, &s, &format!("layout seed {seed}"));
        steps += 1;
    }
    eprintln!("layout: {steps} lines laid out, wrapped and broken, {values} logged values");
}

// ---------------------------------------------------------------- 7: position cache

fn run_position_cache(s: &mut Reader<'_>) -> i32 {
    set_default_font(b"Verdana", 8);
    PIXEL_DIVISIONS.with(|cell| cell.set(1));
    let mut vs = ViewStyle::default();
    let mut surface = RecordingSurface;
    let styled = s.int();
    for _ in 0..styled {
        let index = s.int() as usize;
        let name = s.t();
        vs.set_style_font_name(index, Some(name));
        vs.styles[index].spec.check_monospaced = s.b();
        vs.styles[index].spec.size = s.int();
    }
    name_nameless_styles(&mut vs);
    vs.refresh(&mut surface, 4);
    LOG.with(|log| log.borrow_mut().clear());
    let cache = create_position_cache();
    let ops = s.int();
    let mut positions = Vec::new();
    for _ in 0..ops {
        match s.int() {
            0 => {
                let style_number = s.i() as u32;
                let unicode = s.b();
                let sv = s.t();
                positions.clear();
                positions.resize(sv.len() + 1, -1.0);
                let needs_locking = s.b();
                cache.measure_widths(&mut surface, &vs, style_number, unicode, sv, &mut positions, needs_locking);
                for &p in &positions[..sv.len()] {
                    l(p);
                }
            }
            1 => cache.clear(),
            2 => {
                cache.set_size(s.i() as usize);
                li(cache.get_size() as i64);
            }
            3 => {
                let repeat = s.int();
                let style_number = s.i() as u32;
                for r in 0..repeat {
                    let text = format!("k{r}");
                    positions.clear();
                    positions.resize(text.len() + 1, -1.0);
                    let before = log_len();
                    cache.measure_widths(&mut surface, &vs, style_number, false, text.as_bytes(), &mut positions, false);
                    let measured = log_len() != before;
                    log_truncate(before);
                    lb(measured);
                }
            }
            _ => {}
        }
    }
    0
}

#[test]
fn position_cache_matches_original() {
    let mut steps = 0;
    let mut values = 0;
    let words: [&[u8]; 12] = [b"abc", b"if", b"return", b"x", b"", b"\xc3\xa9t\xc3\xa9", b"  ", b"\t", b"Mono", b"0123456789", b"~!@", b"a\x80b"];
    for seed in 0..300u64 {
        let mut rng = Rng::new(seed);
        let mut s = Script::default();
        let styled = rng.range(0, 4);
        s.i(styled);
        for _ in 0..styled {
            s.i(rng.range(0, 40)).t([&b"Mono A"[..], b"Verdana"][rng.below(2)]).i(rng.range(0, 1)).i(rng.range(6, 16) * 100);
        }
        let ops = rng.range(20, 400);
        s.i(ops);
        for _ in 0..ops {
            let op = match rng.below(40) {
                0 => 1,
                1 => 2,
                2 if seed % 50 == 0 => 3,
                _ => 0,
            };
            s.i(op);
            match op {
                0 => {
                    let mut text = Vec::new();
                    let parts = if rng.chance(5) { 12 } else { rng.range(1, 3) };
                    for _ in 0..parts {
                        text.extend_from_slice(words[rng.below(words.len())]);
                    }
                    s.i(rng.range(0, 40)).i(rng.range(0, 1)).t(&text).i(rng.range(0, 1));
                }
                2 => {
                    s.i([0, 1, 2, 7, 64, 1024][rng.below(6)]);
                }
                3 => {
                    s.i(61_000).i(rng.range(0, 40));
                }
                _ => {}
            }
            steps += 1;
        }
        values += compare(7, &s, &format!("position cache seed {seed}"));
    }
    eprintln!("position cache: {steps} operations, {values} logged values");
}

// ---------------------------------------------------------------- 8: line layout cache

fn run_line_layout_cache(s: &mut Reader<'_>) -> i32 {
    let mut llc = LineLayoutCache::new();
    let mut ids: HashMap<usize, i64> = HashMap::new();
    let mut keep = Vec::new();
    let ops = s.int();
    for _ in 0..ops {
        match s.int() {
            0 => llc.set_level(LineCache(s.int())),
            1 => {
                let line_number = s.i() as Line;
                let line_caret = s.i() as Line;
                let max_chars = s.int();
                let style_clock = s.int();
                let lines_on_screen = s.i() as Line;
                let lines_in_doc = s.i() as Line;
                let ll = llc.retrieve(line_number, line_caret, max_chars, style_clock, lines_on_screen, lines_in_doc);
                let key = Arc::as_ptr(&ll) as usize;
                let id = match ids.get(&key) {
                    Some(&id) => id,
                    None => {
                        let id = ids.len() as i64 + 1;
                        ids.insert(key, id);
                        keep.push(ll.clone());
                        id
                    }
                };
                let mut layout = ll.lock().unwrap();
                li(id);
                li(layout.line_number() as i64);
                li(i64::from(layout.max_line_length));
                li(layout.validity as i64);
                layout.validity = match s.int() {
                    0 => ValidLevel::Invalid,
                    1 => ValidLevel::CheckTextAndStyle,
                    2 => ValidLevel::Positions,
                    _ => ValidLevel::Lines,
                };
            }
            2 => {
                let validity = match s.int() {
                    0 => ValidLevel::Invalid,
                    1 => ValidLevel::CheckTextAndStyle,
                    2 => ValidLevel::Positions,
                    _ => ValidLevel::Lines,
                };
                llc.invalidate(validity);
            }
            3 => llc.deallocate(),
            _ => {}
        }
        li(i64::from(llc.get_level().0));
        for ll in &keep {
            li(ll.lock().unwrap().validity as i64);
        }
    }
    let significant = SignificantLines { line_caret: s.i() as Line, line_top: s.i() as Line, lines_on_screen: s.i() as Line, level: LineCache(s.int()) };
    for line in -5..60 {
        lb(significant.line_may_cache(line));
    }
    0
}

#[test]
fn line_layout_cache_matches_original() {
    let mut steps = 0;
    let mut values = 0;
    for seed in 0..1500u64 {
        let mut rng = Rng::new(seed);
        let mut s = Script::default();
        let ops = rng.range(1, 80);
        s.i(ops);
        let lines_in_doc = rng.range(1, 120);
        let mut lines_on_screen = rng.range(0, 45);
        for _ in 0..ops {
            let op = match rng.below(12) {
                0 => 0,
                1 => 2,
                2 if rng.chance(20) => 3,
                _ => 1,
            };
            s.i(op);
            match op {
                0 => {
                    s.i(rng.range(0, 3));
                }
                1 => {
                    if rng.chance(5) {
                        lines_on_screen = rng.range(0, 45);
                    }
                    let line = rng.range(0, lines_in_doc - 1);
                    let caret = if rng.chance(40) { line } else { rng.range(0, lines_in_doc - 1) };
                    s.i(line).i(caret).i(rng.range(0, 200)).i(rng.range(0, 3)).i(lines_on_screen).i(lines_in_doc).i(rng.range(0, 3));
                }
                2 => {
                    s.i(rng.range(0, 3));
                }
                _ => {}
            }
            steps += 1;
        }
        s.i(rng.range(0, 50)).i(rng.range(0, 50)).i(rng.range(0, 20)).i(rng.range(0, 3));
        values += compare(8, &s, &format!("line layout cache seed {seed}"));
    }
    eprintln!("line layout cache: {steps} operations, {values} logged values");
}

// ---------------------------------------------------------------- 9: representations

fn run_representations(s: &mut Reader<'_>) -> i32 {
    let mut reprs = SpecialRepresentations::default();
    let ops = s.int();
    for _ in 0..ops {
        let op = s.int();
        let bytes = s.t();
        match op {
            0 => {
                let value = s.t();
                reprs.set_representation(bytes, value);
            }
            1 => reprs.set_representation_appearance(bytes, RepresentationAppearance(s.int())),
            2 => {
                let colour = s.colour();
                reprs.set_representation_colour(bytes, colour);
            }
            3 => reprs.clear_representation(bytes),
            4 => reprs.set_default_representations(s.int()),
            5 => reprs.clear(),
            _ => {}
        }
        for r in [reprs.get_representation(bytes), reprs.representation_from_character(bytes)] {
            lb(r.is_some());
            if let Some(r) = r {
                ltext(&r.string_rep);
                li(i64::from(r.appearance.0));
                lcolour(r.colour);
            }
        }
        lb(reprs.contains_cr_lf());
    }
    for ch in 0..=255u8 {
        lb(reprs.may_contain(ch));
    }
    for ch in 0..34u8 {
        ltext(control_character_string(ch).as_bytes());
    }
    for ch in (0..256).step_by(17) {
        ltext(&hexits(ch));
    }
    0
}

#[test]
fn representations_match_original() {
    let mut steps = 0;
    let mut values = 0;
    let keys: [&[u8]; 14] = [b"\r\n", b"\r", b"\n", b"a", b"\x00", b"\x7f", b"\xc2\x85", b"\xe2\x80\xa8", b"\xff", b"\x81", b"ab", b"abcd", b"abcde", b""];
    for seed in 0..1500u64 {
        let mut rng = Rng::new(seed);
        let mut s = Script::default();
        let ops = rng.range(1, 60);
        s.i(ops);
        for _ in 0..ops {
            let op = match rng.below(20) {
                0 => 4,
                1 => 5,
                2..=4 => 1,
                5..=6 => 2,
                7..=9 => 3,
                _ => 0,
            };
            s.i(op).t(keys[rng.below(keys.len())]);
            match op {
                0 => {
                    let length = if rng.chance(3) { 201 } else { rng.range(0, 8) as usize };
                    let value: Vec<u8> = (0..length).map(|_| b"ABCxyz"[rng.below(6)]).collect();
                    s.t(&value);
                }
                1 => {
                    s.i([0, 1, 0x10, 0x11][rng.below(4)]);
                }
                2 => {
                    s.i(rng.colour());
                }
                4 => {
                    s.i(CODE_PAGES[rng.below(CODE_PAGES.len())]);
                }
                _ => {}
            }
            steps += 1;
        }
        values += compare(9, &s, &format!("representations seed {seed}"));
    }
    eprintln!("representations: {steps} operations, {values} logged values");
}
