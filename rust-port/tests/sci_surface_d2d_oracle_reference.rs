//! Differential tests of the Rust port of Scintilla's Direct2D surface and font
//! (`src/sci/win32/surface_d2d.rs`) against the original SurfaceD2D.cxx compiled unchanged.
//! Like `tests/sci_surface_gdi_oracle_reference.rs`, whose scripts and wrapper of the
//! original this uses, one script of random calls drives both, each with a render target of
//! its own factory on a bitmap that starts out the same. The results of every call, the
//! result of drawing and every bit of the bitmap must be the same.
//!
//! NOTEX_GDI_ORACLE_ROUNDS and NOTEX_GDI_ORACLE_SEED do the same as for GDI.
//!
//! Scintilla is Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>; its
//! License.txt describes the conditions under which it may be distributed.

use std::ffi::{c_char, CString};
use std::ptr;
use std::time::Instant;

use windows::core::{Interface, IUnknown};
use windows::Win32::Foundation::{POINT as ComPoint, RECT as ComRect};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DCRenderTarget, ID2D1Factory1, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
};
use windows::Win32::Graphics::DirectWrite::{IDWriteFactory1, IDWriteRenderingParams1};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, HDC as ComHdc, MONITOR_DEFAULTTOPRIMARY};

use windows_sys::Win32::Graphics::Gdi::DeleteObject;

use super::sci_surface_gdi_oracle_reference::{
    font_properties, notex_gdi_original_character_set, notex_gdi_original_hfont, original_font, random_font, random_text, seeds, Bench, Canvas, FontChoice, Op, Original, OriginalFont, Pixels, Raw, Side, CODE_PAGES, FACES, SIDES, UTF8,
};
use super::sci_view_oracle_reference::Rng;
use crate::sci::geometry::{ColourRGBA, ColourStop, Fill, FillStroke, Interval, PRectangle, Point, Stroke};
use crate::sci::scintilla_types::{CharacterSet, FontQuality, FontStretch, FontWeight, Technology};
use crate::sci::surface::{Font, FontParameters, GradientOptions, IScreenLine, IScreenLineLayout, Surface, SurfaceMode};
use crate::sci::win32::scintilla_win::seam::RenderTargets;
use crate::sci::win32::surface_d2d::targets::WindowTargets;
use crate::sci::win32::surface_d2d::{self, direct2d};
use crate::sci::win32::PlatformFont;

unsafe extern "C" {
    fn notex_d2d_original_load() -> i32;
    fn notex_d2d_original_factory() -> Raw;
    fn notex_d2d_original_write_factory() -> Raw;
    fn notex_d2d_original_replace_factory(factory: Raw);
    fn notex_d2d_original_surface() -> Raw;
    fn notex_d2d_original_font(
        face_name: *const c_char,
        size: f64,
        weight: i32,
        italic: i32,
        quality: i32,
        technology: i32,
        character_set: i32,
        locale_name: *const c_char,
        stretch: i32,
    ) -> Raw;
    fn notex_d2d_original_rendering_params(surface: Raw, default: Raw, custom: Raw);
    fn notex_d2d_original_layout(surface: Raw, text: *const u8, length: usize, sizes: *const f64, fonts: *const Raw, widths: *const f64) -> Raw;
    fn notex_d2d_original_free_layout(layout: Raw);
    fn notex_d2d_original_position(layout: Raw, x: f64, char_position: i32) -> usize;
    fn notex_d2d_original_x(layout: Raw, position: usize) -> f64;
    fn notex_d2d_original_intervals(layout: Raw, start: usize, end: usize, values: *mut f64, count: usize) -> usize;
}

/// What the tests of Direct2D need of a side besides what `Side` does for GDI.
trait Direct2dSide: Copy {
    fn factories(self) -> (ID2D1Factory1, IDWriteFactory1);
    fn surface_d2d(self) -> Box<dyn Surface>;
    fn font_d2d(self, fp: &FontParameters<'_>) -> PlatformFont;
    /// Smooth text as on the first monitor, with a gamma for ClearType.
    fn set_rendering_params(self, surface: &mut dyn Surface, gamma: Option<f32>);
}

impl Direct2dSide for Side {
    fn factories(self) -> (ID2D1Factory1, IDWriteFactory1) {
        match self {
            Self::Original => unsafe {
                assert_ne!(notex_d2d_original_load(), 0);
                let (d2d, dwrite) = (notex_d2d_original_factory(), notex_d2d_original_write_factory());
                (ID2D1Factory1::from_raw_borrowed(&d2d).unwrap().clone(), IDWriteFactory1::from_raw_borrowed(&dwrite).unwrap().clone())
            },
            Self::Port => {
                let direct2d = direct2d::load().expect("Direct2D");
                (direct2d.d2d, direct2d.dwrite)
            }
        }
    }

    fn surface_d2d(self) -> Box<dyn Surface> {
        match self {
            Self::Original => Box::new(Original(unsafe { notex_d2d_original_surface() })),
            Self::Port => surface_d2d::allocate(),
        }
    }

    fn font_d2d(self, fp: &FontParameters<'_>) -> PlatformFont {
        PlatformFont(match self {
            Self::Original => {
                unsafe { notex_d2d_original_load() };
                let (face_name, locale_name) = (CString::new(fp.face_name).unwrap(), CString::new(fp.locale_name).unwrap());
                Box::new(OriginalFont(unsafe {
                    notex_d2d_original_font(
                        face_name.as_ptr(),
                        fp.size,
                        fp.weight.0,
                        fp.italic.into(),
                        fp.extra_font_flag.0,
                        fp.technology.0,
                        fp.character_set.0,
                        locale_name.as_ptr(),
                        fp.stretch.0,
                    )
                }))
            }
            Self::Port => surface_d2d::font::allocate(fp),
        })
    }

    fn set_rendering_params(self, surface: &mut dyn Surface, gamma: Option<f32>) {
        let monitor = unsafe { MonitorFromPoint(ComPoint::default(), MONITOR_DEFAULTTOPRIMARY) };
        match self {
            Self::Original => unsafe {
                // What `ScintillaWin::UpdateRenderingParams` does
                let (_, dwrite) = self.factories();
                let params: IDWriteRenderingParams1 = dwrite.CreateMonitorRenderingParams(monitor).unwrap().cast().unwrap();
                let custom = gamma.map(|gamma| {
                    let contrast = (params.GetEnhancedContrast(), params.GetGrayscaleEnhancedContrast());
                    let how = (params.GetClearTypeLevel(), params.GetPixelGeometry(), params.GetRenderingMode());
                    dwrite.CreateCustomRenderingParams(gamma, contrast.0, contrast.1, how.0, how.1, how.2).unwrap()
                });
                notex_d2d_original_rendering_params(Original::of(surface), params.as_raw(), custom.as_ref().map_or(ptr::null_mut(), Interface::as_raw));
            },
            Self::Port => {
                let targets = WindowTargets::default();
                assert!(targets.update_rendering_params(monitor.0, &|| gamma));
                targets.set_rendering_params(surface);
            }
        }
    }
}

/// A font as `FontChoice` says, with what only DirectWrite looks at.
fn allocate_font(side: Side, choice: &FontChoice, locale: &str) -> PlatformFont {
    side.font_d2d(&FontParameters {
        face_name: choice.face_name.as_bytes(),
        size: choice.size,
        weight: FontWeight(choice.weight),
        italic: choice.italic,
        extra_font_flag: FontQuality(choice.quality),
        technology: Technology::DirectWrite,
        character_set: CharacterSet(choice.character_set),
        locale_name: locale.as_bytes(),
        stretch: FontStretch(choice.stretch),
    })
}

const LOCALES: [&str; 9] = ["ko-kr", "en-us", "ja-jp", "zh-cn", "zh-tw", "ar-sa", "", "/", "no such locale"];

/// The kind of render target that draws on a bitmap.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TargetKind {
    render: D2D1_RENDER_TARGET_TYPE,
    alpha: D2D1_ALPHA_MODE,
    dpi: f32,
}

impl TargetKind {
    /// As for `Technology::DirectWriteDC`.
    const WINDOW: Self = Self { render: D2D1_RENDER_TARGET_TYPE_DEFAULT, alpha: D2D1_ALPHA_MODE_IGNORE, dpi: 96.0 };
}

struct Target {
    target: ID2D1DCRenderTarget,
    canvas: Canvas,
}

impl Target {
    fn new(side: Side, kind: TargetKind, width: i32, height: i32) -> Self {
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: kind.render,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: kind.alpha },
            dpiX: kind.dpi,
            dpiY: kind.dpi,
            ..Default::default()
        };
        let target = unsafe { side.factories().0.CreateDCRenderTarget(&properties) }.unwrap();
        let canvas = Canvas::new(Pixels::Section(32, true), width, height);
        unsafe { target.BindDC(ComHdc(canvas.hdc), &ComRect { left: 0, top: 0, right: width, bottom: height }) }.unwrap();
        Self { target, canvas }
    }

    fn draw(&self, draw: impl FnOnce(Raw)) -> i32 {
        unsafe {
            self.target.BeginDraw();
            draw(self.target.as_raw());
            self.target.EndDraw(None, None).map_or_else(|error| error.code().0, |()| 0)
        }
    }
}

/// Whether the original makes an outline that Direct2D refuses, and draws it all the same.
/// After that Direct2D refuses the whole drawing.
fn spoils(op: &Op) -> bool {
    match op {
        Op::Stadium(rc, fill_stroke, ends) => {
            let round = !matches!(ends & 0xF, 1 | 2) || !matches!(ends & 0xF0, 0x10 | 0x20);
            let negative_radius = round && fill_stroke.stroke.width_f() > (rc.height() / 2.0) as f32;
            *ends != 0 && rc.width() >= rc.height() && negative_radius
        }
        _ => false,
    }
}

struct Generator {
    rng: Rng,
    width: f64,
    height: f64,
    code_page: i32,
    fonts: usize,
    clips: [i32; 4],
    /// The sizes of the pixmaps.
    pixmaps: [(f64, f64); 4],
    /// Whether numbers may be far too large or no numbers.
    wild: bool,
}

impl Generator {
    fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.rng.below(items.len())].clone()
    }

    fn coordinate(&mut self, size: f64) -> f64 {
        match self.rng.below(100) {
            0..=49 => self.rng.real(0.0, size),
            50..=74 => self.rng.range(0, size as i64) as f64,
            75..=84 => self.rng.fine(-2.0, size + 2.0),
            99 if self.wild => self.pick(&[f64::NAN, f64::INFINITY, -1e300, 1e300, 3e9, -3e9, 16_777_217.0, -0.0]),
            _ => self.rng.real(-size, size * 2.0),
        }
    }

    fn point(&mut self) -> Point {
        let x = self.coordinate(self.width);
        Point::new(x, self.coordinate(self.height))
    }

    fn rect(&mut self) -> PRectangle {
        let (a, b) = (self.point(), self.point());
        if self.rng.chance(30) {
            return PRectangle::new(a.x, a.y, a.x + self.rng.real(0.0, 12.0), a.y + self.rng.real(0.0, 12.0));
        }
        if self.rng.chance(3) {
            // The wrong way round
            return PRectangle::new(a.x, a.y, b.x, b.y);
        }
        PRectangle::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
    }

    fn colour(&mut self) -> ColourRGBA {
        let colour = self.rng.next() as u32;
        let alpha = if self.rng.chance(50) { 0xFF } else { colour >> 24 };
        ColourRGBA::with_alpha(ColourRGBA::new(colour as i32), alpha)
    }

    fn stroke(&mut self) -> Stroke {
        let colour = self.colour();
        let width = match self.rng.below(10) {
            0..=4 => 1.0,
            5 => self.pick(&[0.0, 0.49, 0.5, 1.5, 2.0, 3.0]),
            6 if self.wild => -1.0,
            _ => self.rng.real(0.0, 8.0),
        };
        Stroke::new(colour, width)
    }

    fn fill_stroke(&mut self) -> FillStroke {
        let stroke = self.stroke();
        let fill = if self.rng.chance(15) { stroke.colour } else { self.colour() };
        FillStroke { fill: Fill::new(fill), stroke }
    }

    fn points(&mut self) -> Vec<Point> {
        (0..self.pick(&[1, 2, 3, 3, 4, 5, 7])).map(|_| self.point()).collect()
    }

    fn text(&mut self, code_page: i32) -> Vec<u8> {
        random_text(&mut self.rng, code_page)
    }

    /// A pixmap other than where this is drawn.
    fn other(&mut self, on: usize) -> usize {
        loop {
            let other = self.rng.range(1, 3) as usize;
            if other != on {
                return other;
            }
        }
    }

    /// Without what `outlines_that_are_none_spoil_only_the_original` has.
    fn op(&mut self, on: usize) -> Op {
        loop {
            let op = self.any_op(on);
            if !spoils(&op) {
                return op;
            }
        }
    }

    fn any_op(&mut self, on: usize) -> Op {
        loop {
            return match self.rng.below(46) {
                0 | 1 => Op::Line(self.point(), self.point(), self.stroke()),
                2 | 3 => Op::PolyLine(self.points(), self.stroke()),
                4 | 5 => Op::Polygon(self.points(), self.fill_stroke()),
                6 | 7 => Op::RectangleDraw(self.rect(), self.fill_stroke()),
                8 => Op::RectangleFrame(self.rect(), self.stroke()),
                9 => Op::FillRectangle(self.rect(), Fill::new(self.colour())),
                10 => Op::FillRectangleAligned(self.rect(), Fill::new(self.colour())),
                11 | 12 => Op::RoundedRectangle(self.rect(), self.fill_stroke()),
                13 | 14 => {
                    let corner = self.pick(&[0.0, 0.0, 1.0, 2.0, 3.0, 4.9, 5.0, 8.0, 100.0]);
                    Op::AlphaRectangle(self.rect(), corner, self.fill_stroke())
                }
                15 | 16 => {
                    let mut stops: Vec<ColourStop> = (0..self.rng.range(1, 4)).map(|_| ColourStop::new(self.rng.real(0.0, 1.0), self.colour())).collect();
                    if self.rng.chance(80) {
                        stops.sort_by(|a, b| a.position.total_cmp(&b.position));
                    }
                    let options = self.pick(&[GradientOptions::LeftToRight, GradientOptions::TopToBottom]);
                    Op::Gradient(self.rect(), stops, options)
                }
                17 | 18 => {
                    let side = [1, 2, 7, 16, 33];
                    let (width, height) = (self.pick(&side), self.pick(&side));
                    Op::Image(self.rect(), width, height, self.rng.next())
                }
                19 | 20 => Op::Ellipse(self.rect(), self.fill_stroke()),
                21..=24 => {
                    let mut rc = self.rect();
                    if self.rng.chance(80) {
                        // Wide enough for its ends
                        rc.bottom = rc.top + (rc.right - rc.left) * self.rng.real(0.05, 1.0);
                    }
                    Op::Stadium(rc, self.fill_stroke(), self.pick(&[0, 1, 2, 0x10, 0x20, 0x11, 0x12, 0x21, 0x22, 0x33]))
                }
                25 | 26 => Op::Pattern(self.rect(), self.other(on)),
                27 | 28 => {
                    // From within the pixmap: what is around it depends on what else the
                    // system keeps there.
                    let slot = self.other(on);
                    let (width, height) = self.pixmaps[slot];
                    let mut rc = self.rect();
                    rc.right = rc.left + rc.width().clamp(0.0, width);
                    rc.bottom = rc.top + rc.height().clamp(0.0, height);
                    if rc.left.is_nan() || rc.top.is_nan() {
                        continue;
                    }
                    let from = Point::new(self.rng.real(0.0, width - rc.width()), self.rng.real(0.0, height - rc.height()));
                    Op::Copy(rc, from, slot)
                }
                29..=36 => {
                    let kind = self.rng.below(6) as i32;
                    let mut rc = self.rect();
                    if self.rng.chance(70) {
                        // Where it can be seen
                        rc.left = self.rng.real(-5.0, self.width / 2.0);
                        rc.right = rc.left + self.rng.real(0.0, self.width);
                    }
                    let ybase = if self.rng.chance(90) { self.rng.real(5.0, self.height) } else { self.coordinate(self.height) };
                    let text = self.text(if kind < 3 { self.code_page } else { UTF8 });
                    Op::Text { kind, rc, font: self.rng.below(self.fonts), ybase, text, fore: self.colour(), back: self.colour() }
                }
                37..=39 => {
                    self.clips[on] += 1;
                    Op::SetClip(self.rect())
                }
                40..=42 if self.clips[on] > 0 => {
                    self.clips[on] -= 1;
                    Op::PopClip
                }
                43 => Op::FlushDrawing,
                44 if on == 0 && self.rng.chance(30) => {
                    // Starting again removes the clips.
                    self.clips[0] = 0;
                    Op::Again(self.pick(&[0, 96, 120, 144, 192]))
                }
                45 => {
                    let slot = self.other(on);
                    self.clips[slot] = 0;
                    let (width, height) = (self.pick(&[1, 8, 40, 90]), self.pick(&[1, 8, 33, 60]));
                    self.pixmaps[slot] = (f64::from(width), f64::from(height));
                    Op::NewPixMap(slot, width, height)
                }
                _ => continue,
            };
        }
    }
}

struct Script {
    kind: TargetKind,
    width: i32,
    height: i32,
    code_page: i32,
    fonts: Vec<(FontChoice, &'static str)>,
    gamma: Option<Option<f32>>,
    ops: Vec<(usize, Op)>,
    seed: u64,
}

impl Script {
    fn new(seed: u64) -> Self {
        const SIZES: [(i32, i32); 5] = [(120, 80), (200, 60), (61, 97), (33, 150), (7, 5)];
        let mut rng = Rng::new(seed);
        let mut kind = TargetKind::WINDOW;
        if rng.chance(30) {
            kind.render = D2D1_RENDER_TARGET_TYPE_SOFTWARE;
        }
        if rng.chance(30) {
            kind.alpha = D2D1_ALPHA_MODE_PREMULTIPLIED;
        }
        if rng.chance(35) {
            kind.dpi = [120.0, 192.0, 288.0, 48.0][rng.below(4)];
        }
        let (width, height) = SIZES[rng.below(SIZES.len())];
        let code_page = if rng.chance(50) { UTF8 } else { CODE_PAGES[rng.below(CODE_PAGES.len())] };
        let fonts: Vec<_> = (0..3).map(|_| (random_font(&mut rng), LOCALES[rng.below(LOCALES.len())])).collect();
        let gamma = [None, Some(None), Some(Some(1.0)), Some(Some(1.4)), Some(Some(2.2))][rng.below(5)];
        let steps = rng.range(3, 16);
        let scale = f64::from(kind.dpi) / 96.0;
        let mut generator =
            Generator { wild: rng.chance(10), rng, width: f64::from(width) / scale, height: f64::from(height) / scale, code_page, fonts: fonts.len(), clips: [0; 4], pixmaps: [1.0, 2.0, 3.0, 4.0].map(|n| (20.0 * (n - 1.0), 10.0 * (n - 1.0))) };
        let mut ops = vec![(0, Op::Mode(SurfaceMode::new(code_page, false)))];
        // What is in a new pixmap before anything is drawn is anyone's guess.
        let add = |ops: &mut Vec<_>, generator: &mut Generator, on, op| {
            let new = if let Op::NewPixMap(slot, ..) = op { Some(slot) } else { None };
            if let Op::Pattern(_, slot) | Op::Copy(_, _, slot) = op {
                // As the editor does. Without it some of the drawing on the pixmap may come
                // before this and some after it.
                ops.push((slot, Op::FlushDrawing));
            }
            ops.push((on, op));
            if let Some(slot) = new {
                let fill = Fill::new(ColourRGBA::with_alpha(generator.colour(), 0xFF));
                ops.push((slot, Op::FillRectangle(PRectangle::new(-1.0, -1.0, 500.0, 500.0), fill)));
            }
        };
        for slot in 1..4 {
            add(&mut ops, &mut generator, 0, Op::NewPixMap(slot, 20 * slot as i32, 10 * slot as i32));
        }
        for _ in 0..steps {
            let on = if generator.rng.chance(75) { 0 } else { generator.rng.below(4) };
            let op = generator.op(on);
            add(&mut ops, &mut generator, on, op);
        }
        Self { kind, width, height, code_page, fonts, gamma, ops, seed }
    }

    /// Run the first steps: the result of `EndDraw`, the results of the calls and the pixels.
    fn run(&self, side: Side, steps: usize) -> (i32, Vec<f64>, Vec<u8>) {
        let target = Target::new(side, self.kind, self.width, self.height);
        target.canvas.fill_randomly(self.seed);
        let mut results = Vec::new();
        let code = target.draw(|sid| {
            let mut surface = side.surface_d2d();
            surface.init_drawing(sid, ptr::null_mut());
            if let Some(gamma) = self.gamma {
                side.set_rendering_params(&mut *surface, gamma);
            }
            let mut bench = Bench {
                surfaces: [Some(surface), None, None, None],
                fonts: self.fonts.iter().map(|(choice, locale)| allocate_font(side, choice, locale)).collect(),
                hdc: sid,
                side,
                code_page: self.code_page,
                results: Vec::new(),
            };
            for (on, op) in &self.ops[..steps] {
                bench.run(*on, op);
            }
            results = std::mem::take(&mut bench.results);
            for pixmap in &mut bench.surfaces[1..] {
                drop(pixmap.take());
            }
            bench.surface(0).release();
        });
        side.set_dpi(0);
        (code, results, target.canvas.read())
    }
}

/// Let both sides go on with a new factory. What the edges of some letters look like
/// depends on what else was drawn with the same one.
pub fn fresh_factory() {
    direct2d::release();
    let factory = direct2d::load().expect("Direct2D").d2d;
    unsafe { notex_d2d_original_replace_factory(factory.as_raw()) };
}

#[test]
fn drawing_matches_original() {
    let (mut drawn, mut repeated, mut again) = (0, 0, 0);
    for seed in seeds(600) {
        let script = Script::new(seed);
        let steps = script.ops.len();
        let mut original = script.run(Side::Original, steps);
        if seed % 4 == 0 {
            // The original has to repeat itself for a comparison to mean something.
            assert!(original == script.run(Side::Original, steps), "seed {seed}: the original draws something else the second time");
            repeated += 1;
        }
        let mut port = script.run(Side::Port, steps);
        for _ in 0..3 {
            if original == port {
                break;
            }
            fresh_factory();
            original = script.run(Side::Original, steps);
            fresh_factory();
            port = script.run(Side::Port, steps);
            again += 1;
        }
        if original != port {
            let at = (0..=steps).find(|&steps| script.run(Side::Original, steps) != script.run(Side::Port, steps)).unwrap_or(steps);
            let (a, b) = (script.run(Side::Original, at), script.run(Side::Port, at));
            let pixels = a.2.as_chunks::<4>().0.iter().zip(b.2.as_chunks::<4>().0).enumerate().filter(|(_, (a, b))| a != b);
            let first: Vec<_> = pixels.clone().take(5).map(|(i, pixels)| (i % script.width as usize, i / script.width as usize, pixels)).collect();
            panic!(
                "seed {seed}, {:?} {} x {}, code page {}, gamma {:?}: {at} steps, the last {:?}\nEndDraw {:#X} and {:#X}, {} other pixels {first:?}\n{:?}",
                script.kind,
                script.width,
                script.height,
                script.code_page,
                script.gamma,
                script.ops.get(at.wrapping_sub(1)),
                a.0,
                b.0,
                pixels.count(),
                script.fonts,
            );
        }
        assert_eq!(original.0, 0, "seed {seed}: Direct2D refuses to draw");
        drawn += 1;
    }
    eprintln!("{drawn} scripts drawn, {repeated} of them twice by the original and {again} again by both");
    assert!(again * 50 <= drawn);
}

/// An outline that Direct2D cannot make: the original draws it all the same, and then
/// Direct2D draws nothing at all. The port draws the rest.
#[test]
fn outlines_that_are_none_spoil_only_the_original() {
    let black = ColourRGBA::rgb(0, 0, 0);
    let fill_stroke = FillStroke::both(black, 3.0);
    for ends in [1, 2, 0x10, 0x20] {
        // Its stroke is wider than the radius of its round end.
        let op = Op::Stadium(PRectangle::new(1.0, 1.0, 20.0, 5.0), fill_stroke, ends);
        assert!(spoils(&op));
        let mut script = Script::new(0);
        script.ops = vec![(0, op), (0, Op::FillRectangle(PRectangle::new(0.0, 0.0, 500.0, 500.0), Fill::new(black)))];
        let [original, port] = SIDES.map(|side| script.run(side, 2));
        const D2DERR_WRONG_STATE: i32 = 0x8899_0001_u32 as i32;
        assert_eq!((original.0, port.0), (D2DERR_WRONG_STATE, 0), "{:?}", script.ops[0]);
        let is_black = |pixels: &[u8]| pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[..3] == [0; 3]);
        assert!(!is_black(&original.2) && is_black(&port.2));
    }
}

/// What both sides return for one font and one text, in the order of the calls.
fn measure(side: Side, surface: &mut dyn Surface, font: &PlatformFont, text: &[u8]) -> Vec<f64> {
    let font = Some(font as &dyn Font);
    let mut values = vec![surface.ascent(font), surface.descent(font), surface.internal_leading(font), surface.height(font), surface.average_char_width(font)];
    let mut positions = vec![f64::NAN; text.len()];
    surface.measure_widths(font, text, &mut positions);
    values.extend(written(&positions));
    positions.fill(f64::NAN);
    surface.measure_widths_utf8(font, text, &mut positions);
    values.extend(written(&positions));
    values.extend([surface.width_text(font, text), surface.width_text_utf8(font, text)]);
    if side == Side::Port {
        // What the layout threads of the editor use
        let measure = surface.thread_safe_measure().expect("measures in threads");
        let mut shared = vec![0.0; text.len()];
        measure.measure_widths_utf8_shared(font, text, &mut shared);
        assert_eq!(bits(&shared), bits(&positions));
    }
    values
}

/// The positions that a function wrote, and the last of them for those at the end that the
/// original leaves as they were.
fn written(positions: &[f64]) -> Vec<f64> {
    let count = positions.iter().position(|position| position.is_nan()).unwrap_or(positions.len());
    assert!(positions[count..].iter().all(|position| position.is_nan()));
    let last = count.checked_sub(1).map_or(0.0, |last| positions[last]);
    (0..positions.len()).map(|i| if i < count { positions[i] } else { last }).collect()
}

fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|value| value.to_bits()).collect()
}

/// Text in and not in the code page, some of which ends within a character.
#[test]
fn measuring_matches_original() {
    let mut texts = 0;
    for seed in seeds(400) {
        let mut rng = Rng::new(seed);
        let choice = random_font(&mut rng);
        let locale = LOCALES[rng.below(LOCALES.len())];
        let code_page = if rng.chance(40) { UTF8 } else { CODE_PAGES[rng.below(CODE_PAGES.len())] };
        let words: Vec<Vec<u8>> = (0..8)
            .map(|_| {
                let code_page = if rng.chance(50) { UTF8 } else { code_page };
                random_text(&mut rng, code_page)
            })
            .collect();
        let [original, port] = SIDES.map(|side| {
            let mut surface = side.surface_d2d();
            surface.init(ptr::null_mut());
            surface.set_mode(SurfaceMode::new(code_page, false));
            let font = allocate_font(side, &choice, locale);
            words.iter().map(|text| measure(side, &mut *surface, &font, text)).collect::<Vec<_>>()
        });
        for ((text, a), b) in words.iter().zip(&original).zip(&port) {
            assert_eq!(bits(a), bits(b), "seed {seed}, code page {code_page}, {choice:?} {locale:?}, {:?}\n{a:?}\n{b:?}", text.escape_ascii().to_string());
            texts += 1;
        }
    }
    eprintln!("{texts} texts");
}

/// Every face with every weight, width and slant, and every character set.
#[test]
fn fonts_match_original() {
    let mut fonts = 0;
    let mut different = std::collections::BTreeSet::new();
    let mut compare = |choice: &FontChoice, locale: &str| {
        let mut gdi_fonts = Vec::new();
        let [original, port] = SIDES.map(|side| {
            let mut surface = side.surface_d2d();
            surface.init(ptr::null_mut());
            surface.set_mode(SurfaceMode::new(0, false));
            let font = allocate_font(side, choice, locale);
            let character_set = match side {
                Side::Original => CharacterSet(unsafe { notex_gdi_original_character_set(original_font(Some(&font))) }),
                Side::Port => font.0.get_character_set(),
            };
            assert_eq!(character_set.0, choice.character_set);
            // For the window of the input method
            let h_fonts = match side {
                Side::Original => [unsafe { notex_gdi_original_hfont(original_font(Some(&font))) }; 2],
                Side::Port => [font.0.h_font(), font.0.duplicate().h_font()],
            };
            let properties = h_fonts.map(font_properties);
            assert!(properties[0] == properties[1]);
            gdi_fonts.push(properties);
            unsafe { DeleteObject(h_fonts[0]) };
            if side == Side::Port {
                unsafe { DeleteObject(h_fonts[1]) };
            }
            measure(side, &mut *surface, &font, "Aé한글 {fi} \u{1F600}".as_bytes())
        });
        assert_eq!(bits(&original), bits(&port), "{choice:?} {locale:?}\n{original:?}\n{port:?}");
        assert!(gdi_fonts[0] == gdi_fonts[1], "{choice:?}: another font for GDI");
        different.insert(bits(&original));
        fonts += 1;
    };
    for face_name in FACES {
        for weight in [0, 100, 350, 400, 600, 700, 900, 999, 1000] {
            for italic in [false, true] {
                compare(&FontChoice { weight, italic, ..FontChoice::plain(face_name, 13.0) }, "en-us");
            }
        }
        for stretch in 0..=10 {
            compare(&FontChoice { stretch, ..FontChoice::plain(face_name, 13.0) }, "en-us");
        }
        for character_set in [0, 1, 2, 77, 128, 129, 130, 134, 136, 161, 162, 163, 177, 178, 186, 204, 222, 238, 254, 255, 1000] {
            compare(&FontChoice { character_set, ..FontChoice::plain(face_name, 13.0) }, "en-us");
        }
        for size in [-5.0, 0.0, 0.01, 0.5, 1.0, 7.3, 72.0, 3000.0] {
            compare(&FontChoice::plain(face_name, size), "en-us");
        }
        for locale in LOCALES {
            compare(&FontChoice::plain(face_name, 13.0), locale);
        }
    }
    eprintln!("{fonts} fonts, {} different", different.len());
    assert!(different.len() > 200);
}

/// A line with a font and the width of a representation for each byte.
struct Line<'a> {
    text: &'a [u8],
    sizes: [f64; 4],
    fonts: Vec<&'a PlatformFont>,
    widths: &'a [f64],
}

impl IScreenLine for Line<'_> {
    fn text(&self) -> &[u8] {
        self.text
    }
    fn length(&self) -> usize {
        self.text.len()
    }
    fn representation_count(&self) -> usize {
        self.widths.iter().filter(|&&width| width > 0.0).count()
    }
    fn width(&self) -> f64 {
        self.sizes[0]
    }
    fn height(&self) -> f64 {
        self.sizes[1]
    }
    fn tab_width(&self) -> f64 {
        self.sizes[2]
    }
    fn tab_width_minimum_pixels(&self) -> f64 {
        self.sizes[3]
    }
    fn font_of_position(&self, position: usize) -> Option<&dyn Font> {
        Some(self.fonts[position])
    }
    fn representation_width(&self, position: usize) -> f64 {
        self.widths[position]
    }
    fn tab_position_after(&self, x_position: f64) -> f64 {
        (((x_position + self.sizes[3]) / self.sizes[2]).floor() + 1.0) * self.sizes[2]
    }
}

/// A layout of the original.
struct OriginalLayout(Raw);

impl IScreenLineLayout for OriginalLayout {
    fn position_from_x(&mut self, x_distance: f64, char_position: bool) -> usize {
        unsafe { notex_d2d_original_position(self.0, x_distance, char_position.into()) }
    }
    fn x_from_position(&mut self, caret_position: usize) -> f64 {
        unsafe { notex_d2d_original_x(self.0, caret_position) }
    }
    fn find_range_intervals(&mut self, start: usize, end: usize) -> Vec<Interval> {
        let mut values = [0.0; 256];
        let count = unsafe { notex_d2d_original_intervals(self.0, start, end, values.as_mut_ptr(), values.len() / 2) };
        assert!(count <= values.len() / 2);
        values[..count * 2].as_chunks::<2>().0.iter().map(|&[left, right]| Interval::new(left, right)).collect()
    }
}

impl Drop for OriginalLayout {
    fn drop(&mut self) {
        unsafe { notex_d2d_original_free_layout(self.0) };
    }
}

fn lay_out(side: Side, surface: &mut dyn Surface, line: &Line<'_>) -> Box<dyn IScreenLineLayout> {
    match side {
        Side::Original => {
            let fonts: Vec<Raw> = line.fonts.iter().map(|font| original_font(Some(*font))).collect();
            let text = line.text;
            Box::new(OriginalLayout(unsafe {
                notex_d2d_original_layout(Original::of(surface), text.as_ptr(), text.len(), line.sizes.as_ptr(), fonts.as_ptr(), line.widths.as_ptr())
            }))
        }
        Side::Port => surface.layout(line).expect("a layout"),
    }
}

/// Lines with text in both directions, tabs, representations and several fonts: which
/// position is where, and where each is.
#[test]
fn layouts_match_original() {
    const PIECES: [&str; 18] = [
        "one ", "\t", "שלום ", "عربية ", "123 ", "(", ")", "한글", "漢字", "e\u{301}", "😀", "👍🏽", "\u{1}", "fi", " ", "ไทย", "\u{202E}abc\u{202C}", "\u{2028}",
    ];
    let (mut lines, mut split) = (0, 0);
    for seed in seeds(400) {
        let mut rng = Rng::new(seed);
        let mut choices: Vec<_> = (0..3).map(|_| (random_font(&mut rng), LOCALES[rng.below(LOCALES.len())])).collect();
        for (choice, _) in &mut choices {
            // There is no text format of size 0, and the original uses the null pointer.
            choice.size = choice.size.max(1.0);
        }
        let text: String = (0..rng.below(12)).map(|_| PIECES[rng.below(PIECES.len())]).collect();
        let text = text.as_bytes();
        let sizes = [if rng.chance(80) { 10_000.0 } else { rng.real(0.0, 300.0) }, rng.real(5.0, 40.0), rng.real(8.0, 60.0), rng.real(1.0, 8.0)];
        let mut widths = vec![0.0; text.len()];
        let mut font_of = vec![0; text.len()];
        let mut font = 0;
        for (i, &byte) in text.iter().enumerate() {
            // The start of a character
            if byte & 0xC0 != 0x80 {
                if rng.chance(30) {
                    font = rng.below(choices.len());
                }
                if byte < b' ' && byte != b'\t' || rng.chance(4) {
                    widths[i] = rng.real(1.0, 40.0);
                }
            }
            font_of[i] = font;
        }
        let mut pieces = 0;
        let [original, port] = SIDES.map(|side| {
            let mut surface = side.surface_d2d();
            surface.init(ptr::null_mut());
            surface.set_mode(SurfaceMode::new(UTF8, seed % 2 == 0));
            let fonts: Vec<PlatformFont> = choices.iter().map(|(choice, locale)| allocate_font(side, choice, locale)).collect();
            let line = Line { text, sizes, fonts: font_of.iter().map(|&font| &fonts[font]).collect(), widths: &widths };
            let mut layout = lay_out(side, &mut *surface, &line);
            drop(line);
            // The layout outlives what it is made of.
            drop((fonts, surface));
            let mut rng = Rng::new(seed ^ 0x55);
            let mut values = Vec::new();
            pieces = 0;
            for position in 0..=text.len() {
                values.push(layout.x_from_position(position));
            }
            for _ in 0..40 {
                let x = if rng.chance(90) { rng.real(-10.0, 400.0) } else { rng.real(-1e5, 1e5) };
                for char_position in [false, true] {
                    values.push(layout.position_from_x(x, char_position) as f64);
                }
            }
            for _ in 0..12 {
                let (a, b) = (rng.below(text.len() + 1), rng.below(text.len() + 1));
                let intervals = layout.find_range_intervals(a, b);
                values.push(intervals.len() as f64);
                pieces = pieces.max(intervals.len());
                values.extend(intervals.iter().flat_map(|interval| [interval.left, interval.right]));
            }
            values
        });
        assert_eq!(bits(&original), bits(&port), "seed {seed}, {choices:?}, {sizes:?}, {:?}, {widths:?}\n{original:?}\n{port:?}", String::from_utf8_lossy(text));
        lines += usize::from(!text.is_empty());
        split += usize::from(pieces > 2);
    }
    eprintln!("{lines} lines, {split} with ranges of more than two pieces");
    assert!(split * 10 > lines);
}

/// How often a COM object is held, with this reference left out.
pub fn references(object: &impl Interface) -> u32 {
    let unknown: IUnknown = object.cast().unwrap();
    let raw = unknown.into_raw();
    unsafe {
        let vtable = *raw.cast::<*const windows::core::IUnknown_Vtbl>();
        ((*vtable).Release)(raw) - 1
    }
}

/// Everything that is made is released: the factories are held as often as before.
#[test]
fn nothing_holds_the_factories_afterwards() {
    for side in SIDES {
        let (d2d, dwrite) = side.factories();
        let run = |seeds: std::ops::Range<u64>| {
            for seed in seeds {
                let script = Script::new(seed);
                script.run(side, script.ops.len());
            }
            (references(&d2d), references(&dwrite))
        };
        // What is made once is there by now.
        let before = run(0..40);
        let after = run(40..120);
        eprintln!("{side:?}: {before:?} references before and {after:?} after");
        if side == Side::Port {
            assert_eq!(before, after);
        }
    }
}

/// What a layout does with the collection of the fonts of its formats, which the original
/// never releases.
#[test]
fn layouts_release_the_font_collection() {
    let collection = |side: Side| {
        let (_, dwrite) = side.factories();
        let mut collection = None;
        unsafe { dwrite.GetSystemFontCollection(&mut collection, false) }.unwrap();
        collection.unwrap()
    };
    let grown = SIDES.map(|side| {
        let text = b"several characters";
        let mut surface = side.surface_d2d();
        surface.init(ptr::null_mut());
        let font = allocate_font(side, &FontChoice::plain("Consolas", 13.0), "en-us");
        let widths = [0.0; 18];
        let held = collection(side);
        let mut counts = Vec::new();
        for _ in 0..21 {
            let line = Line { text, sizes: [1000.0, 20.0, 30.0, 2.0], fonts: vec![&font; text.len()], widths: &widths };
            drop(lay_out(side, &mut *surface, &line));
            counts.push(references(&held));
        }
        counts[20] - counts[0]
    });
    eprintln!("references to the font collection that 20 layouts of 18 characters leave: {grown:?}");
    assert_eq!(grown[1], 0);
}

/// How long the same drawing and measuring takes on both sides. Not run by itself.
#[test]
#[ignore = "measures the speed"]
fn speed_against_original() {
    let choice = FontChoice::plain("Consolas", 13.0);
    let words = b"let value = compute(index, 42); // a comment";
    let mut times = vec![[f64::MAX; 2]; 4];
    let names = ["measure", "draw text", "draw shapes", "allocate fonts"];
    for _ in 0..7 {
        for (column, side) in SIDES.into_iter().enumerate() {
            let target = Target::new(side, TargetKind::WINDOW, 800, 600);
            let font = allocate_font(side, &choice, "en-us");
            let mut surface = side.surface_d2d();
            let mut time = |row: usize, work: &mut dyn FnMut()| {
                let start = Instant::now();
                work();
                times[row][column] = times[row][column].min(start.elapsed().as_secs_f64() * 1e3);
            };
            let black = ColourRGBA::rgb(0, 0, 0);
            target.draw(|sid| {
                surface.init_drawing(sid, ptr::null_mut());
                surface.set_mode(SurfaceMode::new(UTF8, false));
                side.set_rendering_params(&mut *surface, None);
                let mut positions = vec![0.0; words.len()];
                time(0, &mut || (0..3000).for_each(|_| surface.measure_widths(Some(&font), words, &mut positions)));
                let rc = PRectangle::new(0.0, 0.0, 700.0, 20.0);
                time(1, &mut || (0..3000).for_each(|_| surface.draw_text_transparent_utf8(rc, Some(&font), 15.0, words, black)));
                time(2, &mut || {
                    for i in 0..5000 {
                        let rc = PRectangle::new(f64::from(i % 700), 10.0, f64::from(i % 700) + 20.0, 25.0);
                        surface.fill_rectangle(rc, Fill::new(black));
                        surface.rounded_rectangle(rc, FillStroke::both(black, 1.0));
                        surface.line_draw(Point::new(rc.left, 30.0), Point::new(rc.right, 30.0), Stroke::new(black, 1.0));
                    }
                });
                surface.release();
            });
            time(3, &mut || (0..2000).for_each(|_| drop(allocate_font(side, &choice, "en-us"))));
        }
    }
    for (name, [original, port]) in names.iter().zip(&times) {
        eprintln!("{name}: {original:.2} ms and {port:.2} ms");
    }
}
