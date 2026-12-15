//! Tests of the GDI surface by itself, on bitmaps in memory. It was compared with the
//! original until the C++ was deleted.

use std::ptr;

use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateEnhMetaFileW, CloseEnhMetaFile, DeleteDC, DeleteEnhMetaFile, DeleteObject, GdiFlush, GetBkMode, GetCurrentObject, GetObjectW, ANTIALIASED_QUALITY,
    CLEARTYPE_QUALITY, DEFAULT_QUALITY, HDC, LOGFONTW, NONANTIALIASED_QUALITY, OBJ_BRUSH, OBJ_FONT, OBJ_PEN, OPAQUE,
};

use super::font::log_font;
use super::*;
use crate::sci::scintilla_types::{CharacterSet, FontQuality, FontStretch, FontWeight, Technology};
use crate::sci::surface::FontParameters;
use crate::sci::win32::bitmap::GdiBitMap;
use crate::sci::win32::test_support::{override_dpi, DpiOverride};
use crate::sci::win32::PlatformFont;

const WHITE: u32 = 0xFF_FFFF;
const RED: ColourRGBA = ColourRGBA::rgb(0xFF, 0, 0);
const BLUE: ColourRGBA = ColourRGBA::rgb(0, 0, 0xFF);

/// A white bitmap with a surface that draws on it.
struct Canvas {
    surface: Box<dyn Surface>,
    bitmap: GdiBitMap,
    width: usize,
    height: usize,
}

impl Canvas {
    fn new(width: usize, height: usize) -> Self {
        let mut bitmap = GdiBitMap::default();
        bitmap.create(ptr::null_mut(), width as i32, -(height as i32));
        assert!(bitmap.is_valid());
        unsafe { std::slice::from_raw_parts_mut(bitmap.pixels(), width * height) }.fill(WHITE);
        let mut surface = allocate();
        surface.init_drawing(bitmap.dc(), ptr::null_mut());
        surface.set_mode(SurfaceMode::new(text::UTF8, false));
        Self { surface, bitmap, width, height }
    }

    /// The pixels as 0xRRGGBB.
    fn rows(&self) -> Vec<Vec<u32>> {
        unsafe { GdiFlush() };
        let pixels = unsafe { std::slice::from_raw_parts(self.bitmap.pixels(), self.width * self.height) };
        pixels.chunks_exact(self.width).map(|row| row.iter().map(|pixel| pixel & WHITE).collect()).collect()
    }

    fn pixel(&self, x: usize, y: usize) -> u32 {
        self.rows()[y][x]
    }

    fn is_white(&self) -> bool {
        self.rows().iter().flatten().all(|&pixel| pixel == WHITE)
    }
}

const fn parameters(face_name: &[u8]) -> FontParameters<'_> {
    FontParameters {
        face_name,
        size: 13.0,
        weight: FontWeight(400),
        italic: false,
        extra_font_flag: FontQuality::QualityDefault,
        technology: Technology::Default,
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

fn selected(hdc: HDC) -> [HGDIOBJ; 3] {
    [OBJ_PEN, OBJ_BRUSH, OBJ_FONT].map(|kind| unsafe { GetCurrentObject(hdc, kind as u32) })
}

#[test]
fn a_new_surface_is_not_initialised() {
    let mut surface = allocate();
    assert!(!surface.initialised());
    assert_eq!(surface.log_pixels_y(), 96);
    surface.init(ptr::null_mut());
    assert!(surface.initialised());
    surface.release();
    // The device context was the surface's own.
    assert!(!surface.initialised());

    let hdc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
    surface.init_drawing(hdc, ptr::null_mut());
    surface.release();
    assert!(surface.initialised());
    unsafe { DeleteDC(hdc) };
}

#[test]
fn windows_are_scaled_and_metafiles_have_their_own_resolution() {
    override_dpi(DpiOverride { window_dpi: 144, scale_percent: 0, missing: 0 });
    let mut canvas = Canvas::new(4, 4);
    assert_eq!(canvas.surface.log_pixels_y(), 144);
    assert_eq!(canvas.surface.device_height_font(1000), 2000);
    assert_eq!(canvas.surface.allocate_pix_map(3, 3).log_pixels_y(), 144);
    assert_eq!(canvas.surface.pixel_divisions(), 1);
    assert_eq!(canvas.surface.supports_feature(Supports::PixelModification), 1);
    assert_eq!(canvas.surface.supports_feature(Supports::FractionalStrokeWidth), 0);
    unsafe {
        // This one says it is a display.
        let hdc = CreateEnhMetaFileW(ptr::null_mut(), ptr::null(), ptr::null(), ptr::null());
        canvas.surface.init_drawing(hdc, ptr::null_mut());
        assert_eq!(canvas.surface.log_pixels_y(), 144);
        canvas.surface.release();
        DeleteEnhMetaFile(CloseEnhMetaFile(hdc));
        // Without a device context there is no technology either.
        canvas.surface.init_drawing(ptr::null_mut(), ptr::null_mut());
        assert_eq!(canvas.surface.log_pixels_y(), 0);
    }
    override_dpi(DpiOverride { window_dpi: 0, scale_percent: 0, missing: 0 });
}

#[test]
fn rectangles_are_filled_and_framed() {
    let mut canvas = Canvas::new(10, 8);
    canvas.surface.fill_rectangle(PRectangle::new(1.9, 1.0, 4.9, 3.0), Fill::new(RED));
    for (y, row) in canvas.rows().iter().enumerate() {
        for (x, &pixel) in row.iter().enumerate() {
            let inside = (1..4).contains(&x) && (1..3).contains(&y);
            assert_eq!(pixel, if inside { 0xFF_0000 } else { WHITE }, "{x} {y}");
        }
    }
    canvas.surface.fill_rectangle_aligned(PRectangle::new(5.6, 1.2, 7.4, 2.9), Fill::new(BLUE));
    assert_eq!([5, 6, 7].map(|x| canvas.pixel(x, 1)), [WHITE, 0xFF, WHITE]);
    canvas.surface.rectangle_draw(rect(0, 4, 5, 8), FillStroke { fill: Fill::new(RED), stroke: Stroke::new(BLUE, 1.0) });
    assert_eq!([0, 1, 4, 5].map(|x| canvas.pixel(x, 5)), [0xFF, 0xFF_0000, 0xFF, WHITE]);
    canvas.surface.stadium(rect(5, 4, 10, 8), FillStroke::both(BLUE, 1.0), Ends(0));
    assert_eq!(canvas.pixel(5, 4), 0xFF);
}

#[test]
fn translucent_rectangles_are_blended() {
    let half_red = ColourRGBA::with_alpha(RED, 0x80);
    let mut canvas = Canvas::new(20, 20);
    canvas.surface.fill_rectangle(rect(2, 2, 6, 6), Fill::new(half_red));
    assert_eq!(canvas.pixel(3, 3), 0xFF_7F7F);
    let outlined = FillStroke { fill: Fill::new(half_red), stroke: Stroke::new(BLUE, 1.0) };
    canvas.surface.alpha_rectangle(rect(0, 8, 12, 20), 3.0, outlined);
    // The corner is cut off and its edge is drawn.
    let rows = canvas.rows();
    assert_eq!(rows[8][..5], [WHITE, WHITE, WHITE, 0xFF, 0xFF]);
    assert_eq!(rows[9][..5], [WHITE, WHITE, 0xFF, 0xFF_7F7F, 0xFF_7F7F]);
    assert_eq!(rows[19][7..13], [0xFF, 0xFF, WHITE, WHITE, WHITE, WHITE]);
    // One without a width is a line, as tall as it is.
    canvas.surface.alpha_rectangle(rect(15, 2, 15, 10), 0.0, outlined);
    assert!(canvas.rows().iter().all(|row| row[16] == WHITE));
}

#[test]
fn gradients_go_from_the_first_stop_to_the_last() {
    let stops = [ColourStop::new(0.0, RED), ColourStop::new(1.0, BLUE)];
    let mut canvas = Canvas::new(9, 9);
    canvas.surface.gradient_rectangle(rect(0, 0, 9, 4), &stops, GradientOptions::LeftToRight);
    canvas.surface.gradient_rectangle(rect(0, 4, 4, 9), &stops, GradientOptions::TopToBottom);
    assert_eq!([canvas.pixel(0, 0), canvas.pixel(8, 3)], [0xFF_0000, 0xFF]);
    assert_eq!([canvas.pixel(0, 4), canvas.pixel(3, 8)], [0xFF_0000, 0xFF]);
    assert_eq!([canvas.pixel(4, 0), canvas.pixel(0, 6)], [0x7F_007F, 0x7F_007F]);
    let before = canvas.rows();
    canvas.surface.gradient_rectangle(rect(0, 0, 9, 9), &[], GradientOptions::TopToBottom);
    canvas.surface.gradient_rectangle(rect(0, 0, 9, 9), &stops[..1], GradientOptions::LeftToRight);
    assert_eq!(canvas.rows(), before);
}

#[test]
fn images_are_drawn_in_the_middle() {
    let mut canvas = Canvas::new(9, 9);
    // Two pixels: red, and a half transparent blue
    let image = [0xFF, 0, 0, 0xFF, 0, 0, 0xFF, 0x80];
    canvas.surface.draw_rgba_image(rect(1, 1, 7, 6), 2, 1, &image);
    let rows = canvas.rows();
    assert_eq!(rows[3][2..6], [WHITE, 0xFF_0000, 0x7F_7FFF, WHITE]);
    assert_eq!(rows.iter().flatten().filter(|&&pixel| pixel != WHITE).count(), 2);
    // Nothing for an image that is not as large as it says
    canvas.surface.draw_rgba_image(rect(0, 0, 9, 9), 2, 2, &image);
    canvas.surface.draw_rgba_image(rect(0, 0, 9, 9), 2, -1, &image);
    canvas.surface.draw_rgba_image(rect(0, 0, 0, 9), 2, 1, &image);
    assert_eq!(canvas.rows(), rows);
}

#[test]
fn pixmaps_are_copied_and_repeated() {
    let mut canvas = Canvas::new(12, 6);
    let mut pixmap = canvas.surface.allocate_pix_map(8, 8);
    assert!(pixmap.initialised());
    pixmap.fill_rectangle(rect(0, 0, 8, 8), Fill::new(RED));
    pixmap.fill_rectangle(rect(0, 0, 1, 8), Fill::new(BLUE));
    canvas.surface.copy(rect(2, 1, 4, 3), Point::new(0.0, 0.0), &mut *pixmap);
    assert_eq!(canvas.rows()[2][1..5], [WHITE, 0xFF, 0xFF_0000, WHITE]);
    canvas.surface.fill_rectangle_pattern(rect(0, 3, 12, 6), &mut *pixmap);
    assert_eq!([0, 1, 7, 8, 9].map(|x| canvas.pixel(x, 4)), [0xFF, 0xFF_0000, 0xFF_0000, 0xFF, 0xFF_0000]);
    // A surface without a bitmap gives red.
    canvas.surface.fill_rectangle_pattern(rect(0, 3, 12, 6), &mut *allocate());
    assert_eq!(canvas.pixel(0, 4), 0xFF_0000);
}

#[test]
fn shapes_are_drawn_with_the_pen_and_the_brush() {
    let fill_stroke = FillStroke { fill: Fill::new(RED), stroke: Stroke::new(BLUE, 1.0) };
    let mut canvas = Canvas::new(20, 20);
    canvas.surface.ellipse(rect(0, 0, 20, 20), fill_stroke);
    assert_eq!([canvas.pixel(0, 0), canvas.pixel(0, 10), canvas.pixel(10, 10)], [WHITE, 0xFF, 0xFF_0000]);
    let mut canvas = Canvas::new(20, 20);
    canvas.surface.rounded_rectangle(rect(0, 0, 20, 20), fill_stroke);
    assert_eq!([canvas.pixel(0, 10), canvas.pixel(1, 1), canvas.pixel(1, 10), canvas.pixel(18, 10)], [WHITE, WHITE, 0xFF, 0xFF]);
    let mut canvas = Canvas::new(20, 20);
    let corners = [(2, 2), (12, 2), (12, 12), (2, 12)].map(|(x, y)| Point::from_ints(x, y));
    canvas.surface.polygon(&corners, fill_stroke);
    assert_eq!([canvas.pixel(2, 5), canvas.pixel(5, 5), canvas.pixel(12, 12), canvas.pixel(13, 5)], [0xFF, 0xFF_0000, 0xFF, WHITE]);
    let mut canvas = Canvas::new(20, 20);
    canvas.surface.poly_line(&corners[..1], Stroke::new(BLUE, 1.0));
    assert!(canvas.is_white());
    canvas.surface.poly_line(&corners, Stroke::new(BLUE, 3.0));
    assert_eq!([canvas.pixel(11, 7), canvas.pixel(13, 7), canvas.pixel(7, 7)], [0xFF, 0xFF, WHITE]);
    canvas.surface.line_draw(Point::new(0.9, 18.9), Point::new(5.0, 18.0), Stroke::new(RED, 1.0));
    assert_eq!(canvas.rows()[18][..6], [0xFF_0000, 0xFF_0000, 0xFF_0000, 0xFF_0000, 0xFF_0000, WHITE]);
}

#[test]
fn clips_are_taken_back_one_by_one() {
    let mut canvas = Canvas::new(10, 1);
    canvas.surface.set_clip(rect(2, 0, 8, 1));
    canvas.surface.set_clip(rect(0, 0, 4, 1));
    canvas.surface.fill_rectangle(rect(0, 0, 10, 1), Fill::new(RED));
    assert_eq!([1, 2, 3, 4].map(|x| canvas.pixel(x, 0)), [WHITE, 0xFF_0000, 0xFF_0000, WHITE]);
    canvas.surface.pop_clip();
    canvas.surface.fill_rectangle(rect(0, 0, 10, 1), Fill::new(BLUE));
    assert_eq!([1, 2, 7, 8].map(|x| canvas.pixel(x, 0)), [WHITE, 0xFF, 0xFF, WHITE]);
    canvas.surface.pop_clip();
    canvas.surface.fill_rectangle(rect(0, 0, 10, 1), Fill::new(BLUE));
    assert_eq!(canvas.pixel(9, 0), 0xFF);
}

#[test]
fn text_is_drawn_on_its_background() {
    let font = consolas();
    let font: Option<&dyn Font> = Some(&font);
    let (fore, back) = (ColourRGBA::rgb(0, 0, 0), ColourRGBA::rgb(0xC0, 0xD0, 0xE0));
    let dark = |canvas: &Canvas| canvas.rows().iter().flatten().filter(|&&pixel| pixel < 0x40_4040).count();
    let mut canvas = Canvas::new(60, 20);
    canvas.surface.draw_text_no_clip(rect(5, 2, 50, 18), font, 14.0, "한 one".as_bytes(), fore, back);
    assert_eq!([canvas.pixel(5, 2), canvas.pixel(5, 1), canvas.pixel(49, 17), canvas.pixel(50, 17)], [0xC0_D0E0, WHITE, 0xC0_D0E0, WHITE]);
    assert!(dark(&canvas) > 10);
    // Text goes on outside the rectangle, unless it is clipped.
    let text = b"MMMMMMMM";
    let mut canvas = Canvas::new(60, 20);
    canvas.surface.draw_text_clipped(rect(5, 2, 15, 18), font, 14.0, text, fore, back);
    assert!(canvas.rows().iter().all(|row| row[15..].iter().all(|&pixel| pixel == WHITE)));
    canvas.surface.draw_text_no_clip_utf8(rect(5, 2, 15, 18), font, 14.0, text, fore, back);
    assert!(canvas.rows().iter().any(|row| row[20..].iter().any(|&pixel| pixel != WHITE)));
    let mut canvas = Canvas::new(60, 20);
    canvas.surface.draw_text_transparent(rect(5, 2, 50, 18), font, 14.0, b"    ", fore);
    assert!(canvas.is_white());
    canvas.surface.draw_text_transparent(rect(5, 2, 50, 18), font, 14.0, b"  M ", fore);
    assert_eq!(canvas.pixel(5, 2), WHITE);
    assert!(dark(&canvas) > 5);
    assert_eq!(unsafe { GetBkMode(canvas.bitmap.dc()) }, OPAQUE as i32);
}

#[test]
fn positions_are_those_after_each_character() {
    let font = consolas();
    let font: Option<&dyn Font> = Some(&font);
    let mut surface = allocate();
    surface.init(ptr::null_mut());
    let mut measure = |text: &[u8], utf8: bool| {
        surface.set_mode(SurfaceMode::new(if utf8 { text::UTF8 } else { 0 }, false));
        let mut positions = vec![-1.0; text.len()];
        surface.measure_widths(font, text, &mut positions);
        (positions, surface.width_text(font, text))
    };
    let (ascii, width) = measure(b"abc", true);
    assert!(ascii[0] > 2.0);
    assert_eq!(ascii, [ascii[0], ascii[0] * 2.0, ascii[0] * 3.0]);
    assert_eq!(width, ascii[2]);
    assert_eq!(measure(b"abc", false), (ascii.clone(), width));
    // All bytes of a character are at its end.
    let (mixed, width) = measure("aé한😀b".as_bytes(), true);
    assert_eq!(mixed[1], mixed[2]);
    assert!(mixed[3] > mixed[2] && mixed[3..6] == [mixed[3]; 3]);
    assert!(mixed[6] > mixed[5] && mixed[6..10] == [mixed[6]; 4]);
    assert_eq!(*mixed.last().unwrap(), width);
    // A character that is cut off
    let (cut, _) = measure(b"a\xF0\x9F", true);
    assert!(cut[1] > cut[0]);
    assert_eq!(cut[1], cut[2]);
    assert_eq!(measure(b"", true), (Vec::new(), 0.0));
    // More bytes than the system takes
    let (long, width) = measure(&[b'x'; 70_000], false);
    assert_eq!(width, ascii[0] * 65_535.0);
    assert!(long[0] == ascii[0] || long[0] == 0.0);
}

/// The default editor font has no Hangul. GDI drew it in Malgun Gothic shrunk to the line of
/// Consolas, about a fifth smaller; it now has the em size of the font around it.
#[test]
fn hangul_in_a_font_without_it_has_the_em_size_of_that_font() {
    // 11 points at 100 %
    let at_15 = |face| PlatformFont(font::allocate(&FontParameters { size: 15.0, ..parameters(face) }));
    let (consolas, malgun) = (at_15(b"Consolas"), at_15(b"Malgun Gothic"));
    let (consolas, malgun): (Option<&dyn Font>, Option<&dyn Font>) = (Some(&consolas), Some(&malgun));
    let mut surface = allocate();
    surface.init(ptr::null_mut());
    let hangul = "한글".as_bytes();
    assert_eq!(surface.width_text_utf8(consolas, hangul), surface.width_text_utf8(malgun, hangul));
    // Latin letters stay in Consolas, and the Hangul after them starts where they end.
    let mut positions = vec![0.0; "a한b".len()];
    surface.measure_widths_utf8(consolas, "a한b".as_bytes(), &mut positions);
    let a = surface.width_text_utf8(consolas, b"a");
    let han = surface.width_text_utf8(malgun, "한".as_bytes());
    assert_eq!(positions, [a, a + han, a + han, a + han, a + han + a]);
    assert_eq!(surface.width_text_utf8(consolas, "a한b".as_bytes()), positions[4]);

    let draw = |font: Option<&dyn Font>, text: &str| {
        let mut canvas = Canvas::new(80, 24);
        canvas.surface.draw_text_no_clip_utf8(rect(0, 0, 80, 24), font, 18.0, text.as_bytes(), ColourRGBA::rgb(0, 0, 0), ColourRGBA::rgb(0xFF, 0xFF, 0xFF));
        canvas.rows()
    };
    assert_eq!(draw(consolas, "한글"), draw(malgun, "한글"));
    // Mixed text is drawn part after part on one background.
    let mixed = draw(consolas, "a한");
    let latin = draw(consolas, "a");
    let left = a as usize;
    for (y, (row, alone)) in mixed.iter().zip(&latin).enumerate() {
        assert_eq!(row[..left], alone[..left], "row {y}");
    }
    assert!(mixed.iter().any(|row| row[left..].iter().any(|&pixel| pixel != WHITE)));
}

#[test]
fn without_a_font_or_a_device_context_nothing_is_known() {
    struct Foreign;
    impl Font for Foreign {}
    let font = consolas();
    let mut canvas = Canvas::new(30, 20);
    let hdc = canvas.bitmap.dc();
    let before = selected(hdc);
    for font in [None, Some(&Foreign as &dyn Font)] {
        let mut positions = [5.0; 3];
        canvas.surface.measure_widths(font, b"abc", &mut positions);
        assert_eq!(positions, [0.0; 3]);
        assert_eq!(canvas.surface.width_text_utf8(font, b"abc"), 0.0);
        assert_eq!(canvas.surface.height(font), 0.0);
        canvas.surface.draw_text_transparent(rect(0, 0, 30, 20), font, 15.0, b"abc", RED);
        canvas.surface.draw_text_clipped(rect(0, 0, 30, 20), font, 15.0, b"abc", RED, BLUE);
    }
    assert!(canvas.is_white());
    assert_eq!(selected(hdc), before);
    let font: Option<&dyn Font> = Some(&font);
    let mut surface = allocate();
    let mut positions = [5.0; 3];
    surface.measure_widths_utf8(font, b"abc", &mut positions);
    assert_eq!(positions, [0.0; 3]);
    assert_eq!([surface.ascent(font), surface.descent(font), surface.average_char_width(font), surface.width_text(font, b"abc")], [0.0; 4]);
    // Drawing is harmless as well.
    surface.ellipse(rect(0, 0, 10, 10), FillStroke::both(RED, 2.0));
    surface.alpha_rectangle(rect(0, 0, 10, 10), 1.0, FillStroke::both(RED, 2.0));
    surface.fill_rectangle_pattern(rect(0, 0, 10, 10), &mut *canvas.surface);
}

#[test]
fn metrics_are_those_of_the_font() {
    let font = consolas();
    let font: Option<&dyn Font> = Some(&font);
    let mut surface = allocate();
    surface.init(ptr::null_mut());
    let (ascent, descent, height) = (surface.ascent(font), surface.descent(font), surface.height(font));
    assert_eq!(ascent + descent, height);
    // 13 pixels are without the space above.
    assert_eq!(height - surface.internal_leading(font), 13.0);
    let mut position = [0.0];
    surface.measure_widths(font, b"x", &mut position);
    assert_eq!(surface.average_char_width(font), position[0]);
}

#[test]
fn objects_of_the_caller_are_put_back() {
    let font = consolas();
    let mut canvas = Canvas::new(30, 20);
    let hdc = canvas.bitmap.dc();
    let before = selected(hdc);
    let fill_stroke = FillStroke { fill: Fill::new(RED), stroke: Stroke::new(BLUE, 2.0) };
    canvas.surface.ellipse(rect(0, 0, 9, 9), fill_stroke);
    canvas.surface.draw_text_no_clip(rect(0, 0, 9, 9), Some(&font), 8.0, b"x", RED, BLUE);
    let during = selected(hdc);
    assert!(before.iter().zip(&during).all(|(a, b)| a != b));
    canvas.surface.flush_cached_state();
    assert_eq!(selected(hdc), [before[0], before[1], during[2]]);
    canvas.surface.ellipse(rect(0, 0, 9, 9), fill_stroke);
    canvas.surface.flush_drawing();
    canvas.surface.release();
    assert_eq!(selected(hdc), before);
    canvas.surface.ellipse(rect(0, 0, 9, 9), fill_stroke);
    drop(canvas.surface);
    assert_eq!(selected(hdc), before);
}

#[test]
fn font_descriptions() {
    let qualities = [0, 1, 2, 3, 4, 0x12].map(|quality| {
        let fp = FontParameters { extra_font_flag: FontQuality(quality), ..parameters(b"Arial") };
        u32::from(log_font(&fp).lfQuality)
    });
    let expected = [DEFAULT_QUALITY, NONANTIALIASED_QUALITY, ANTIALIASED_QUALITY, CLEARTYPE_QUALITY, DEFAULT_QUALITY, ANTIALIASED_QUALITY];
    assert_eq!(qualities, expected.map(|quality| quality as u32));
    let fp = FontParameters { size: -11.6, weight: FontWeight(650), italic: true, character_set: CharacterSet::Hangul, ..parameters("굴림".as_bytes()) };
    let lf = log_font(&fp);
    assert_eq!((lf.lfHeight, lf.lfWeight, lf.lfItalic, lf.lfCharSet), (-12, 650, 1, 129));
    assert_eq!(lf.lfFaceName[..3], [0xAD74, 0xB9BC, 0]);
    // Character sets of Scintilla's own are cut to a byte.
    assert_eq!(log_font(&FontParameters { character_set: CharacterSet::Cyrillic, ..parameters(b"") }).lfCharSet, (1251 % 256) as u8);
    for length in [31, 32, 33, 1000] {
        let name = vec![b'a'; length];
        assert_eq!(log_font(&parameters(&name)).lfFaceName.iter().position(|&unit| unit == 0), Some(31));
    }
}

#[test]
fn fonts_are_copied() {
    let fp = FontParameters { italic: true, character_set: CharacterSet::Greek, ..parameters(b"Arial") };
    let font = font::allocate(&fp);
    let copy = font.duplicate();
    drop(font);
    assert_eq!(copy.get_character_set(), CharacterSet::Greek);
    let hfont = copy.h_font();
    let mut lf = LOGFONTW::default();
    unsafe {
        assert_ne!(GetObjectW(hfont, size_of::<LOGFONTW>() as i32, (&raw mut lf).cast()), 0);
        DeleteObject(hfont);
    }
    assert_eq!((lf.lfHeight, lf.lfItalic, lf.lfCharSet, lf.lfFaceName[0]), (-13, 1, 161, u16::from(b'A')));
}
