//! Differential tests of the Rust port of Scintilla's GDI surface and font
//! (`src/sci/win32/surface_gdi.rs`) against the original SurfaceGDI.cxx compiled unchanged.
//! `Original` wraps the functions of `tests/native_sci_surface_gdi_oracle.cxx` in the
//! drawing contract of the port, so that one script of random calls drives both surfaces,
//! each on a device context of its own that starts out the same. After every call the
//! results, every bit of the bitmap and the state of the device context must be the same.
//! For printing the two draw into metafiles, whose records must be the same byte for byte.
//!
//! `tests/sci_surface_gdi_window_reference.rs` compares whole editor windows, and
//! `tests/sci_surface_d2d_oracle_reference.rs` does the same as this for Direct2D.
//!
//! Only device contexts in memory, metafiles and the information context of a printer are
//! used: nothing is shown or printed. With NOTEX_GDI_ORACLE_ROUNDS there are as many times
//! more scripts, and NOTEX_GDI_ORACLE_SEED runs a single one.
//!
//! Not compared, because the original's behaviour is undefined or differs on purpose (see
//! `surface_gdi.rs`):
//! - positions from where text ends within a character of four bytes
//! - metrics without a device context
//! - the pen and the brush of a device context after `FlushCachedState`, and the objects
//!   that the original loses there
//! - face names of 32 UTF-16 units and more, gradients without stops, images that are not
//!   as large as they say
//! - rectangles whose width or height does not fit in 32 bits
//! - drawing text with a font of another platform
//! - blended rectangles whose bottom is above their top, in metafiles: the original records
//!   a call that draws nothing
//!
//! Scintilla is Copyright 1998-2025 by Neil Hodgson <neilh@scintilla.org>; its
//! License.txt describes the conditions under which it may be distributed.

use std::ffi::{c_char, c_void, CString};
use std::fmt::Write;
use std::ptr;
use std::time::Instant;

use windows_sys::core::{w, PCWSTR};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Globalization::WideCharToMultiByte;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS, GR_USEROBJECTS};

use super::sci_view_oracle_reference::Rng;
use crate::sci::geometry::{pixel_align_rectangle, trunc_i32, ColourRGBA, ColourStop, Fill, FillStroke, PRectangle, Point, Stroke, XYPosition};
use crate::sci::scintilla_types::{CharacterSet, FontQuality, FontStretch, FontWeight, Supports, Technology};
use crate::sci::surface::{Ends, Font, FontParameters, GradientOptions, IScreenLine, IScreenLineLayout, Surface, SurfaceId, SurfaceMode, WindowId};
use crate::sci::uni_conversion::utf8_bytes_of_lead;
use crate::sci::win32::test_support::{override_dpi, DpiOverride};
use crate::sci::win32::{surface_gdi, FontWin, PlatformFont};

pub type Raw = *mut c_void;

unsafe extern "C" {
    fn notex_gdi_original_surface() -> Raw;
    fn notex_gdi_original_free(surface: Raw);
    fn notex_gdi_original_init(surface: Raw, wid: Raw);
    fn notex_gdi_original_init_drawing(surface: Raw, sid: Raw, wid: Raw);
    fn notex_gdi_original_pixmap(surface: Raw, width: i32, height: i32) -> Raw;
    fn notex_gdi_original_mode(surface: Raw, code_page: i32, bidi_r2l: i32);
    fn notex_gdi_original_ask(surface: Raw, question: i32, value: i32) -> i32;
    fn notex_gdi_original_state(surface: Raw, change: i32);
    fn notex_gdi_original_shape(surface: Raw, shape: i32, values: *const f64, count: usize, fill: u32, stroke: u32, width: f64, extra: f64);
    fn notex_gdi_original_pattern(surface: Raw, rc: *const f64, pattern: Raw);
    fn notex_gdi_original_copy(surface: Raw, rc: *const f64, x: f64, y: f64, source: Raw);
    fn notex_gdi_original_gradient(surface: Raw, rc: *const f64, positions: *const f64, colours: *const u32, count: usize, top_to_bottom: i32);
    fn notex_gdi_original_image(surface: Raw, rc: *const f64, width: i32, height: i32, pixels: *const u8);
    fn notex_gdi_original_text(surface: Raw, kind: i32, rc: *const f64, font: Raw, ybase: f64, text: *const u8, length: usize, fore: u32, back: u32) -> i32;
    fn notex_gdi_original_measure(surface: Raw, utf8: i32, font: Raw, text: *const u8, length: usize, positions: *mut f64, width: *mut f64) -> i32;
    fn notex_gdi_original_metric(surface: Raw, metric: i32, font: Raw, value: *mut f64) -> i32;
    fn notex_gdi_original_font(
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
    fn notex_gdi_original_foreign_font() -> Raw;
    fn notex_gdi_original_free_font(font: Raw);
    pub fn notex_gdi_original_hfont(font: Raw) -> HFONT;
    fn notex_gdi_original_duplicate(font: Raw) -> Raw;
    pub fn notex_gdi_original_character_set(font: Raw) -> i32;

    /// In the oracle of the editor window.
    fn notex_win_oracle_override_dpi(window_dpi: u32, scale_percent: i32);
}

// The spooler is not in the features of windows-sys that the product uses.
#[link(name = "winspool")]
unsafe extern "system" {
    fn EnumPrintersW(flags: u32, name: PCWSTR, level: u32, buffer: *mut u8, size: u32, needed: *mut u32, returned: *mut u32) -> i32;
}

// The original behind the drawing contract.

pub struct OriginalFont(pub Raw);

// SAFETY: the tests use fonts on one thread.
unsafe impl Send for OriginalFont {}
unsafe impl Sync for OriginalFont {}

impl Font for OriginalFont {}

impl FontWin for OriginalFont {
    fn h_font(&self) -> HFONT {
        unsafe { notex_gdi_original_hfont(self.0) }
    }
    fn duplicate(&self) -> Box<dyn FontWin> {
        Box::new(Self(unsafe { notex_gdi_original_duplicate(self.0) }))
    }
    fn get_character_set(&self) -> CharacterSet {
        CharacterSet(unsafe { notex_gdi_original_character_set(self.0) })
    }
}

impl Drop for OriginalFont {
    fn drop(&mut self) {
        unsafe { notex_gdi_original_free_font(self.0) };
    }
}

pub fn original_font(font: Option<&dyn Font>) -> Raw {
    let font: Option<&dyn std::any::Any> = crate::sci::win32::font_win(font).map(|font| font as _);
    font.and_then(|font| font.downcast_ref::<OriginalFont>()).map_or(ptr::null_mut(), |font| font.0)
}

pub struct Original(pub Raw);

impl Drop for Original {
    fn drop(&mut self) {
        unsafe { notex_gdi_original_free(self.0) };
    }
}

const fn edges(rc: PRectangle) -> [f64; 4] {
    [rc.left, rc.top, rc.right, rc.bottom]
}

const fn bits_of(colour: ColourRGBA) -> u32 {
    colour.as_integer() as u32
}

const NO_STROKE: FillStroke = FillStroke::both(ColourRGBA::rgb(0, 0, 0), 1.0);

impl Original {
    pub fn of(surface: &mut dyn Surface) -> Raw {
        let surface: &mut dyn std::any::Any = surface;
        surface.downcast_mut::<Self>().expect("an original surface").0
    }

    fn shape(&self, shape: i32, values: &[f64], fs: FillStroke, extra: f64) {
        unsafe {
            notex_gdi_original_shape(self.0, shape, values.as_ptr(), values.len(), bits_of(fs.fill.colour), bits_of(fs.stroke.colour), fs.stroke.width, extra);
        }
    }

    fn points(&self, shape: i32, pts: &[Point], fs: FillStroke) {
        let values: Vec<f64> = pts.iter().flat_map(|pt| [pt.x, pt.y]).collect();
        self.shape(shape, &values, fs, 0.0);
    }

    #[allow(clippy::too_many_arguments, reason = "the arguments of the original functions")]
    fn text(&self, kind: i32, rc: PRectangle, font: Option<&dyn Font>, ybase: f64, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        unsafe { notex_gdi_original_text(self.0, kind, edges(rc).as_ptr(), original_font(font), ybase, text.as_ptr(), text.len(), bits_of(fore), bits_of(back)) };
    }

    fn metric(&self, metric: i32, font: Option<&dyn Font>) -> f64 {
        let mut value = 0.0;
        unsafe { notex_gdi_original_metric(self.0, metric, original_font(font), &mut value) };
        value
    }

    fn width(&self, utf8: bool, font: Option<&dyn Font>, text: &[u8]) -> f64 {
        let mut width = 0.0;
        unsafe { notex_gdi_original_measure(self.0, utf8.into(), original_font(font), text.as_ptr(), text.len(), ptr::null_mut(), &mut width) };
        width
    }

    fn measure(&self, utf8: bool, font: Option<&dyn Font>, text: &[u8], positions: &mut [f64]) {
        assert_eq!(text.len(), positions.len());
        // Direct2D writes one position too many for text that ends within a character.
        let mut written = [&*positions, &[0.0]].concat();
        unsafe { notex_gdi_original_measure(self.0, utf8.into(), original_font(font), text.as_ptr(), text.len(), written.as_mut_ptr(), ptr::null_mut()) };
        positions.copy_from_slice(&written[..text.len()]);
    }

    fn ask(&self, question: i32, value: i32) -> i32 {
        unsafe { notex_gdi_original_ask(self.0, question, value) }
    }
}

impl Surface for Original {
    fn init(&mut self, wid: WindowId) {
        unsafe { notex_gdi_original_init(self.0, wid) };
    }
    fn init_drawing(&mut self, sid: SurfaceId, wid: WindowId) {
        unsafe { notex_gdi_original_init_drawing(self.0, sid, wid) };
    }
    fn allocate_pix_map(&mut self, width: i32, height: i32) -> Box<dyn Surface> {
        Box::new(Self(unsafe { notex_gdi_original_pixmap(self.0, width, height) }))
    }
    fn set_mode(&mut self, mode: SurfaceMode) {
        unsafe { notex_gdi_original_mode(self.0, mode.code_page, mode.bidi_r2l.into()) };
    }
    fn release(&mut self) {
        unsafe { notex_gdi_original_state(self.0, 0) };
    }
    fn supports_feature(&mut self, feature: Supports) -> i32 {
        self.ask(0, feature.0)
    }
    fn initialised(&mut self) -> bool {
        self.ask(1, 0) != 0
    }
    fn log_pixels_y(&mut self) -> i32 {
        self.ask(2, 0)
    }
    fn pixel_divisions(&mut self) -> i32 {
        self.ask(3, 0)
    }
    fn device_height_font(&mut self, points: i32) -> i32 {
        self.ask(4, points)
    }
    fn line_draw(&mut self, start: Point, end: Point, stroke: Stroke) {
        self.points(0, &[start, end], FillStroke { stroke, ..NO_STROKE });
    }
    fn poly_line(&mut self, pts: &[Point], stroke: Stroke) {
        self.points(1, pts, FillStroke { stroke, ..NO_STROKE });
    }
    fn polygon(&mut self, pts: &[Point], fill_stroke: FillStroke) {
        self.points(2, pts, fill_stroke);
    }
    fn rectangle_draw(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        self.shape(3, &edges(rc), fill_stroke, 0.0);
    }
    fn rectangle_frame(&mut self, rc: PRectangle, stroke: Stroke) {
        self.shape(4, &edges(rc), FillStroke { stroke, ..NO_STROKE }, 0.0);
    }
    fn fill_rectangle(&mut self, rc: PRectangle, fill: Fill) {
        self.shape(5, &edges(rc), FillStroke { fill, ..NO_STROKE }, 0.0);
    }
    fn fill_rectangle_aligned(&mut self, rc: PRectangle, fill: Fill) {
        self.shape(6, &edges(rc), FillStroke { fill, ..NO_STROKE }, 0.0);
    }
    fn fill_rectangle_pattern(&mut self, rc: PRectangle, surface_pattern: &mut dyn Surface) {
        unsafe { notex_gdi_original_pattern(self.0, edges(rc).as_ptr(), Self::of(surface_pattern)) };
    }
    fn rounded_rectangle(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        self.shape(7, &edges(rc), fill_stroke, 0.0);
    }
    fn alpha_rectangle(&mut self, rc: PRectangle, corner_size: XYPosition, fill_stroke: FillStroke) {
        self.shape(8, &edges(rc), fill_stroke, corner_size);
    }
    fn gradient_rectangle(&mut self, rc: PRectangle, stops: &[ColourStop], options: GradientOptions) {
        let positions: Vec<f64> = stops.iter().map(|stop| stop.position).collect();
        let colours: Vec<u32> = stops.iter().map(|stop| bits_of(stop.colour)).collect();
        let top_to_bottom = (options == GradientOptions::TopToBottom).into();
        unsafe { notex_gdi_original_gradient(self.0, edges(rc).as_ptr(), positions.as_ptr(), colours.as_ptr(), stops.len(), top_to_bottom) };
    }
    fn draw_rgba_image(&mut self, rc: PRectangle, width: i32, height: i32, pixels_image: &[u8]) {
        unsafe { notex_gdi_original_image(self.0, edges(rc).as_ptr(), width, height, pixels_image.as_ptr()) };
    }
    fn ellipse(&mut self, rc: PRectangle, fill_stroke: FillStroke) {
        self.shape(9, &edges(rc), fill_stroke, 0.0);
    }
    fn stadium(&mut self, rc: PRectangle, fill_stroke: FillStroke, ends: Ends) {
        self.shape(10, &edges(rc), fill_stroke, ends.0.into());
    }
    fn copy(&mut self, rc: PRectangle, from: Point, surface_source: &mut dyn Surface) {
        unsafe { notex_gdi_original_copy(self.0, edges(rc).as_ptr(), from.x, from.y, Self::of(surface_source)) };
    }
    fn layout(&mut self, _screen_line: &dyn IScreenLine) -> Option<Box<dyn IScreenLineLayout>> {
        assert_eq!(self.ask(5, 0), 0);
        None
    }
    fn draw_text_no_clip(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.text(0, rc, font, ybase, text, fore, back);
    }
    fn draw_text_clipped(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.text(1, rc, font, ybase, text, fore, back);
    }
    fn draw_text_transparent(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        self.text(2, rc, font, ybase, text, fore, fore);
    }
    fn measure_widths(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.measure(false, font, text, positions);
    }
    fn width_text(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        self.width(false, font, text)
    }
    fn draw_text_no_clip_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.text(3, rc, font, ybase, text, fore, back);
    }
    fn draw_text_clipped_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA, back: ColourRGBA) {
        self.text(4, rc, font, ybase, text, fore, back);
    }
    fn draw_text_transparent_utf8(&mut self, rc: PRectangle, font: Option<&dyn Font>, ybase: XYPosition, text: &[u8], fore: ColourRGBA) {
        self.text(5, rc, font, ybase, text, fore, fore);
    }
    fn measure_widths_utf8(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.measure(true, font, text, positions);
    }
    fn width_text_utf8(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        self.width(true, font, text)
    }
    fn ascent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metric(0, font)
    }
    fn descent(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metric(1, font)
    }
    fn internal_leading(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metric(2, font)
    }
    fn height(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metric(3, font)
    }
    fn average_char_width(&mut self, font: Option<&dyn Font>) -> XYPosition {
        self.metric(4, font)
    }
    fn set_clip(&mut self, rc: PRectangle) {
        self.shape(11, &edges(rc), NO_STROKE, 0.0);
    }
    fn pop_clip(&mut self) {
        unsafe { notex_gdi_original_state(self.0, 1) };
    }
    fn flush_cached_state(&mut self) {
        unsafe { notex_gdi_original_state(self.0, 2) };
    }
    fn flush_drawing(&mut self) {
        unsafe { notex_gdi_original_state(self.0, 3) };
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Original,
    Port,
}

pub const SIDES: [Side; 2] = [Side::Original, Side::Port];

impl Side {
    fn surface(self) -> Box<dyn Surface> {
        match self {
            Self::Original => Box::new(Original(unsafe { notex_gdi_original_surface() })),
            Self::Port => surface_gdi::allocate(),
        }
    }

    fn font(self, fp: &FontParameters<'_>) -> PlatformFont {
        PlatformFont(match self {
            Self::Original => {
                let (face_name, locale_name) = (CString::new(fp.face_name).unwrap(), CString::new(fp.locale_name).unwrap());
                let font = unsafe {
                    notex_gdi_original_font(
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
                };
                assert!(!font.is_null(), "the original throws for {fp:?}");
                Box::new(OriginalFont(font))
            }
            Self::Port => surface_gdi::font::allocate(fp),
        })
    }

    /// The DPI of every window, and of none.
    pub fn set_dpi(self, dpi: u32) {
        match self {
            Self::Original => unsafe { notex_win_oracle_override_dpi(dpi, 0) },
            Self::Port => {
                override_dpi(DpiOverride { window_dpi: dpi, scale_percent: 0, missing: 0 });
            }
        }
    }
}

// Fonts.

#[derive(Debug, Clone)]
pub struct FontChoice {
    pub face_name: String,
    pub size: f64,
    pub weight: i32,
    pub italic: bool,
    pub quality: i32,
    pub character_set: i32,
    pub stretch: i32,
}

impl FontChoice {
    pub fn plain(face_name: &str, size: f64) -> Self {
        Self { face_name: face_name.to_owned(), size, weight: 400, italic: false, quality: 0, character_set: 1, stretch: 5 }
    }

    fn allocate(&self, side: Side) -> PlatformFont {
        side.font(&FontParameters {
            face_name: self.face_name.as_bytes(),
            size: self.size,
            weight: FontWeight(self.weight),
            italic: self.italic,
            extra_font_flag: FontQuality(self.quality),
            technology: Technology::Default,
            character_set: CharacterSet(self.character_set),
            locale_name: b"ko-kr",
            stretch: FontStretch(self.stretch),
        })
    }
}

/// Outline and bitmap fonts, with and without the characters of the texts, and vertical
/// ones. Those that are not installed are replaced by the system.
pub const FACES: [&str; 30] = [
    "Consolas", "Courier New", "Segoe UI", "Malgun Gothic", "맑은 고딕", "Gulim", "굴림체", "Batang", "MS Gothic", "Yu Gothic", "Meiryo", "SimSun",
    "Microsoft YaHei", "Microsoft JhengHei", "Segoe UI Emoji", "Segoe UI Symbol", "Arial", "Times New Roman", "Tahoma", "Verdana", "Leelawadee UI",
    "Symbol", "Wingdings", "System", "Fixedsys", "Terminal", "MS Sans Serif", "No such font", "", "@Malgun Gothic",
];

const CHARACTER_SETS: [i32; 21] = [0, 1, 2, 77, 128, 129, 130, 134, 136, 161, 162, 163, 177, 178, 186, 204, 222, 238, 255, 866, 1251];

// Text.

const WORDS: [&str; 40] = [
    "one", "Two three", " ", "    ", "\t", "identifier_with_underscores", "fi ffl AVAWA To", "0123456789", "(){}[]<>", "!= -> => ===", "éÈß", "ΣΛάνδρος",
    "Привет", "한글", "漢字", "대한민국 만세", "日本語テキスト", "ｶﾅ", "中文简体", "繁體中文", "İı", "😀", "👨‍👩‍👧‍👦", "🇰🇷", "👍🏽", "a𝒳b", "𠮷野家", "e\u{301}a\u{308}\u{304}",
    "שלום עולם", "العربية ١٢٣", "abc אבג 123 def", "ไทย ภาษา", "हिन्दी", "\u{200F}x\u{200E}", "\u{202E}abc\u{202C}", "\u{FEFF}", "\u{FFFD}", "\r\n", "\u{1}\u{7F}", "\0",
];

/// What is not UTF-8, some of it at the end of a text.
const BROKEN: [&[u8]; 18] = [
    b"\x80", b"\xBF\xBF", b"\xC0\x80", b"\xC3", b"\xC3A", b"\xE0\x80\x80", b"\xE3\x81", b"\xE3", b"\xE3A", b"\xED\xA0\x80", b"\xF0", b"\xF0\x9F", b"\xF0\x9F\x98",
    b"\xF0AB", b"\xF0\x80\x80\x80", b"\xF4\x90\x80\x80", b"\xF5\x80\x80\x80", b"\xFF\xFE",
];

/// Of the modes: UTF-8, a byte for each character and the DBCS code pages.
pub const CODE_PAGES: [i32; 7] = [UTF8, 0, 949, 932, 936, 950, 1361];
pub const UTF8: i32 = 65001;

/// Text in a code page. What it does not have becomes a question mark.
fn encode(code_page: i32, text: &str) -> Vec<u8> {
    if code_page == UTF8 {
        return text.as_bytes().to_vec();
    }
    let code_page = if code_page == 0 { 1252 } else { code_page };
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut bytes = vec![0u8; wide.len() * 4];
    let length = unsafe {
        WideCharToMultiByte(code_page as u32, 0, wide.as_ptr(), wide.len() as i32, bytes.as_mut_ptr(), bytes.len() as i32, ptr::null(), ptr::null_mut())
    };
    bytes.truncate(length as usize);
    bytes
}

/// How much of a text in UTF-8 there is before a character of four bytes that is cut off
/// by its end.
fn whole_characters(text: &[u8]) -> usize {
    let mut i = 0;
    while i < text.len() {
        let length = utf8_bytes_of_lead(text[i]);
        if length == 4 && i + 4 > text.len() {
            return i;
        }
        i += length;
    }
    text.len()
}

/// Text as the editor may draw: words, sometimes broken, seldom long.
pub fn random_text(rng: &mut Rng, code_page: i32) -> Vec<u8> {
    if rng.chance(4) {
        return Vec::new();
    }
    if rng.chance(6) {
        // Anything at all
        return (0..rng.below(40)).map(|_| rng.next() as u8).collect();
    }
    let mut text = Vec::new();
    for _ in 0..rng.range(1, 5) {
        if rng.chance(if code_page == UTF8 { 12 } else { 3 }) {
            text.extend_from_slice(BROKEN[rng.below(BROKEN.len())]);
        } else {
            text.extend(encode(code_page, WORDS[rng.below(WORDS.len())]));
        }
    }
    if rng.chance(5) && !text.is_empty() {
        // Around the length of the buffers on the stack and longer
        let length = [399, 400, 401, 402, 1000, 3000][rng.below(6)];
        text = text.iter().copied().cycle().take(length).collect();
    }
    if rng.chance(10) {
        // The end of a character may be missing.
        text.truncate(rng.below(text.len() + 1));
    }
    text
}

// The bitmaps to draw on.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pixels {
    /// Of a bitmap that gives access to its memory: bits for each pixel and whether the top
    /// row is the first. 15 and 16 are five bits for each colour, and six for green.
    Section(u16, bool),
    /// As the screen has them.
    Screen,
    Monochrome,
}

const FORMATS: [Pixels; 13] = [
    Pixels::Section(32, true),
    Pixels::Section(32, true),
    Pixels::Section(32, false),
    Pixels::Section(24, true),
    Pixels::Section(24, false),
    Pixels::Section(16, true),
    Pixels::Section(15, true),
    Pixels::Section(8, true),
    Pixels::Section(4, true),
    Pixels::Section(1, true),
    Pixels::Screen,
    Pixels::Screen,
    Pixels::Monochrome,
];

/// A bitmap in a device context in memory.
pub struct Canvas {
    pub hdc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    bytes: usize,
}

impl Canvas {
    pub fn new(pixels: Pixels, width: i32, height: i32) -> Self {
        let mut bits = ptr::null_mut();
        let hdc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
        let bitmap = match pixels {
            Pixels::Section(depth, top_down) => {
                #[repr(C)]
                struct Info {
                    header: BITMAPINFOHEADER,
                    colours: [u32; 256],
                }
                let mut info = Info {
                    header: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: width,
                        biHeight: if top_down { -height } else { height },
                        biPlanes: 1,
                        biBitCount: if depth == 15 { 16 } else { depth },
                        biCompression: if depth == 16 { BI_BITFIELDS } else { BI_RGB },
                        ..Default::default()
                    },
                    colours: [0; 256],
                };
                if depth == 16 {
                    info.colours[..3].copy_from_slice(&[0xF800, 0x07E0, 0x001F]);
                } else if depth <= 8 {
                    let last = (1u32 << depth) - 1;
                    for (i, colour) in (0u32..).zip(&mut info.colours[..=last as usize]) {
                        *colour = if depth == 1 { i * 0xFF_FFFF } else { (i * 7 % 256) << 16 | (i * 37 % 256) << 8 | (i * 255 / last) };
                    }
                }
                unsafe { CreateDIBSection(hdc, (&raw const info).cast(), DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0) }
            }
            Pixels::Screen => unsafe {
                let screen = GetDC(ptr::null_mut());
                let bitmap = CreateCompatibleBitmap(screen, width, height);
                ReleaseDC(ptr::null_mut(), screen);
                bitmap
            },
            Pixels::Monochrome => unsafe { CreateBitmap(width, height, 1, 1, ptr::null()) },
        };
        assert!(!bitmap.is_null(), "{pixels:?} {width} {height}: {}", std::io::Error::last_os_error());
        let mut description = BITMAP::default();
        unsafe { GetObjectW(bitmap, size_of::<BITMAP>() as i32, (&raw mut description).cast()) };
        // The rows of a section are aligned to four bytes, whatever is said here.
        let row = if bits.is_null() { description.bmWidthBytes } else { (description.bmWidthBytes + 3) & !3 };
        let old = unsafe { SelectObject(hdc, bitmap) };
        Self { hdc, bitmap, old, bits: bits.cast(), bytes: (row * height) as usize }
    }

    fn write(&self, bytes: &[u8]) {
        assert_eq!(bytes.len(), self.bytes);
        unsafe {
            GdiFlush();
            if self.bits.is_null() {
                SetBitmapBits(self.bitmap, self.bytes as u32, bytes.as_ptr().cast());
            } else {
                ptr::copy_nonoverlapping(bytes.as_ptr(), self.bits, self.bytes);
            }
        }
    }

    pub fn read(&self) -> Vec<u8> {
        let mut bytes = vec![0u8; self.bytes];
        unsafe {
            GdiFlush();
            if self.bits.is_null() {
                GetBitmapBits(self.bitmap, self.bytes as i32, bytes.as_mut_ptr().cast());
            } else {
                ptr::copy_nonoverlapping(self.bits, bytes.as_mut_ptr(), self.bytes);
            }
        }
        bytes
    }

    pub fn fill_randomly(&self, seed: u64) {
        let mut rng = Rng::new(seed);
        let bytes: Vec<u8> = (0..self.bytes.div_ceil(8)).flat_map(|_| rng.next().to_le_bytes()).take(self.bytes).collect();
        self.write(&bytes);
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.hdc);
        }
    }
}

/// The description of a selected object.
fn selected(hdc: HDC, kind: u32) -> Vec<u8> {
    unsafe {
        let object = GetCurrentObject(hdc, kind);
        let size = GetObjectW(object, 0, ptr::null_mut());
        let mut bytes = vec![0u8; size.max(0) as usize];
        GetObjectW(object, size, bytes.as_mut_ptr().cast());
        // A pen that was made with ExtCreatePen has the address of no styles in it.
        bytes
    }
}

fn clip_region(hdc: HDC) -> Vec<u8> {
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        let kind = GetClipRgn(hdc, region);
        let mut bytes = vec![0u8; GetRegionData(region, 0, ptr::null_mut()) as usize];
        GetRegionData(region, bytes.len() as u32, bytes.as_mut_ptr().cast());
        DeleteObject(region);
        bytes.push(kind as u8);
        bytes
    }
}

/// What a device context remembers. Pens and brushes are left out after the original has
/// forgotten to put the old ones back.
fn device_state(hdc: HDC, pens_and_brushes: bool) -> Vec<(&'static str, Vec<u8>)> {
    let mut state = Vec::new();
    let mut add = |name, value: i64| state.push((name, value.to_le_bytes().to_vec()));
    unsafe {
        add("text align", GetTextAlign(hdc).into());
        add("text colour", GetTextColor(hdc).into());
        add("background colour", GetBkColor(hdc).into());
        add("background mode", GetBkMode(hdc).into());
        add("raster operation", GetROP2(hdc).into());
        add("fill mode", GetPolyFillMode(hdc).into());
        add("stretch mode", GetStretchBltMode(hdc).into());
        let mut pt = POINT::default();
        GetCurrentPositionEx(hdc, &mut pt);
        add("x", pt.x.into());
        add("y", pt.y.into());
        // How many times the state is saved
        let saved = SaveDC(hdc);
        RestoreDC(hdc, -1);
        add("saved", saved.into());
    }
    state.push(("clip region", clip_region(hdc)));
    state.push(("font", selected(hdc, OBJ_FONT as u32)));
    if pens_and_brushes {
        state.push(("pen", selected(hdc, OBJ_PEN as u32)));
        state.push(("brush", selected(hdc, OBJ_BRUSH as u32)));
    }
    state
}

fn gui_objects() -> (u32, u32) {
    unsafe {
        GdiFlush();
        let process = GetCurrentProcess();
        (GetGuiResources(process, GR_GDIOBJECTS), GetGuiResources(process, GR_USEROBJECTS))
    }
}

// Scripts.

#[derive(Debug, Clone)]
pub enum Op {
    Line(Point, Point, Stroke),
    PolyLine(Vec<Point>, Stroke),
    Polygon(Vec<Point>, FillStroke),
    RectangleDraw(PRectangle, FillStroke),
    RectangleFrame(PRectangle, Stroke),
    FillRectangle(PRectangle, Fill),
    FillRectangleAligned(PRectangle, Fill),
    RoundedRectangle(PRectangle, FillStroke),
    AlphaRectangle(PRectangle, f64, FillStroke),
    Gradient(PRectangle, Vec<ColourStop>, GradientOptions),
    Image(PRectangle, i32, i32, u64),
    Ellipse(PRectangle, FillStroke),
    Stadium(PRectangle, FillStroke, i32),
    /// With a pixmap or with the window's own surface, which has no bitmap.
    Pattern(PRectangle, usize),
    Copy(PRectangle, Point, usize),
    /// 0 not clipped, 1 clipped, 2 transparent; 3 more for UTF-8 in any mode.
    Text { kind: i32, rc: PRectangle, font: usize, ybase: f64, text: Vec<u8>, fore: ColourRGBA, back: ColourRGBA },
    Measure { utf8: bool, font: usize, text: Vec<u8> },
    Metrics(usize),
    SetClip(PRectangle),
    PopClip,
    Mode(SurfaceMode),
    Ask(i32),
    Flush,
    FlushDrawing,
    /// Release the window's surface and go on, at this DPI.
    Again(u32),
    NewPixMap(usize, i32, i32),
}

impl Op {
    /// Whether the system mixes colours for it.
    fn blends(&self) -> bool {
        match self {
            Self::AlphaRectangle(..) | Self::Gradient(..) | Self::Image(..) => true,
            Self::RectangleDraw(_, fs) | Self::Stadium(_, fs, _) => !fs.fill.colour.is_opaque(),
            Self::FillRectangle(_, fill) | Self::FillRectangleAligned(_, fill) => !fill.colour.is_opaque(),
            _ => false,
        }
    }
}

/// What a script draws with.
pub struct Bench {
    /// The window's surface and three pixmaps.
    pub surfaces: [Option<Box<dyn Surface>>; 4],
    pub fonts: Vec<PlatformFont>,
    /// The drawing context of the window's surface.
    pub hdc: HDC,
    pub side: Side,
    pub code_page: i32,
    pub results: Vec<f64>,
}

impl Bench {
    pub fn surface(&mut self, on: usize) -> &mut dyn Surface {
        &mut **self.surfaces[on].as_mut().expect("a surface")
    }

    fn with_other(&mut self, on: usize, other: usize, action: impl FnOnce(&mut dyn Surface, &mut dyn Surface)) {
        let mut source = self.surfaces[other].take().expect("another surface");
        action(self.surface(on), &mut *source);
        self.surfaces[other] = Some(source);
    }

    pub fn run(&mut self, on: usize, op: &Op) {
        match op {
            Op::Line(start, end, stroke) => self.surface(on).line_draw(*start, *end, *stroke),
            Op::PolyLine(pts, stroke) => self.surface(on).poly_line(pts, *stroke),
            Op::Polygon(pts, fs) => self.surface(on).polygon(pts, *fs),
            Op::RectangleDraw(rc, fs) => self.surface(on).rectangle_draw(*rc, *fs),
            Op::RectangleFrame(rc, stroke) => self.surface(on).rectangle_frame(*rc, *stroke),
            Op::FillRectangle(rc, fill) => self.surface(on).fill_rectangle(*rc, *fill),
            Op::FillRectangleAligned(rc, fill) => self.surface(on).fill_rectangle_aligned(*rc, *fill),
            Op::RoundedRectangle(rc, fs) => self.surface(on).rounded_rectangle(*rc, *fs),
            Op::AlphaRectangle(rc, corner, fs) => self.surface(on).alpha_rectangle(*rc, *corner, *fs),
            Op::Gradient(rc, stops, options) => self.surface(on).gradient_rectangle(*rc, stops, *options),
            Op::Image(rc, width, height, seed) => {
                let mut rng = Rng::new(*seed);
                let pixels: Vec<u8> = (0..width.max(&0) * height.max(&0)).flat_map(|_| (rng.next() as u32).to_le_bytes()).collect();
                self.surface(on).draw_rgba_image(*rc, *width, *height, &pixels);
            }
            Op::Ellipse(rc, fs) => self.surface(on).ellipse(*rc, *fs),
            Op::Stadium(rc, fs, ends) => self.surface(on).stadium(*rc, *fs, Ends(*ends)),
            Op::Pattern(rc, other) => self.with_other(on, *other, |surface, other| surface.fill_rectangle_pattern(*rc, other)),
            Op::Copy(rc, from, other) => self.with_other(on, *other, |surface, other| surface.copy(*rc, *from, other)),
            Op::Text { kind, rc, font, ybase, text, fore, back } => {
                let surface = self.surfaces[on].as_mut().unwrap();
                let font: Option<&dyn Font> = Some(&self.fonts[*font]);
                match kind {
                    0 => surface.draw_text_no_clip(*rc, font, *ybase, text, *fore, *back),
                    1 => surface.draw_text_clipped(*rc, font, *ybase, text, *fore, *back),
                    2 => surface.draw_text_transparent(*rc, font, *ybase, text, *fore),
                    3 => surface.draw_text_no_clip_utf8(*rc, font, *ybase, text, *fore, *back),
                    4 => surface.draw_text_clipped_utf8(*rc, font, *ybase, text, *fore, *back),
                    _ => surface.draw_text_transparent_utf8(*rc, font, *ybase, text, *fore),
                }
            }
            Op::Measure { utf8, font, text } => {
                let surface = self.surfaces[on].as_mut().unwrap();
                let font: Option<&dyn Font> = Some(&self.fonts[*font]);
                // Every position has to be written.
                let mut positions = vec![-1.0; text.len()];
                let width = if *utf8 {
                    surface.measure_widths_utf8(font, text, &mut positions);
                    surface.width_text_utf8(font, text)
                } else {
                    surface.measure_widths(font, text, &mut positions);
                    surface.width_text(font, text)
                };
                let compared = if *utf8 || self.code_page == UTF8 { whole_characters(text) } else { text.len() };
                self.results.push(width);
                self.results.extend(&positions[..compared]);
            }
            Op::Metrics(font) => {
                let surface = self.surfaces[on].as_mut().unwrap();
                let font: Option<&dyn Font> = Some(&self.fonts[*font]);
                self.results.extend([
                    surface.ascent(font),
                    surface.descent(font),
                    surface.internal_leading(font),
                    surface.height(font),
                    surface.average_char_width(font),
                ]);
            }
            Op::SetClip(rc) => self.surface(on).set_clip(*rc),
            Op::PopClip => self.surface(on).pop_clip(),
            Op::Mode(mode) => self.surface(on).set_mode(*mode),
            Op::Ask(value) => {
                let surface = self.surface(on);
                let answers = [
                    surface.supports_feature(Supports(*value)),
                    surface.initialised().into(),
                    surface.log_pixels_y(),
                    surface.pixel_divisions(),
                    surface.device_height_font(*value),
                ];
                self.results.extend(answers.map(f64::from));
            }
            Op::Flush => self.surface(on).flush_cached_state(),
            Op::FlushDrawing => self.surface(on).flush_drawing(),
            Op::Again(dpi) => {
                self.side.set_dpi(*dpi);
                let hdc = self.hdc;
                let surface = self.surface(0);
                surface.release();
                let known = surface.initialised();
                surface.init(ptr::null_mut());
                let dpi = [surface.log_pixels_y(), surface.device_height_font(1000)];
                surface.init_drawing(hdc, ptr::null_mut());
                self.results.push(f64::from(u8::from(known)));
                self.results.extend(dpi.map(f64::from));
            }
            Op::NewPixMap(slot, width, height) => {
                let pixmap = self.surface(on).allocate_pix_map(*width, *height);
                self.surfaces[*slot] = Some(pixmap);
            }
        }
    }
}

/// What to leave out of a script.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    Bitmap,
    /// Nothing can be asked of the device.
    Metafile,
    EnhancedMetafile,
}

struct Generator {
    rng: Rng,
    width: i32,
    height: i32,
    code_page: i32,
    fonts: Vec<FontChoice>,
    target: Target,
    flushes: bool,
    clips: [i32; 4],
}

/// Whether the side of a rectangle fits in 32 bits.
fn length_fits(from: f64, to: f64) -> bool {
    trunc_i32(to).checked_sub(trunc_i32(from)).is_some()
}

impl Generator {
    fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.rng.below(items.len())].clone()
    }

    fn coordinate(&mut self, size: i32) -> f64 {
        let size = f64::from(size);
        match self.rng.below(100) {
            0..=44 => self.rng.real(0.0, size),
            45..=64 => self.rng.range(0, size as i64) as f64,
            65..=79 => self.rng.fine(-2.0, size + 2.0),
            80..=92 => self.rng.real(-size, size * 2.0),
            93..=96 => self.rng.range(-70_000, 70_000) as f64,
            97 => self.rng.range(-2_000_000_000, 2_000_000_000) as f64,
            _ => self.pick(&[
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
                2_147_483_647.5,
                2_147_483_648.0,
                -2_147_483_648.5,
                -2_147_483_649.0,
                1e300,
                32_767.5,
                -32_768.5,
                134_217_727.0,
                -134_217_728.0,
                -0.0,
                -0.999,
                0.5,
                -0.5,
            ]),
        }
    }

    fn point(&mut self) -> Point {
        let x = self.coordinate(self.width);
        Point::new(x, self.coordinate(self.height))
    }

    /// A rectangle whose sides fit in 32 bits, as the original has to compute them.
    fn rect(&mut self) -> PRectangle {
        loop {
            let (a, b) = (self.point(), self.point());
            let small = self.rng.chance(30);
            let mut rc = PRectangle::new(a.x, a.y, b.x, b.y);
            if small {
                (rc.right, rc.bottom) = (rc.left + self.rng.real(0.0, 12.0), rc.top + self.rng.real(0.0, 12.0));
            }
            // Rectangles that are the wrong way round are seldom.
            if rc.right < rc.left && self.rng.chance(90) {
                (rc.left, rc.right) = (rc.right, rc.left);
            }
            if rc.bottom < rc.top && self.rng.chance(90) {
                (rc.top, rc.bottom) = (rc.bottom, rc.top);
            }
            if length_fits(rc.left, rc.right) && length_fits(rc.top, rc.bottom) {
                return rc;
            }
        }
    }

    /// Such a rectangle that does not take long to fill with pixels.
    fn rect_to_blend(&mut self, inset: f64) -> PRectangle {
        loop {
            let rc = self.rect();
            let is_quick = [rc, rc.inset(inset), pixel_align_rectangle(rc, 1)].iter().all(|rc| {
                let side = |from: f64, to: f64| i64::from(trunc_i32(to)) - i64::from(trunc_i32(from));
                let (width, height) = (side(rc.left, rc.right), side(rc.top, rc.bottom));
                let fits = i32::try_from(width).is_ok() && i32::try_from(height).is_ok();
                // More than 2 GB cannot be had at all.
                let pixels = width.abs().saturating_mul(height.abs());
                fits && !(300_000..=1 << 30).contains(&pixels)
            });
            if is_quick {
                return rc;
            }
        }
    }

    fn colour(&mut self) -> ColourRGBA {
        let colour = self.rng.next() as u32;
        let alpha = match self.rng.below(10) {
            0..=4 => 0xFF,
            5 => 0,
            6 => 1,
            _ => colour >> 24,
        };
        ColourRGBA::with_alpha(ColourRGBA::new(colour as i32), alpha)
    }

    fn stroke(&mut self) -> Stroke {
        let colour = self.colour();
        let width = match self.rng.below(10) {
            0..=3 => 1.0,
            4 => self.pick(&[0.0, 0.49, 0.5, 1.01, 1.49, 1.5, -1.0, -3.5]),
            5..=8 => self.rng.real(0.0, 8.0),
            _ => self.rng.fine(0.0, 30.0),
        };
        Stroke::new(colour, width)
    }

    fn fill_stroke(&mut self) -> FillStroke {
        FillStroke { fill: Fill::new(self.colour()), stroke: self.stroke() }
    }

    fn points(&mut self) -> Vec<Point> {
        (0..self.pick(&[0, 1, 2, 3, 3, 4, 5, 7])).map(|_| self.point()).collect()
    }

    fn text(&mut self) -> Vec<u8> {
        random_text(&mut self.rng, self.code_page)
    }

    fn font(&mut self) -> usize {
        self.rng.below(self.fonts.len())
    }

    /// A pixmap other than where this is drawn.
    fn other(&mut self, on: usize) -> usize {
        (on + self.rng.range(1, 3) as usize) % 4
    }

    fn op(&mut self, on: usize) -> Op {
        loop {
            return match self.rng.below(43) {
                0 => Op::Line(self.point(), self.point(), self.stroke()),
                1 => Op::PolyLine(self.points(), self.stroke()),
                2 | 3 => Op::Polygon(self.points(), self.fill_stroke()),
                4 | 5 => {
                    let fs = self.fill_stroke();
                    Op::RectangleDraw(self.rect_to_blend(fs.stroke.width), fs)
                }
                6 => Op::RectangleFrame(self.rect(), self.stroke()),
                7 | 8 => Op::FillRectangle(self.rect_to_blend(0.0), Fill::new(self.colour())),
                9 | 10 => Op::FillRectangleAligned(self.rect_to_blend(0.0), Fill::new(self.colour())),
                11 => Op::RoundedRectangle(self.rect(), self.fill_stroke()),
                12..=14 => {
                    let corner = self.pick(&[0.0, 1.0, 2.0, 3.0, 4.9, 5.0, 8.0, 100.0, -1.0, f64::NAN, 1e300]);
                    Op::AlphaRectangle(self.rect_to_blend(0.0), corner, self.fill_stroke())
                }
                15 | 16 => {
                    let mut stops: Vec<ColourStop> =
                        (0..self.rng.range(1, 4)).map(|_| ColourStop::new(self.rng.real(0.0, 1.0), self.colour())).collect();
                    if self.rng.chance(80) {
                        // As they should be: in order from 0 to 1
                        stops.sort_by(|a, b| a.position.total_cmp(&b.position));
                        stops.insert(0, ColourStop::new(0.0, self.colour()));
                        stops.push(ColourStop::new(1.0, self.colour()));
                    }
                    let options = self.pick(&[GradientOptions::LeftToRight, GradientOptions::TopToBottom]);
                    Op::Gradient(self.rect_to_blend(0.0), stops, options)
                }
                17 | 18 => {
                    let side = [0, 1, 2, 7, 16, 33];
                    let (width, height) = (self.pick(&side), self.pick(&side));
                    Op::Image(self.rect(), width, height, self.rng.next())
                }
                19 => Op::Ellipse(self.rect(), self.fill_stroke()),
                20 => {
                    let fs = self.fill_stroke();
                    Op::Stadium(self.rect_to_blend(fs.stroke.width), fs, self.pick(&[0, 1, 2, 0x10, 0x20, 0x12]))
                }
                21 => Op::Pattern(self.rect(), self.other(on)),
                22 | 23 => Op::Copy(self.rect(), self.point(), self.other(on)),
                24..=29 => {
                    let kind = self.rng.below(6) as i32;
                    let mut rc = self.rect();
                    if self.rng.chance(60) {
                        // Where it can be seen
                        rc.left = self.rng.real(-5.0, f64::from(self.width) / 2.0);
                        rc.right = rc.left + self.rng.real(0.0, f64::from(self.width));
                    }
                    let ybase = if self.rng.chance(80) { self.rng.real(5.0, f64::from(self.height)) } else { self.coordinate(self.height) };
                    let text = if kind < 3 { self.text() } else { random_text(&mut self.rng, UTF8) };
                    Op::Text { kind, rc, font: self.font(), ybase, text, fore: self.colour(), back: self.colour() }
                }
                30..=32 if self.target != Target::Metafile => {
                    let utf8 = self.rng.chance(40);
                    let text = if utf8 { random_text(&mut self.rng, UTF8) } else { self.text() };
                    Op::Measure { utf8, font: self.font(), text }
                }
                33 if self.target != Target::Metafile => Op::Metrics(self.font()),
                34 | 35 => {
                    self.clips[on] += 1;
                    Op::SetClip(self.rect())
                }
                // Sometimes there is none to restore.
                36 | 37 if self.clips[on] > 0 || self.rng.chance(10) => {
                    self.clips[on] = (self.clips[on] - 1).max(0);
                    Op::PopClip
                }
                38 => Op::Ask(self.rng.range(-2, 300) as i32),
                39 if self.flushes => Op::Flush,
                40 => Op::FlushDrawing,
                41 if on == 0 && self.target == Target::Bitmap && self.rng.chance(30) => Op::Again(self.pick(&[0, 96, 120, 144, 192, 480])),
                42 if self.rng.chance(30) => {
                    let (width, height) = (self.pick(&[0, 1, 8, 40, 90]), self.pick(&[0, 1, 8, 33, 60]));
                    Op::NewPixMap(self.other(on).max(1), width, height)
                }
                _ => continue,
            };
        }
    }
}

pub fn random_font(rng: &mut Rng) -> FontChoice {
    let mut pick = |items: &[i32]| items[rng.below(items.len())];
    let weight = pick(&[400, 400, 400, 700, 600, 0, 1, 100, 900, 1000, -5, 5000]);
    let quality = pick(&[0, 0, 1, 2, 3, 3, 4, 0x13]);
    let character_set = if pick(&[0, 1, 2]) > 0 { 1 } else { pick(&CHARACTER_SETS) };
    let stretch = pick(&[5, 5, 1, 9]);
    FontChoice {
        face_name: FACES[rng.below(FACES.len())].to_owned(),
        size: if rng.chance(85) { rng.real(6.0, 30.0) } else { [0.0, 0.4, -12.0, 1.0, 100.0, 72.5][rng.below(6)] },
        weight,
        italic: rng.chance(20),
        quality,
        character_set,
        stretch,
    }
}

/// A script with its fonts.
struct Script {
    fonts: Vec<FontChoice>,
    ops: Vec<(usize, Op)>,
    code_page: i32,
    dpi: u32,
    flushes: bool,
}

impl Script {
    fn new(seed: u64, target: Target, width: i32, height: i32, steps: usize) -> Self {
        let mut rng = Rng::new(seed);
        let code_page = if rng.chance(40) { UTF8 } else { CODE_PAGES[rng.below(CODE_PAGES.len())] };
        let fonts: Vec<FontChoice> = (0..4).map(|_| random_font(&mut rng)).collect();
        let dpi = [96, 96, 120, 144, 168, 192][rng.below(6)];
        let flushes = rng.chance(30);
        let mut generator = Generator { rng, width, height, code_page, fonts: fonts.clone(), target, flushes, clips: [0; 4] };
        let mut ops = vec![(0, Op::Mode(SurfaceMode::new(code_page, false)))];
        // Pixmaps have the mode of the surface that they are made for.
        ops.extend((1..4).map(|slot| (0, Op::NewPixMap(slot, 20 * slot as i32, 10 * slot as i32))));
        for _ in 0..steps {
            let on = if generator.rng.chance(75) { 0 } else { generator.rng.below(4) };
            let op = generator.op(on);
            if let Op::NewPixMap(slot, ..) = op {
                generator.clips[slot] = 0;
            }
            ops.push((on, op));
        }
        // What is on the pixmaps
        for slot in 1..4 {
            ops.push((0, Op::Copy(PRectangle::new(0.0, 0.0, width.into(), height.into()), Point::new(0.0, 0.0), slot)));
        }
        Self { fonts, ops, code_page, dpi, flushes }
    }

    fn bench(&self, side: Side, hdc: HDC) -> Bench {
        side.set_dpi(self.dpi);
        let mut surface = side.surface();
        surface.init_drawing(hdc, ptr::null_mut());
        Bench {
            surfaces: [Some(surface), None, None, None],
            fonts: self.fonts.iter().map(|font| font.allocate(side)).collect(),
            hdc,
            side,
            code_page: self.code_page,
            results: Vec::new(),
        }
    }
}

impl Bench {
    /// The end: the surfaces first, as fonts belong to the styles of a window.
    fn finish(mut self) {
        for surface in &mut self.surfaces[1..] {
            drop(surface.take());
        }
        self.surface(0).release();
        drop(self.surfaces);
        drop(self.fonts);
        self.side.set_dpi(0);
    }
}

/// How far drawing has come after one step.
#[derive(PartialEq)]
struct Snapshot {
    results: Vec<u64>,
    pixels: u64,
    state: Vec<(&'static str, Vec<u8>)>,
}

fn hash(bytes: &[u8]) -> u64 {
    let (words, rest) = bytes.as_chunks::<8>();
    let words = words.iter().map(|word| u64::from_le_bytes(*word)).chain(rest.iter().map(|&byte| u64::from(byte)));
    words.fold(0xCBF2_9CE4_8422_2325, |hash, word| (hash ^ word).wrapping_mul(0x100_0000_01B3).rotate_left(23))
}

fn snapshot(canvas: &Canvas, results: Vec<f64>, flushes: bool) -> Snapshot {
    Snapshot { results: results.into_iter().map(f64::to_bits).collect(), pixels: hash(&canvas.read()), state: device_state(canvas.hdc, !flushes) }
}

/// The scripts to run.
pub fn seeds(scripts: u64) -> std::ops::Range<u64> {
    let variable = |name| std::env::var(name).ok().and_then(|value| value.parse().ok());
    match variable("NOTEX_GDI_ORACLE_SEED") {
        Some(seed) => seed..seed + 1,
        None => 0..scripts * variable("NOTEX_GDI_ORACLE_ROUNDS").unwrap_or(1),
    }
}

/// Run a script on a bitmap with both sides. Returns how many snapshots were compared and
/// how many of them had other pixels than the one before.
fn compare_on_bitmap(seed: u64, pixels: Pixels, width: i32, height: i32, steps: usize) -> (usize, usize) {
    let mut script = Script::new(seed, Target::Bitmap, width, height, steps);
    if matches!(pixels, Pixels::Section(4 | 8, _)) {
        // Where pixels are numbers of colours, the same blending may give another result the
        // next time, also when it is the original both times.
        script.ops.retain(|(_, op)| !op.blends());
    }
    let trace = std::env::var_os("NOTEX_GDI_ORACLE_TRACE").is_some();
    let [original, port] = SIDES.map(|side| {
        let canvas = Canvas::new(pixels, width, height);
        canvas.fill_randomly(seed);
        let before = device_state(canvas.hdc, true);
        let mut bench = script.bench(side, canvas.hdc);
        let mut snapshots = vec![snapshot(&canvas, Vec::new(), script.flushes)];
        for (i, (on, op)) in script.ops.iter().enumerate() {
            if trace {
                eprintln!("{side:?} {i} on {on}: {op:?}");
            }
            let start = Instant::now();
            bench.run(*on, op);
            let results = std::mem::take(&mut bench.results);
            snapshots.push(snapshot(&canvas, results, script.flushes));
            if start.elapsed().as_millis() > 2000 {
                eprintln!("{side:?} seed {seed} took {:?} for {op:?}", start.elapsed());
            }
        }
        // A clip that was not removed holds the objects that were selected before it.
        while unsafe { RestoreDC(canvas.hdc, 1) } != 0 {}
        bench.finish();
        snapshots.push(snapshot(&canvas, Vec::new(), script.flushes));
        // Nothing of the surface is left in the device context. Restoring a clip brings back
        // the objects from when it was set, which may be ones that were deleted since.
        let after = device_state(canvas.hdc, true);
        if (side == Side::Port || !script.flushes) && !script.ops.iter().any(|(_, op)| matches!(op, Op::SetClip(_))) {
            for name in ["font", "pen", "brush", "saved"] {
                let find = |state: &[(&str, Vec<u8>)]| state.iter().find(|(part, _)| *part == name).unwrap().1.clone();
                assert!(find(&before) == find(&after), "{side:?} seed {seed}: another {name} is left selected");
            }
        }
        snapshots
    });
    assert_eq!(original.len(), port.len());
    if let Some(at) = original.iter().zip(&port).position(|(a, b)| a != b) {
        let (a, b) = (&original[at], &port[at]);
        let mut report = format!("seed {seed}, {pixels:?} {width} x {height}, code page {}, {} DPI, snapshot {at}: ", script.code_page, script.dpi);
        match at.checked_sub(1).and_then(|step| script.ops.get(step)) {
            Some((on, op)) => writeln!(report, "after step {} on {on}: {op:?}", at - 1).unwrap(),
            None => writeln!(report, "at the start or the end").unwrap(),
        }
        if a.results != b.results {
            let numbers = |results: &[u64]| results.iter().copied().map(f64::from_bits).collect::<Vec<_>>();
            writeln!(report, "results\n  original {:?}\n  port     {:?}", numbers(&a.results), numbers(&b.results)).unwrap();
        }
        if a.pixels != b.pixels {
            writeln!(report, "other pixels").unwrap();
        }
        for (a, b) in a.state.iter().zip(&b.state).filter(|(a, b)| a != b) {
            writeln!(report, "{}\n  original {:?}\n  port     {:?}", a.0, a.1, b.1).unwrap();
        }
        panic!("{report}{:#?}", script.fonts);
    }
    (original.len(), original.windows(2).filter(|pair| pair[0].pixels != pair[1].pixels).count())
}

#[test]
fn drawing_matches_original() {
    let (mut compared, mut drawn) = (0, 0);
    const SIZES: [(i32, i32); 6] = [(120, 80), (200, 60), (61, 97), (33, 200), (7, 5), (1, 1)];
    for seed in seeds(900) {
        let pixels = FORMATS[seed as usize % FORMATS.len()];
        let (width, height) = SIZES[(seed / 13) as usize % SIZES.len()];
        let (steps, changes) = compare_on_bitmap(seed, pixels, width, height, 45);
        compared += steps;
        drawn += changes;
    }
    eprintln!("compared {compared} states, {drawn} of them with new pixels");
}

// Printing.

/// An information context for a printer, which cannot print.
pub struct PrinterInfo(pub HDC);

impl PrinterInfo {
    /// One of the printers that make files, if there is one.
    pub fn find() -> Option<Self> {
        #[repr(C)]
        struct PrinterInfo4 {
            printer_name: PCWSTR,
            server_name: PCWSTR,
            attributes: u32,
        }
        const PRINTER_ENUM_LOCAL: u32 = 2;
        let (mut needed, mut count) = (0, 0);
        unsafe { EnumPrintersW(PRINTER_ENUM_LOCAL, ptr::null(), 4, ptr::null_mut(), 0, &mut needed, &mut count) };
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        if unsafe { EnumPrintersW(PRINTER_ENUM_LOCAL, ptr::null(), 4, buffer.as_mut_ptr().cast(), needed, &mut needed, &mut count) } == 0 {
            return None;
        }
        // SAFETY: the system has put as many descriptions there.
        let printers = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<PrinterInfo4>(), count as usize) };
        let name_of = |printer: &PrinterInfo4| {
            let length = (0..).find(|&i| unsafe { *printer.printer_name.add(i) } == 0).unwrap();
            String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(printer.printer_name, length) })
        };
        let printer = printers.iter().find(|printer| ["Microsoft Print to PDF", "Microsoft XPS Document Writer"].contains(&name_of(printer).as_str()))?;
        let hdc = unsafe { CreateICW(w!("WINSPOOL"), printer.printer_name, ptr::null(), ptr::null()) };
        (!hdc.is_null()).then_some(Self(hdc))
    }
}

impl Drop for PrinterInfo {
    fn drop(&mut self) {
        unsafe { DeleteDC(self.0) };
    }
}

/// The records of an enhanced metafile that describes drawing on a device.
pub fn record(reference: HDC, draw: impl FnOnce(HDC)) -> (HENHMETAFILE, Vec<u8>) {
    unsafe {
        let hdc = CreateEnhMetaFileW(reference, ptr::null(), ptr::null(), ptr::null());
        assert!(!hdc.is_null());
        draw(hdc);
        let metafile = CloseEnhMetaFile(hdc);
        assert!(!metafile.is_null());
        let mut bytes = vec![0u8; GetEnhMetaFileBits(metafile, 0, ptr::null_mut()) as usize];
        GetEnhMetaFileBits(metafile, bytes.len() as u32, bytes.as_mut_ptr());
        (metafile, bytes)
    }
}

/// The records of an enhanced metafile: their type and all their bytes, without those of
/// the original that blend nothing.
pub fn metafile_records(mut bytes: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let mut records = Vec::new();
    while bytes.len() >= 8 {
        let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let (kind, size) = (number(0), number(4) as usize);
        let mut record = bytes[..size.clamp(8, bytes.len())].to_vec();
        let unit = match kind {
            EMR_EXTTEXTOUTA => 1,
            EMR_EXTTEXTOUTW => 2,
            _ => 0,
        };
        if unit != 0 {
            // The text is followed by distances at a multiple of four bytes. GDI leaves what
            // was in its memory between them.
            let (length, text, distances) = (number(44) as usize, number(48) as usize, number(72) as usize);
            if let Some(gap) = record.get_mut(text + length * unit..distances) {
                gap.fill(0);
            }
        }
        let height = if kind == EMR_ALPHABLEND { number(36) as i32 } else { 0 };
        if kind == EMR_HEADER {
            // How many bytes and records there are
            record[48..56].fill(0);
        }
        bytes = &bytes[record.len()..];
        if height >= 0 {
            records.push((kind, record));
        }
    }
    records
}

/// Printing draws on a device whose resolution has nothing to do with any window.
#[test]
fn printing_matches_original() {
    let printer = PrinterInfo::find();
    eprintln!("{} printer", if printer.is_some() { "with a" } else { "no" });
    let screen = unsafe { CreateCompatibleDC(ptr::null_mut()) };
    let mut devices = vec![screen];
    devices.extend(printer.as_ref().map(|printer| printer.0));
    let (mut records, mut text_records) = (0, 0);
    for seed in seeds(150) {
        let reference = devices[seed as usize % devices.len()];
        let script = Script::new(seed + 1_000_000, Target::EnhancedMetafile, 300, 200, 40);
        // The first time is for the system: for characters that a font does not have, it makes
        // other fonts, which it records, unless it still remembers them.
        let [_, original, port] = [Side::Original, Side::Original, Side::Port].map(|side| {
            let mut results = Vec::new();
            let mut states = Vec::new();
            let (metafile, bytes) = record(reference, |hdc| {
                let mut bench = script.bench(side, hdc);
                bench.run(0, &Op::Ask(0));
                for (on, op) in &script.ops {
                    bench.run(*on, op);
                    states.push(device_state(hdc, !script.flushes));
                }
                results = std::mem::take(&mut bench.results);
                bench.finish();
            });
            let canvas = Canvas::new(Pixels::Section(32, true), 320, 220);
            canvas.fill_randomly(seed);
            unsafe { PlayEnhMetaFile(canvas.hdc, metafile, &RECT { left: 3, top: 4, right: 310, bottom: 215 }) };
            let pixels = canvas.read();
            unsafe { DeleteEnhMetaFile(metafile) };
            (bytes, results.into_iter().map(f64::to_bits).collect::<Vec<_>>(), states, pixels)
        });
        assert!(original.1 == port.1, "seed {seed}: other results");
        assert!(original.2 == port.2, "seed {seed}: another state");
        assert!(original.3 == port.3, "seed {seed}: other pixels");
        let [a, b] = [&original.0, &port.0].map(|bytes| metafile_records(bytes));
        // The port records where it puts the pen and the brush back.
        if !script.flushes {
            if let Some(at) = a.iter().zip(&b).position(|(a, b)| a != b) {
                panic!("seed {seed}: record {at} of {} and {}\n  original {:?}\n  port     {:?}", a.len(), b.len(), a[at], b[at]);
            }
            assert_eq!(a.len(), b.len(), "seed {seed}");
        }
        records += a.len();
        text_records += a.iter().filter(|(kind, _)| [EMR_EXTTEXTOUTA, EMR_EXTTEXTOUTW].contains(kind)).count();
    }
    unsafe { DeleteDC(screen) };
    eprintln!("compared {records} records, {text_records} of text");
    assert!(text_records > 100);
}

/// Records of the metafiles of old have an even number of bytes. After a text with an odd
/// number, GDI leaves what was in its memory.
fn clear_text_padding(bytes: &mut [u8]) {
    const META_EXTTEXTOUT: u16 = 0x0A32;
    let mut at = 18;
    while at + 6 <= bytes.len() {
        let number = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let size = (usize::from(number(at)) | usize::from(number(at + 2)) << 16) * 2;
        if number(at + 4) == META_EXTTEXTOUT {
            let (length, options) = (usize::from(number(at + 10)), u32::from(number(at + 12)));
            let text = at + if options & (ETO_OPAQUE | ETO_CLIPPED) != 0 { 22 } else { 14 };
            if length % 2 == 1 {
                bytes[text + length] = 0;
            }
        }
        at += size;
    }
}

/// The metafiles of old say that they are no display and cannot tell anything about fonts.
#[test]
fn old_metafiles_match_original() {
    for seed in seeds(60) {
        let mut script = Script::new(seed + 2_000_000, Target::Metafile, 300, 200, 30);
        script.ops.retain(|(_, op)| !script.flushes || !matches!(op, Op::Flush));
        let [original, port] = SIDES.map(|side| unsafe {
            let hdc = CreateMetaFileW(ptr::null());
            let mut bench = script.bench(side, hdc);
            bench.run(0, &Op::Ask(10));
            for (on, op) in &script.ops {
                bench.run(*on, op);
            }
            let results = std::mem::take(&mut bench.results);
            bench.finish();
            let metafile = CloseMetaFile(hdc);
            let mut bytes = vec![0u8; GetMetaFileBitsEx(metafile, 0, ptr::null_mut()) as usize];
            GetMetaFileBitsEx(metafile, bytes.len() as u32, bytes.as_mut_ptr().cast());
            DeleteMetaFile(metafile);
            clear_text_padding(&mut bytes);
            (bytes, results)
        });
        assert!(original == port, "seed {seed}: other records or results");
    }
}

// Text and fonts.

/// What the system made of a font.
pub fn font_properties(font: HFONT) -> (Vec<u8>, String) {
    unsafe {
        let hdc = CreateCompatibleDC(ptr::null_mut());
        let old = SelectObject(hdc, font);
        let mut name = [0u16; 64];
        let length = GetTextFaceW(hdc, 64, name.as_mut_ptr());
        let description = selected(hdc, OBJ_FONT as u32);
        SelectObject(hdc, old);
        DeleteDC(hdc);
        (description, String::from_utf16_lossy(&name[..length.max(1) as usize - 1]))
    }
}

/// Every face in several sizes: the description of the font, its metrics, and the positions
/// in every word in every code page.
#[test]
fn fonts_and_measures_match_original() {
    let mut installed = Vec::new();
    let (mut fonts, mut texts) = (0, 0);
    for (n, face_name) in FACES.into_iter().enumerate() {
        let mut rng = Rng::new(n as u64);
        for size in [0.0, 7.5, 10.0, 11.4999, 13.5, 24.25, 60.0] {
            let mut choice = random_font(&mut rng);
            (choice.face_name, choice.size) = (face_name.to_owned(), size);
            let measured = SIDES.map(|side| {
                let font = choice.allocate(side);
                let mut surface = side.surface();
                surface.init(ptr::null_mut());
                let mut results = Vec::new();
                let duplicate = font.0.duplicate();
                assert_eq!(duplicate.get_character_set(), font.0.get_character_set());
                assert_eq!(font.0.get_character_set().0, choice.character_set);
                let properties = [font.0.h_font(), duplicate.h_font()].map(|hfont| {
                    let properties = font_properties(hfont);
                    unsafe { DeleteObject(hfont) };
                    properties
                });
                let mut count = 0;
                {
                    let font: Option<&dyn Font> = Some(&font);
                    results.extend([surface.ascent(font), surface.descent(font), surface.internal_leading(font), surface.height(font), surface.average_char_width(font)]);
                    for code_page in CODE_PAGES {
                        surface.set_mode(SurfaceMode::new(code_page, false));
                        for word in WORDS {
                            let text = encode(code_page, word);
                            let mut positions = vec![-1.0; text.len()];
                            surface.measure_widths(font, &text, &mut positions);
                            results.extend(positions);
                            results.push(surface.width_text(font, &text));
                            count += 1;
                        }
                    }
                }
                (results, properties, count)
            });
            let [original, port] = &measured;
            assert!(original.0 == port.0, "{choice:?}: other measures");
            assert_eq!(original.1, port.1, "{choice:?}");
            assert_eq!(original.1[0], original.1[1], "{choice:?}: the copy");
            if original.1[0].1.eq_ignore_ascii_case(face_name) && !installed.contains(&face_name) {
                installed.push(face_name);
            }
            fonts += 1;
            texts += original.2;
        }
    }
    eprintln!("{fonts} fonts, {texts} texts; installed under the name asked for: {installed:?}");
}

/// Every character alone, and lengths around the limits of the stack buffers and of GDI.
#[test]
fn long_and_single_characters_match_original() {
    let choices = [FontChoice::plain("Malgun Gothic", 12.0), FontChoice::plain("Consolas", 13.0)];
    let mut texts: Vec<(i32, Vec<u8>)> = Vec::new();
    for code_page in CODE_PAGES {
        texts.extend((0..=255).map(|byte| (code_page, vec![byte])));
        // A lead byte with every trail byte
        texts.extend([0x81u8, 0xB0, 0xE0, 0xF0, 0xFE].iter().flat_map(|&lead| (0..=255).map(move |trail| (code_page, vec![b'a', lead, trail]))));
        for length in [399, 400, 401, 8191, 8192, 8193, 32_768, 65_535, 65_536, 70_001] {
            for pattern in ["a", "Wi가나 漢😀"] {
                texts.push((code_page, encode(code_page, pattern).into_iter().cycle().take(length).collect()));
            }
        }
    }
    let [original, port] = SIDES.map(|side| {
        let canvas = Canvas::new(Pixels::Section(32, true), 400, 30);
        let mut surface = side.surface();
        surface.init_drawing(canvas.hdc, ptr::null_mut());
        let mut results = Vec::new();
        for choice in &choices {
            let font = choice.allocate(side);
            let font: Option<&dyn Font> = Some(&font);
            for (code_page, text) in &texts {
                surface.set_mode(SurfaceMode::new(*code_page, false));
                let mut positions = vec![-1.0; text.len()];
                surface.measure_widths(font, text, &mut positions);
                positions.truncate(if *code_page == UTF8 { whole_characters(text) } else { text.len() });
                positions.push(surface.width_text(font, text));
                let rc = PRectangle::new(2.5, 1.0, 390.0, 28.0);
                surface.draw_text_clipped(rc, font, 20.0, text, ColourRGBA::rgb(10, 20, 30), ColourRGBA::rgb(250, 240, 230));
                results.push((positions, hash(&canvas.read())));
            }
            surface.release();
            surface.init_drawing(canvas.hdc, ptr::null_mut());
        }
        results
    });
    for (i, (a, b)) in original.iter().zip(&port).enumerate() {
        let (code_page, text) = &texts[i % texts.len()];
        assert!(a == b, "code page {code_page}, {} bytes: {:?}", text.len(), &text[..text.len().min(20)]);
    }
    eprintln!("{} texts", original.len());
}

/// Names that the original refuses or leaves without an end are not compared, but those
/// just short enough are.
#[test]
fn longest_face_names_match_original() {
    for name in ["A".repeat(31), "가".repeat(31), "😀".repeat(15), "a name of thirty-one characters".to_owned()] {
        let choice = FontChoice::plain(&name, 12.0);
        let [original, port] = SIDES.map(|side| {
            let hfont = choice.allocate(side).0.h_font();
            let properties = font_properties(hfont);
            unsafe { DeleteObject(hfont) };
            properties
        });
        assert_eq!(original, port, "{name}");
    }
    // What the original does with a longer one
    let name = CString::new("A".repeat(33)).unwrap();
    let font = unsafe { notex_gdi_original_font(name.as_ptr(), 12.0, 400, 0, 0, 0, 0, c"".as_ptr(), 5) };
    assert!(font.is_null(), "the original throws");
    assert!(!surface_gdi::font::allocate(&FontParameters {
        face_name: name.as_bytes(),
        size: 12.0,
        weight: FontWeight(400),
        italic: false,
        extra_font_flag: FontQuality(0),
        technology: Technology::Default,
        character_set: CharacterSet(0),
        locale_name: b"",
        stretch: FontStretch(5),
    })
    .h_font()
    .is_null());
}

// What the original gets wrong.

/// How many objects of GDI are left, give or take the few that the system keeps for the next
/// time, after drawing and flushing a number of times.
fn objects_left(side: Side, rounds: usize, draw: impl Fn(&mut dyn Surface, usize)) -> i64 {
    let canvas = Canvas::new(Pixels::Section(32, true), 50, 50);
    let mut surface = side.surface();
    // Whatever the system keeps is made the first time.
    surface.init_drawing(canvas.hdc, ptr::null_mut());
    draw(&mut *surface, 0);
    surface.release();
    let before = gui_objects().0;
    surface.init_drawing(canvas.hdc, ptr::null_mut());
    for round in 0..rounds {
        draw(&mut *surface, round);
    }
    surface.release();
    drop(surface);
    drop(canvas);
    // The canvas had two.
    i64::from(gui_objects().0) + 2 - i64::from(before)
}

/// The original does not delete the pen and the brush that `FlushCachedState` forgets.
#[test]
fn only_the_original_loses_objects_when_flushed() {
    let colour = ColourRGBA::rgb(1, 2, 3);
    let draw = |surface: &mut dyn Surface, round: usize| {
        surface.ellipse(PRectangle::new(1.0, 1.0, 20.0, 20.0), FillStroke::both(colour, 1.0 + (round % 3) as f64));
        surface.flush_cached_state();
    };
    let lost = objects_left(Side::Original, 100, draw);
    eprintln!("the original loses {lost} objects in 100 rounds");
    assert!(lost > 190);
    let left = objects_left(Side::Port, 100, draw);
    assert!(left.abs() < 5, "{left}");
}

/// Nor does it delete what it could not select without a device context.
#[test]
fn only_the_original_loses_objects_without_a_device_context() {
    let [original, port] = SIDES.map(|side| {
        let before = gui_objects().0;
        for _ in 0..100 {
            let mut surface = side.surface();
            surface.ellipse(PRectangle::new(1.0, 1.0, 20.0, 20.0), FillStroke::both(ColourRGBA::rgb(1, 2, 3), 2.0));
            surface.release();
        }
        i64::from(gui_objects().0) - i64::from(before)
    });
    eprintln!("the original loses {original} objects in 100 rounds without a device context");
    assert!(original > 190);
    assert!(port.abs() < 5, "{port}");
}

/// The position after a character that is cut off by the end of the text. The original
/// takes one that the system did not write, here what the last text left on the stack.
#[test]
fn cut_off_character_is_measured_by_the_port() {
    let choice = FontChoice::plain("Consolas", 13.0);
    let [original, port] = SIDES.map(|side| {
        let font = choice.allocate(side);
        let font: Option<&dyn Font> = Some(&font);
        let mut surface = side.surface();
        surface.init(ptr::null_mut());
        let mut measure = |text: &[u8]| {
            let mut positions = vec![0.0; text.len()];
            surface.measure_widths_utf8(font, text, &mut positions);
            positions
        };
        measure(&[b'x'; 50]);
        measure(b"ab\xF0\x9F")
    });
    assert_eq!(original[..2], port[..2]);
    eprintln!("after a character that is cut off: original {original:?}, port {port:?}");
    let width = port[0];
    assert!(port[2] > width * 2.0);
    assert_eq!(port[2], port[3]);
    assert_ne!(original[2..], port[2..]);
}

/// A font of another platform. The original throws after it has changed the colours, and
/// leaves the background transparent.
#[test]
fn font_of_another_platform_is_not_used() {
    struct Foreign;
    impl Font for Foreign {}
    let canvas = Canvas::new(Pixels::Section(32, true), 50, 50);
    let rc = [0.0, 0.0, 50.0, 50.0];
    unsafe {
        let surface = Side::Original.surface();
        let mut surface = surface;
        surface.init_drawing(canvas.hdc, ptr::null_mut());
        let raw = Original::of(&mut *surface);
        let font = notex_gdi_original_foreign_font();
        for font in [font, ptr::null_mut()] {
            let mut value = 5.0;
            assert_eq!(notex_gdi_original_text(raw, 2, rc.as_ptr(), font, 20.0, b"abc".as_ptr(), 3, 0x12_3456, 0), 0);
            assert_eq!(GetBkMode(canvas.hdc), TRANSPARENT as i32);
            assert_eq!(notex_gdi_original_metric(raw, 0, font, &mut value), 0);
            SetBkMode(canvas.hdc, OPAQUE as i32);
        }
        notex_gdi_original_free_font(font);
    }
    let before = device_state(canvas.hdc, true);
    let mut surface = surface_gdi::allocate();
    surface.init_drawing(canvas.hdc, ptr::null_mut());
    let pixels = canvas.read();
    for font in [None, Some(&Foreign as &dyn Font)] {
        let mut positions = [7.0; 3];
        surface.measure_widths(font, b"abc", &mut positions);
        assert_eq!(positions, [0.0; 3]);
        assert_eq!([surface.width_text(font, b"abc"), surface.ascent(font), surface.average_char_width(font)], [0.0; 3]);
        let colour = ColourRGBA::rgb(1, 2, 3);
        let rc = PRectangle::new(0.0, 0.0, 50.0, 50.0);
        surface.draw_text_transparent(rc, font, 20.0, b"abc", colour);
        surface.draw_text_no_clip(rc, font, 20.0, b"abc", colour, colour);
        surface.draw_text_clipped_utf8(rc, font, 20.0, b"abc", colour, colour);
    }
    surface.release();
    assert!(pixels == canvas.read());
    assert!(before == device_state(canvas.hdc, true));
}

/// Many windows' worth of everything, with the objects of GDI and USER counted.
#[test]
fn nothing_is_left_behind() {
    let mut counts = Vec::new();
    for round in 0..8 {
        for seed in 0..40 {
            let script = Script::new(seed + 3_000_000, Target::Bitmap, 80, 50, 60);
            let canvas = Canvas::new(Pixels::Section(32, true), 80, 50);
            let mut bench = script.bench(Side::Port, canvas.hdc);
            for (on, op) in &script.ops {
                bench.run(*on, op);
            }
            // Clips that are left over go with the device context.
            bench.finish();
        }
        eprintln!("round {round}: {:?}", gui_objects());
        counts.push(gui_objects());
    }
    let (early, late) = (counts[2], counts[7]);
    // The system keeps a few for the next time.
    assert!(early.0.abs_diff(late.0) < 5 && early.1.abs_diff(late.1) < 5, "{counts:?}");
}

// Speed.

/// Roughly how long drawing and measuring take. Run it in release mode with `--ignored`
/// and `--nocapture`.
#[test]
#[ignore = "only tells numbers"]
fn timing() {
    const LINE: &str = "    let width = surface.width_text(font, text); // 한글 주석 and a comment";
    let choice = FontChoice::plain("Consolas", 14.0);
    type Work = Box<dyn Fn(&mut dyn Surface, Option<&dyn Font>)>;
    let text_colours = (ColourRGBA::rgb(20, 30, 40), ColourRGBA::rgb(255, 255, 255));
    let rc = PRectangle::new(10.0, 10.0, 790.0, 30.0);
    let translucent = FillStroke::both(ColourRGBA::from_components(0, 100, 200, 60), 1.0);
    let works: [(&str, usize, Work); 9] = [
        ("measure a line", 20_000, Box::new(|surface, font| surface.measure_widths(font, LINE.as_bytes(), &mut [0.0; LINE.len()]))),
        ("measure a word", 50_000, Box::new(|surface, font| surface.measure_widths(font, b"surface", &mut [0.0; 7]))),
        ("width of a word", 50_000, Box::new(|surface, font| assert!(surface.width_text(font, b"surface") > 0.0))),
        ("measure 5000 bytes", 500, Box::new(|surface, font| surface.measure_widths(font, &[b'x'; 5000], &mut [0.0; 5000]))),
        ("draw a line of text", 10_000, Box::new(move |surface, font| surface.draw_text_clipped(rc, font, 25.0, LINE.as_bytes(), text_colours.0, text_colours.1))),
        ("fill a rectangle", 50_000, Box::new(move |surface, _| surface.fill_rectangle(rc, Fill::new(text_colours.0)))),
        ("translucent rectangle", 3_000, Box::new(move |surface, _| surface.alpha_rectangle(rc, 3.0, translucent))),
        ("gradient", 3_000, Box::new(move |surface, _| {
            let stops = [ColourStop::new(0.0, text_colours.0), ColourStop::new(1.0, text_colours.1)];
            surface.gradient_rectangle(rc, &stops, GradientOptions::LeftToRight);
        })),
        ("ellipse", 10_000, Box::new(move |surface, _| surface.ellipse(PRectangle::new(5.0, 5.0, 25.0, 25.0), translucent))),
    ];
    for (name, count, work) in &works {
        let mut best = [f64::MAX; 2];
        for _ in 0..5 {
            for (side, best) in SIDES.into_iter().zip(&mut best) {
                let canvas = Canvas::new(Pixels::Screen, 800, 60);
                let mut surface = side.surface();
                surface.init_drawing(canvas.hdc, ptr::null_mut());
                surface.set_mode(SurfaceMode::new(UTF8, false));
                let font = choice.allocate(side);
                let start = Instant::now();
                for _ in 0..*count {
                    work(&mut *surface, Some(&font));
                }
                unsafe { GdiFlush() };
                *best = best.min(start.elapsed().as_secs_f64() * 1e6 / *count as f64);
                surface.release();
            }
        }
        eprintln!("{name:24} original {:8.2} us  port {:8.2} us", best[0], best[1]);
    }
}
