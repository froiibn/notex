//! Tests of the Direct2D surface by itself, on bitmaps in memory. How it compares with the
//! original is in `tests/sci_surface_d2d_oracle_reference.rs`.

use std::ptr;

use windows::Win32::Graphics::Direct2D::D2D1_TEXT_ANTIALIAS_MODE_ALIASED;
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{DeleteObject, GdiFlush, GetObjectW, MonitorFromPoint, LOGFONTW, MONITOR_DEFAULTTOPRIMARY};

use super::targets::{create_bitmap_target, BitmapTarget, WindowTargets};
use super::*;
use crate::sci::scintilla_types::{CharacterSet, FontStretch, FontWeight, Technology};
use crate::sci::surface::FontParameters;
use crate::sci::win32::bitmap::GdiBitMap;
use crate::sci::win32::scintilla_win::seam::{DrawResult, RenderTargets, TargetRequest};
use crate::sci::win32::test_support::{override_dpi, DpiOverride};
use crate::sci::win32::{font_win, surface_gdi, DcTarget, PlatformFont};

const WHITE: u32 = 0xFFFF_FFFF;
const RED: ColourRGBA = ColourRGBA::rgb(0xFF, 0, 0);
const BLUE: ColourRGBA = ColourRGBA::rgb(0, 0, 0xFF);

/// A white bitmap with a target that draws on it.
struct Canvas {
    target: BitmapTarget,
    bitmap: GdiBitMap,
    width: usize,
    height: usize,
}

impl Canvas {
    fn new(width: usize, height: usize, dpi: f32) -> Self {
        let mut bitmap = GdiBitMap::default();
        bitmap.create(ptr::null_mut(), width as i32, -(height as i32));
        assert!(bitmap.is_valid());
        unsafe { std::slice::from_raw_parts_mut(bitmap.pixels(), width * height) }.fill(WHITE);
        let target = create_bitmap_target(dpi).expect("Direct2D");
        assert!(target.bind_dc(bitmap.dc(), &RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 }));
        Self { target, bitmap, width, height }
    }

    /// Whether Direct2D did all of it.
    fn draw(&self, draw: impl FnOnce(&mut dyn Surface)) -> bool {
        self.target.begin_draw();
        let mut surface = allocate();
        surface.init_drawing(self.target.surface_id(), ptr::null_mut());
        surface.set_mode(SurfaceMode::new(65001, false));
        draw(&mut *surface);
        drop(surface);
        self.target.end_draw()
    }

    fn pixel(&self, x: usize, y: usize) -> u32 {
        self.pixels()[y * self.width + x]
    }

    fn pixels(&self) -> Vec<u32> {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.bitmap.pixels(), self.width * self.height).to_vec()
        }
    }

    fn is_white(&self) -> bool {
        self.pixels().iter().all(|&pixel| pixel == WHITE)
    }
}

const fn parameters(face_name: &[u8]) -> FontParameters<'_> {
    FontParameters {
        face_name,
        size: 13.0,
        weight: FontWeight(400),
        italic: false,
        extra_font_flag: FontQuality::QualityDefault,
        technology: Technology::DirectWrite,
        character_set: CharacterSet::Default,
        locale_name: b"en-us",
        stretch: FontStretch::Normal,
    }
}

fn consolas() -> PlatformFont {
    PlatformFont(font::allocate(&parameters(b"Consolas")))
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PRectangle {
    PRectangle::new(left.into(), top.into(), right.into(), bottom.into())
}

#[test]
fn a_surface_without_a_target_measures_and_draws_nothing() {
    let font = consolas();
    let mut surface = allocate();
    surface.init(ptr::null_mut());
    assert!(!surface.initialised());
    assert!(surface.width_text(Some(&font), b"text") > 10.0);
    let fill_stroke = FillStroke::both(RED, 1.0);
    let rc = rect(0, 0, 5, 5);
    surface.line_draw(Point::new(0.0, 0.0), Point::new(5.0, 5.0), fill_stroke.stroke);
    surface.polygon(&[Point::new(0.0, 0.0), Point::new(5.0, 5.0), Point::new(0.0, 5.0)], fill_stroke);
    surface.rounded_rectangle(rc, fill_stroke);
    surface.draw_rgba_image(rc, 1, 1, &[255; 4]);
    surface.draw_text_no_clip(rc, Some(&font), 4.0, b"text", RED, BLUE);
    surface.set_clip(rc);
    surface.pop_clip();
    surface.flush_drawing();
    let mut pixmap = surface.allocate_pix_map(4, 4);
    assert!(!pixmap.initialised());
    surface.copy(rc, Point::new(0.0, 0.0), &mut *pixmap);
    surface.fill_rectangle_pattern(rc, &mut *pixmap);
    surface.release();
}

#[test]
fn shapes_are_where_they_should_be() {
    let canvas = Canvas::new(30, 20, 96.0);
    assert!(canvas.draw(|surface| {
        assert!(surface.initialised());
        assert_eq!(surface.pixel_divisions(), 1);
        surface.fill_rectangle(rect(1, 1, 4, 3), Fill::new(RED));
        surface.fill_rectangle_aligned(PRectangle::new(5.6, 1.2, 7.4, 2.9), Fill::new(BLUE));
        surface.rectangle_draw(rect(10, 4, 15, 8), FillStroke { fill: Fill::new(RED), stroke: Stroke::new(BLUE, 1.0) });
        surface.fill_rectangle(rect(20, 10, 22, 12), Fill::new(ColourRGBA::with_alpha(RED, 0x80)));
    }));
    let at = |x, y| canvas.pixel(x, y) & 0xFF_FFFF;
    assert_eq!([at(0, 1), at(1, 1), at(3, 2), at(4, 2), at(3, 3)], [0xFF_FFFF, 0xFF_0000, 0xFF_0000, 0xFF_FFFF, 0xFF_FFFF]);
    assert_eq!([5, 6, 7].map(|x| at(x, 1)), [0xFF_FFFF, 0xFF, 0xFF_FFFF]);
    assert_eq!([10, 11, 14, 15].map(|x| at(x, 5)), [0xFF, 0xFF_0000, 0xFF, 0xFF_FFFF]);
    assert_eq!(at(20, 10), 0xFF_7F7F);
}

#[test]
fn units_are_larger_on_a_dense_target() {
    let canvas = Canvas::new(20, 20, 192.0);
    assert!(canvas.draw(|surface| {
        assert_eq!(surface.pixel_divisions(), 2);
        surface.fill_rectangle_aligned(PRectangle::new(1.6, 1.0, 3.4, 2.0), Fill::new(RED));
    }));
    let row: Vec<bool> = (0..20).map(|x| canvas.pixel(x, 2) != WHITE).collect();
    assert_eq!(row.iter().position(|&red| red), Some(3));
    assert_eq!(row.iter().filter(|&&red| red).count(), 4);
}

#[test]
fn clips_end_with_the_surface() {
    let canvas = Canvas::new(20, 10, 96.0);
    assert!(canvas.draw(|surface| {
        // One too many
        surface.pop_clip();
        surface.set_clip(rect(0, 0, 10, 10));
        surface.set_clip(rect(5, 0, 20, 10));
        surface.fill_rectangle(rect(0, 0, 20, 10), Fill::new(RED));
        surface.pop_clip();
        surface.fill_rectangle(rect(0, 0, 20, 1), Fill::new(BLUE));
        // The other clip is still there.
    }));
    let at = |x, y| canvas.pixel(x, y) & 0xFF_FFFF;
    assert_eq!([at(4, 5), at(5, 5), at(9, 5), at(10, 5)], [0xFF_FFFF, 0xFF_0000, 0xFF_0000, 0xFF_FFFF]);
    assert_eq!([at(0, 0), at(9, 0), at(10, 0)], [0xFF, 0xFF, 0xFF_FFFF]);
    assert!(canvas.draw(|surface| surface.fill_rectangle(rect(15, 5, 16, 6), Fill::new(RED))), "nothing is left clipped");
    assert_eq!(canvas.pixel(15, 5) & 0xFF_FFFF, 0xFF_0000);
}

#[test]
fn pixmaps_are_copied_and_repeated() {
    let canvas = Canvas::new(30, 10, 96.0);
    assert!(canvas.draw(|surface| {
        let mut pixmap = surface.allocate_pix_map(4, 4);
        assert!(pixmap.initialised());
        pixmap.fill_rectangle(rect(0, 0, 2, 4), Fill::new(RED));
        pixmap.fill_rectangle(rect(2, 0, 4, 4), Fill::new(BLUE));
        pixmap.flush_drawing();
        surface.copy(rect(1, 0, 3, 4), Point::new(1.0, 0.0), &mut *pixmap);
        surface.fill_rectangle_pattern(rect(8, 0, 16, 4), &mut *pixmap);
        // Only pixmaps have something to copy, and only those of Direct2D.
        let mut other = allocate();
        surface.copy(rect(0, 5, 30, 10), Point::new(0.0, 0.0), &mut *other);
        let mut gdi = surface_gdi::allocate();
        surface.copy(rect(0, 5, 30, 10), Point::new(0.0, 0.0), &mut *gdi);
        surface.fill_rectangle_pattern(rect(0, 5, 30, 10), &mut *gdi);
    }));
    let at = |x, y| canvas.pixel(x, y) & 0xFF_FFFF;
    assert_eq!([0, 1, 2, 3].map(|x| at(x, 1)), [0xFF_FFFF, 0xFF_0000, 0xFF, 0xFF_FFFF]);
    assert_eq!([8, 9, 10, 11, 12].map(|x| at(x, 1)), [0xFF_0000, 0xFF_0000, 0xFF, 0xFF, 0xFF_0000]);
    assert!((0..30).all(|x| at(x, 6) == 0xFF_FFFF));
}

#[test]
fn images_need_all_their_pixels() {
    let canvas = Canvas::new(8, 8, 96.0);
    let red = [0xFF, 0, 0, 0xFF].repeat(16);
    assert!(canvas.draw(|surface| {
        surface.draw_rgba_image(rect(0, 0, 8, 8), 4, 4, &red[..63]);
        surface.draw_rgba_image(rect(0, 0, 8, 8), 0, 4, &red);
        surface.draw_rgba_image(rect(0, 0, 8, 8), -4, -4, &red);
        surface.draw_rgba_image(rect(0, 0, 8, 8), i32::MAX, i32::MAX, &red);
    }));
    assert!(canvas.is_white());
    assert!(canvas.draw(|surface| surface.draw_rgba_image(rect(0, 0, 8, 8), 4, 4, &red)));
    // In the middle
    assert_eq!([(1, 4), (3, 3), (4, 4), (6, 4)].map(|(x, y)| canvas.pixel(x, y) & 0xFF_FFFF), [0xFF_FFFF, 0xFF_0000, 0xFF_0000, 0xFF_FFFF]);
}

#[test]
fn a_shape_that_is_none_does_not_spoil_the_others() {
    let canvas = Canvas::new(20, 8, 96.0);
    assert!(canvas.draw(|surface| {
        // The stroke is wider than the radius of the round end.
        surface.stadium(rect(0, 0, 20, 4), FillStroke::both(RED, 3.0), Ends(0x1));
        surface.polygon(&[], FillStroke::both(RED, 1.0));
        surface.fill_rectangle(rect(0, 0, 1, 1), Fill::new(BLUE));
    }));
    assert_eq!(canvas.pixel(0, 0) & 0xFF_FFFF, 0xFF);
    assert_eq!(canvas.pixel(10, 2), WHITE);
}

#[test]
fn text_is_drawn_and_measured() {
    let font = consolas();
    let canvas = Canvas::new(60, 20, 96.0);
    assert!(canvas.draw(|surface| {
        surface.draw_text_transparent(rect(0, 0, 60, 20), Some(&font), 15.0, b"   ", RED);
    }));
    assert!(canvas.is_white(), "spaces are not drawn");
    assert!(canvas.draw(|surface| surface.draw_text_clipped_utf8(rect(0, 0, 10, 20), Some(&font), 15.0, b"MMMM", RED, BLUE)));
    assert!((0..20).flat_map(|y| (10..60).map(move |x| (x, y))).all(|(x, y)| canvas.pixel(x, y) == WHITE), "clipped");
    assert_eq!(canvas.pixel(0, 0) & 0xFF_FFFF, 0xFF, "the background");

    let mut surface = allocate();
    surface.init(ptr::null_mut());
    surface.set_mode(SurfaceMode::new(65001, false));
    // One, two, three and four bytes
    let text = "aé한😀".as_bytes();
    let mut positions = [-1.0; 10];
    surface.measure_widths(Some(&font), text, &mut positions);
    let character = positions[0];
    assert!(character > 5.0);
    assert_eq!(positions[1], positions[2]);
    assert!((positions[1] - 2.0 * character).abs() < 0.01);
    assert!(positions[3] > positions[2] && positions[3] == positions[5]);
    assert!(positions[6] > positions[5] && positions[6] == positions[9]);
    assert!((positions[9] - surface.width_text(Some(&font), text)).abs() < 0.01);
    assert!((surface.average_char_width(Some(&font)) - character).abs() < 0.01);
    assert!(surface.ascent(Some(&font)) > surface.descent(Some(&font)));
    // Text that ends within a character
    surface.set_mode(SurfaceMode::new(949, false));
    let korean = PlatformFont(font::allocate(&FontParameters { character_set: CharacterSet::Hangul, ..parameters(b"Malgun Gothic") }));
    for text in [&b"a\xC7\xD1\xC7"[..], b"\xC7", b""] {
        let mut positions = vec![-1.0; text.len()];
        surface.measure_widths(Some(&korean), text, &mut positions);
        assert!(positions.iter().all(|&position| position > 0.0) && positions.is_sorted(), "{positions:?}");
    }
}

#[test]
fn every_target_is_told_how_to_smooth_text() {
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
    let targets = WindowTargets::default();
    assert!(targets.update_rendering_params(monitor, &|| None));
    let font = PlatformFont(font::allocate(&FontParameters { extra_font_flag: FontQuality::QualityNonAntialiased, ..parameters(b"Consolas") }));
    let draw = |surface: &mut dyn Surface| {
        surface.draw_text_transparent(rect(0, 0, 60, 20), Some(&font), 15.0, b"text", RED);
        unsafe { SurfaceD2d::from_surface(surface).unwrap().target.as_ref().unwrap().GetTextAntialiasMode() }
    };
    let mut surface = allocate();
    targets.set_rendering_params(&mut *surface);
    // The same surface on one target after the other
    for canvas in [Canvas::new(60, 20, 96.0), Canvas::new(60, 20, 96.0)] {
        canvas.target.begin_draw();
        surface.init_drawing(canvas.target.surface_id(), ptr::null_mut());
        assert_eq!(draw(&mut *surface), D2D1_TEXT_ANTIALIAS_MODE_ALIASED);
        assert_eq!(draw(&mut *surface.allocate_pix_map(60, 20)), D2D1_TEXT_ANTIALIAS_MODE_ALIASED, "a pixmap");
        surface.release();
        assert!(canvas.target.end_draw());
    }
}

#[test]
fn a_font_of_another_platform_has_no_size() {
    let gdi = PlatformFont(surface_gdi::font::allocate(&FontParameters { technology: Technology::Default, ..parameters(b"Consolas") }));
    let canvas = Canvas::new(20, 20, 96.0);
    for font in [None, Some(&gdi as &dyn Font)] {
        assert!(canvas.draw(|surface| {
            let mut positions = [-1.0; 2];
            surface.measure_widths(font, b"ab", &mut positions);
            assert_eq!(positions, [0.0; 2]);
            assert_eq!([surface.width_text(font, b"ab"), surface.ascent(font), surface.height(font), surface.average_char_width(font)], [0.0; 4]);
            surface.draw_text_no_clip(rect(0, 0, 20, 20), font, 15.0, b"ab", RED, BLUE);
        }));
    }
    assert!(canvas.is_white());
}

#[test]
fn a_font_has_a_gdi_font_of_the_same_kind() {
    let allocated = PlatformFont(font::allocate(&FontParameters { weight: FontWeight(700), italic: true, size: 17.6, ..parameters(b"Arial") }));
    let duplicate = PlatformFont(allocated.0.duplicate());
    for font in [&allocated, &duplicate] {
        let font = font_win(Some(font)).unwrap();
        assert_eq!(font.get_character_set(), CharacterSet::Default);
        let h_font = font.h_font();
        let mut lf = LOGFONTW::default();
        unsafe {
            assert_ne!(GetObjectW(h_font, size_of::<LOGFONTW>() as i32, (&raw mut lf).cast()), 0);
            DeleteObject(h_font);
        }
        assert_eq!((lf.lfWeight, lf.lfItalic, lf.lfHeight), (700, 1, -17));
        assert_eq!(String::from_utf16_lossy(&lf.lfFaceName[..6]), "Arial\0");
    }
}

/// A line in one font.
struct Line<'a>(&'a [u8], &'a PlatformFont);

impl IScreenLine for Line<'_> {
    fn text(&self) -> &[u8] {
        self.0
    }
    fn length(&self) -> usize {
        self.0.len()
    }
    fn representation_count(&self) -> usize {
        0
    }
    fn width(&self) -> XYPosition {
        1000.0
    }
    fn height(&self) -> XYPosition {
        20.0
    }
    fn tab_width(&self) -> XYPosition {
        50.0
    }
    fn tab_width_minimum_pixels(&self) -> XYPosition {
        2.0
    }
    fn font_of_position(&self, _position: usize) -> Option<&dyn Font> {
        Some(self.1)
    }
    fn representation_width(&self, position: usize) -> XYPosition {
        if self.0[position] == 1 { 30.0 } else { 0.0 }
    }
    fn tab_position_after(&self, _x_position: XYPosition) -> XYPosition {
        50.0
    }
}

#[test]
fn a_line_is_laid_out_in_both_directions() {
    let font = consolas();
    let mut surface = allocate();
    let mut lay_out = |text: &str| surface.layout(&Line(text.as_bytes(), &font)).unwrap();

    let mut empty = lay_out("");
    assert_eq!((empty.x_from_position(3), empty.position_from_x(10.0, false), empty.find_range_intervals(0, 1).len()), (0.0, 0, 0));

    // A tab up to 50 and a representation of 30
    let mut layout = lay_out("a\tb\u{1}c");
    let x: Vec<f64> = (0..=5).map(|position| layout.x_from_position(position)).collect();
    assert_eq!((x[0], x[2]), (0.0, 50.0));
    assert!((x[4] - x[3] - 30.0).abs() < 0.01 && x[5] > x[4], "{x:?}");
    assert_eq!(layout.x_from_position(100), x[5], "after the end");
    assert_eq!((layout.position_from_x(45.0, true), layout.position_from_x(45.0, false)), (1, 2));

    // The last letter of the Hebrew word is at its left.
    let text = "ab שלום";
    let mut layout = lay_out(text);
    assert!(layout.x_from_position(3) > layout.x_from_position(9));
    let intervals = layout.find_range_intervals(0, 5);
    assert_eq!(intervals.len(), 2, "{intervals:?}");
    assert!(layout.find_range_intervals(4, 4).is_empty());
}

#[test]
fn the_libraries_can_be_used_after_release() {
    let font = consolas();
    let before = font_win(Some(&font)).unwrap().h_font();
    direct2d::release();
    let mut surface = allocate();
    surface.init(ptr::null_mut());
    assert!(surface.width_text(Some(&font), b"text") > 10.0, "a font from before");
    assert!(direct2d::load().is_some());
    assert!(surface.width_text(Some(&consolas()), b"text") > 10.0);
    unsafe { DeleteObject(before) };
}

#[test]
fn a_window_draws_on_the_context_it_is_bound_to() {
    override_dpi(DpiOverride { window_dpi: 0, scale_percent: 0, missing: 0 });
    let targets = WindowTargets::default();
    assert!(targets.load());
    assert!(!targets.has_rendering_params());
    assert!(targets.target().is_none());
    assert!(targets.bind_dc(ptr::null_mut(), &RECT::default()), "nothing to bind");
    targets.create(TargetRequest::DeviceContextOfGdi);
    assert!(!targets.has_window_target() && !targets.has_swap_chain_target() && !targets.has_swap_chain());
    assert!(!targets.present() && !targets.resize_window_target(5, 5) && !targets.resize_swap_chain(ptr::null_mut()));

    let canvas = Canvas::new(8, 8, 96.0);
    assert!(targets.bind_dc(canvas.bitmap.dc(), &RECT { left: 0, top: 0, right: 8, bottom: 8 }));
    let target = targets.target().unwrap();
    target.begin_draw();
    let mut surface = allocate();
    surface.init_drawing(target.surface_id(), ptr::null_mut());
    targets.set_rendering_params(&mut *surface);
    // The window may let go of its target while it is drawn on.
    targets.release();
    assert!(targets.target().is_none());
    surface.fill_rectangle(rect(0, 0, 8, 8), Fill::new(RED));
    surface.release();
    assert!(target.end_draw() == DrawResult::Finished);
    assert_eq!(canvas.pixel(4, 4) & 0xFF_FFFF, 0xFF_0000);
}
