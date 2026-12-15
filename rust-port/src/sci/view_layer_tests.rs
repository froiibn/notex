// Unit tests for the Rust port of Scintilla's view layer (stage 4a): geometry, styles,
// indicators, markers, images, view style and layout caches.
// Ported from Scintilla source code by Neil Hodgson <neilh@scintilla.org>.
// The Scintilla License.txt file describes the conditions under which this software
// may be distributed.
//
// What the original answered to long scripts is in
// tests/engine/view.rs; these check behaviour that can be stated by hand
// and the places where the port deliberately differs from the original.

use std::sync::Arc;

use super::document::{Document, ForwardRange};
use super::geometry::{cpp_clamp, cpp_max, cpp_min, double_to_u32, lround, pixel_align, pixel_align_outside, trunc_i32, ColourRGBA, ColourStop, Fill, FillStroke, PRectangle, Point, Stroke, XYPosition};
use super::indicator::{Indicator, IndicatorState};
use super::line_marker::{FoldPart, LineMarker};
use super::position_cache::{
    create_position_cache, BreakFinder, BreakFor, LineLayout, LineLayoutCache, PointEnd, Scope, SpecialRepresentations, TabStopProvider, ValidLevel,
};
use super::scintilla_types::{flag_set, CaretStyle, IndicatorStyle, LineCache, MarginType, MarkerSymbol, Supports, Wrap};
use super::style::Style;
use super::surface::{set_platform, DefaultPlatform, Ends, Font, GradientOptions, IScreenLine, IScreenLineLayout, Surface, SurfaceId, SurfaceMode, WindowId};
use super::uni_conversion::utf8_from_utf32_character;
use super::view_style::{EdgeProperties, ViewStyle};
use super::xpm::{RgbaImage, RgbaImageSet, Xpm, XpmError};

/// Records the name of each drawing call and the text of text calls; measures every
/// byte as 10 pixels wide.
#[derive(Default)]
pub(super) struct CallLog {
    pub(super) calls: Vec<&'static str>,
    pub(super) texts: Vec<Vec<u8>>,
}

impl CallLog {
    pub(super) fn count(&self, name: &str) -> usize {
        self.calls.iter().filter(|&&call| call == name).count()
    }
}

impl Surface for CallLog {
    fn init(&mut self, _wid: WindowId) {}
    fn init_drawing(&mut self, _sid: SurfaceId, _wid: WindowId) {}
    fn allocate_pix_map(&mut self, _width: i32, _height: i32) -> Box<dyn Surface> {
        Box::new(CallLog::default())
    }
    fn set_mode(&mut self, _mode: SurfaceMode) {}
    fn release(&mut self) {}
    fn supports_feature(&mut self, _feature: Supports) -> i32 {
        1
    }
    fn initialised(&mut self) -> bool {
        true
    }
    fn log_pixels_y(&mut self) -> i32 {
        96
    }
    fn pixel_divisions(&mut self) -> i32 {
        1
    }
    fn device_height_font(&mut self, points: i32) -> i32 {
        points
    }
    fn line_draw(&mut self, _start: Point, _end: Point, _stroke: Stroke) {
        self.calls.push("line_draw");
    }
    fn poly_line(&mut self, _pts: &[Point], _stroke: Stroke) {
        self.calls.push("poly_line");
    }
    fn polygon(&mut self, _pts: &[Point], _fill_stroke: FillStroke) {
        self.calls.push("polygon");
    }
    fn rectangle_draw(&mut self, _rc: PRectangle, _fill_stroke: FillStroke) {
        self.calls.push("rectangle_draw");
    }
    fn rectangle_frame(&mut self, _rc: PRectangle, _stroke: Stroke) {
        self.calls.push("rectangle_frame");
    }
    fn fill_rectangle(&mut self, _rc: PRectangle, _fill: Fill) {
        self.calls.push("fill_rectangle");
    }
    fn fill_rectangle_aligned(&mut self, _rc: PRectangle, _fill: Fill) {
        self.calls.push("fill_rectangle_aligned");
    }
    fn fill_rectangle_pattern(&mut self, _rc: PRectangle, _surface_pattern: &mut dyn Surface) {
        self.calls.push("fill_rectangle_pattern");
    }
    fn rounded_rectangle(&mut self, _rc: PRectangle, _fill_stroke: FillStroke) {
        self.calls.push("rounded_rectangle");
    }
    fn alpha_rectangle(&mut self, _rc: PRectangle, _corner_size: XYPosition, _fill_stroke: FillStroke) {
        self.calls.push("alpha_rectangle");
    }
    fn gradient_rectangle(&mut self, _rc: PRectangle, _stops: &[ColourStop], _options: GradientOptions) {
        self.calls.push("gradient_rectangle");
    }
    fn draw_rgba_image(&mut self, _rc: PRectangle, width: i32, height: i32, pixels_image: &[u8]) {
        assert!(pixels_image.len() >= (width.max(0) * height.max(0) * 4) as usize);
        self.calls.push("draw_rgba_image");
    }
    fn ellipse(&mut self, _rc: PRectangle, _fill_stroke: FillStroke) {
        self.calls.push("ellipse");
    }
    fn stadium(&mut self, _rc: PRectangle, _fill_stroke: FillStroke, _ends: Ends) {
        self.calls.push("stadium");
    }
    fn copy(&mut self, _rc: PRectangle, _from: Point, _surface_source: &mut dyn Surface) {
        self.calls.push("copy");
    }
    fn layout(&mut self, _screen_line: &dyn IScreenLine) -> Option<Box<dyn IScreenLineLayout>> {
        None
    }
    fn draw_text_no_clip(&mut self, _rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, text: &[u8], _fore: ColourRGBA, _back: ColourRGBA) {
        self.calls.push("draw_text");
        self.texts.push(text.to_vec());
    }
    fn draw_text_clipped(&mut self, _rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, text: &[u8], _fore: ColourRGBA, _back: ColourRGBA) {
        self.calls.push("draw_text");
        self.texts.push(text.to_vec());
    }
    fn draw_text_transparent(&mut self, _rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, text: &[u8], _fore: ColourRGBA) {
        self.calls.push("draw_text");
        self.texts.push(text.to_vec());
    }
    fn measure_widths(&mut self, _font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.calls.push("measure_widths");
        for (i, position) in positions.iter_mut().take(text.len()).enumerate() {
            *position = 10.0 * (i + 1) as XYPosition;
        }
    }
    fn width_text(&mut self, _font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        10.0 * text.len() as XYPosition
    }
    fn draw_text_no_clip_utf8(&mut self, _rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, text: &[u8], _fore: ColourRGBA, _back: ColourRGBA) {
        self.calls.push("draw_text");
        self.texts.push(text.to_vec());
    }
    fn draw_text_clipped_utf8(&mut self, _rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, text: &[u8], _fore: ColourRGBA, _back: ColourRGBA) {
        self.calls.push("draw_text");
        self.texts.push(text.to_vec());
    }
    fn draw_text_transparent_utf8(&mut self, _rc: PRectangle, _font: Option<&dyn Font>, _ybase: XYPosition, text: &[u8], _fore: ColourRGBA) {
        self.calls.push("draw_text");
        self.texts.push(text.to_vec());
    }
    fn measure_widths_utf8(&mut self, font: Option<&dyn Font>, text: &[u8], positions: &mut [XYPosition]) {
        self.measure_widths(font, text, positions);
    }
    fn width_text_utf8(&mut self, font: Option<&dyn Font>, text: &[u8]) -> XYPosition {
        self.width_text(font, text)
    }
    fn ascent(&mut self, _font: Option<&dyn Font>) -> XYPosition {
        12.0
    }
    fn descent(&mut self, _font: Option<&dyn Font>) -> XYPosition {
        3.0
    }
    fn internal_leading(&mut self, _font: Option<&dyn Font>) -> XYPosition {
        1.0
    }
    fn height(&mut self, _font: Option<&dyn Font>) -> XYPosition {
        15.0
    }
    fn average_char_width(&mut self, _font: Option<&dyn Font>) -> XYPosition {
        8.0
    }
    fn set_clip(&mut self, _rc: PRectangle) {
        self.calls.push("set_clip");
    }
    fn pop_clip(&mut self) {
        self.calls.push("pop_clip");
    }
    fn flush_cached_state(&mut self) {}
    fn flush_drawing(&mut self) {}
}

#[test]
fn cpp_helpers_follow_the_original_conversions() {
    assert!(cpp_max(f64::NAN, 1.0).is_nan());
    assert_eq!(cpp_max(1.0, f64::NAN), 1.0);
    assert!(cpp_min(f64::NAN, 1.0).is_nan());
    assert_eq!(cpp_clamp(5, 1, 3), 3);
    assert_eq!(cpp_clamp(0, 1, 3), 1);
    // Reversed bounds, as ViewStyle::GetFrameWidth meets them with a line height below 3.
    assert_eq!(cpp_clamp(1, 1, 0), 0);
    assert_eq!(cpp_clamp(2, 3, 1), 1);
    assert_eq!(cpp_clamp(4, 3, 1), 1);
    assert_eq!(cpp_clamp(0, 1, 0), 1);
    assert_eq!(trunc_i32(2.9), 2);
    assert_eq!(trunc_i32(-2.9), -2);
    assert_eq!(trunc_i32(f64::NAN), i32::MIN);
    assert_eq!(trunc_i32(3e9), i32::MIN);
    assert_eq!(trunc_i32(-3e9), i32::MIN);
    assert_eq!(lround(2.5), 3);
    assert_eq!(lround(-2.5), -3);
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 2_147_483_647.5, -2_147_483_648.5, 3e9] {
        assert_eq!(lround(value), 0, "{value}");
    }
    assert_eq!(lround(2_147_483_647.4), i32::MAX);
    assert_eq!(lround(-2_147_483_648.4), i32::MIN);
    assert_eq!(double_to_u32(2.9), 2);
    assert_eq!(double_to_u32(-1.0), u32::MAX);
    assert_eq!(double_to_u32(4_294_967_297.0), 1);
}

#[test]
fn geometry_aligns_and_mixes() {
    assert_eq!(pixel_align(1.5, 1), 2.0);
    assert_eq!(pixel_align(1.25, 2), 1.5);
    assert_eq!(pixel_align_outside(PRectangle::new(1.2, 2.7, 3.2, 4.9), 1), PRectangle::new(1.0, 2.0, 4.0, 4.0));
    let black = ColourRGBA::rgb(0, 0, 0);
    let white = ColourRGBA::rgb(255, 255, 255);
    assert_eq!(black.mixed_with(white), ColourRGBA::rgb(127, 127, 127));
    assert_eq!(ColourRGBA::with_alpha(white, 0x40).get_alpha(), 0x40);
    assert_eq!(ColourRGBA::from_rgb(0x123456).get_red(), 0x56);
    assert!(ColourRGBA::from_rgb(0x123456).is_opaque());
}

fn sample_xpm_lines() -> Vec<&'static [u8]> {
    vec![b"2 2 2 1", b"a c #FF0000", b"b c None", b"ab", b"ba"]
}

#[test]
fn xpm_reads_both_forms() {
    let lines = sample_xpm_lines();
    let from_lines = Xpm::from_lines(&lines).expect("valid image");
    let text = b"/* XPM */\nstatic char *x[] = {\n\"2 2 2 1\",\n\"a c #FF0000\",\n\"b c None\",\n\"ab\",\n\"ba\"};\n";
    let from_text = Xpm::from_text(text).expect("valid image");
    for xpm in [&from_lines, &from_text] {
        assert_eq!((xpm.get_width(), xpm.get_height()), (2, 2));
        assert_eq!(xpm.pixel_at(0, 0), ColourRGBA::rgb(255, 0, 0));
        assert_eq!(xpm.pixel_at(1, 0), ColourRGBA::new(0));
        assert_eq!(xpm.pixel_at(0, 1), ColourRGBA::new(0));
        assert_eq!(xpm.pixel_at(-1, 0), ColourRGBA::new(0));
        assert_eq!(xpm.pixel_at(2, 0), ColourRGBA::new(0));
    }
    // Only the opaque pixels are drawn, one run each.
    let mut surface = CallLog::default();
    from_lines.draw(&mut surface, PRectangle::new(0.0, 0.0, 10.0, 10.0));
    assert_eq!(surface.count("fill_rectangle"), 2);

    let image = RgbaImage::from_xpm(&from_lines);
    assert_eq!(image.count_bytes(), 16);
    assert_eq!(&image.pixels()[..8], &[255, 0, 0, 255, 0, 0, 0, 0]);
}

#[test]
fn xpm_reports_the_errors_the_original_throws() {
    // A negative size makes the original's vector resize throw.
    assert_eq!(Xpm::from_lines(&[b"-2 3 1 1", b"a c #102030"]), Err(XpmError::Length));
    // A text form whose strings run short is ignored, leaving an empty image.
    let short = Xpm::from_text(b"/* XPM */ {\"2 2 1 1\",\"a c #102030\",\"aa\"").expect("ignored");
    assert_eq!(short.pixel_at(0, 0), ColourRGBA::new(0));
}

#[test]
fn rgba_images_convert_and_collect() {
    let mut bgra = [0u8; 8];
    RgbaImage::bgra_from_rgba(&mut bgra, &[10, 20, 30, 255, 200, 100, 50, 0], 2);
    assert_eq!(bgra, [30, 20, 10, 255, 0, 0, 0, 0]);

    let mut image = RgbaImage::new(2, 1, 1.0, None);
    image.set_pixel(1, 0, ColourRGBA::from_components(1, 2, 3, 4));
    image.set_pixel(5, 5, ColourRGBA::rgb(9, 9, 9));
    assert_eq!(image.pixels(), &[0, 0, 0, 0, 1, 2, 3, 4]);
    // A negative size is an empty image rather than the original's length_error.
    assert_eq!(RgbaImage::new(-3, 2, 1.0, None).pixels().len(), 0);

    let mut set = RgbaImageSet::new();
    assert_eq!((set.get_width(), set.get_height()), (0, 0));
    set.add_image(1, Box::new(RgbaImage::new(4, 7, 1.0, None)));
    set.add_image(2, Box::new(RgbaImage::new(9, 3, 1.0, None)));
    assert_eq!((set.get_width(), set.get_height()), (9, 7));
    assert_eq!(set.get(2).map(RgbaImage::get_width), Some(9));
    assert!(set.get(3).is_none());
    set.clear();
    assert_eq!((set.get_width(), set.get_height()), (0, 0));
}

#[test]
fn indicator_loops_that_never_end_in_the_original_terminate() {
    let rc = PRectangle::new(0.0, 0.0, 40.0, 10.0);
    // Dots with a stroke width that rounds to 0 would step by 0 forever.
    let mut dots = Indicator::with_style(IndicatorStyle::Dots, ColourRGBA::rgb(0, 0, 255));
    dots.stroke_width = 0.2;
    let mut surface = CallLog::default();
    dots.draw(&mut surface, rc, rc, rc, IndicatorState::Normal, 0);
    assert_eq!(surface.count("fill_rectangle"), 1);

    // DotBox on a line one pixel tall would step its rows by 0 forever.
    let dot_box = Indicator::with_style(IndicatorStyle::DotBox, ColourRGBA::rgb(0, 0, 255));
    let mut surface = CallLog::default();
    dot_box.draw(&mut surface, rc, PRectangle::new(0.0, 0.0, 40.0, 2.0), rc, IndicatorState::Normal, 0);
    assert_eq!(surface.count("draw_rgba_image"), 1);

    // Squiggle draws one poly line inside a clip.
    let squiggle = Indicator::with_style(IndicatorStyle::Squiggle, ColourRGBA::rgb(0, 0, 255));
    let mut surface = CallLog::default();
    squiggle.draw(&mut surface, rc, rc, rc, IndicatorState::Normal, 0);
    assert_eq!(surface.calls, ["set_clip", "poly_line", "pop_clip"]);
}

#[test]
fn indicator_hover_and_flags() {
    let mut indicator = Indicator::with_style(IndicatorStyle::Plain, ColourRGBA::rgb(1, 2, 3));
    assert!(!indicator.is_dynamic());
    indicator.sac_hover.style = IndicatorStyle::Box;
    assert!(indicator.is_dynamic());
    indicator.set_style(IndicatorStyle::TextFore);
    assert!(indicator.overrides_text_fore());
    // Hidden and TextFore draw nothing.
    let mut surface = CallLog::default();
    let rc = PRectangle::new(0.0, 0.0, 40.0, 10.0);
    indicator.draw(&mut surface, rc, rc, rc, IndicatorState::Normal, 0);
    assert!(surface.calls.is_empty());
}

#[test]
fn markers_draw_their_symbols() {
    let rc = PRectangle::new(0.0, 0.0, 16.0, 16.0);
    let marker = LineMarker { mark_type: MarkerSymbol::Circle, ..LineMarker::default() };
    let mut surface = CallLog::default();
    marker.draw(&mut surface, rc, None, FoldPart::Undefined, MarginType::Symbol);
    assert_eq!(surface.calls, ["ellipse"]);

    let euro = LineMarker { mark_type: MarkerSymbol(MarkerSymbol::Character.0 + 0x20AC), ..LineMarker::default() };
    let mut surface = CallLog::default();
    euro.draw(&mut surface, rc, None, FoldPart::Undefined, MarginType::Symbol);
    assert_eq!(surface.texts, [b"\xE2\x82\xAC".to_vec()]);

    let mut pixmap = LineMarker::default();
    pixmap.set_xpm_lines(&sample_xpm_lines()).expect("valid image");
    assert_eq!(pixmap.mark_type, MarkerSymbol::Pixmap);
    let mut surface = CallLog::default();
    pixmap.draw(&mut surface, rc, None, FoldPart::Undefined, MarginType::Symbol);
    assert_eq!(surface.count("fill_rectangle"), 2);

    let mut image = LineMarker::default();
    image.set_rgba_image(Point::new(2.0, 2.0), 1.0, Some(&[7; 16]));
    let mut surface = CallLog::default();
    image.draw(&mut surface, rc, None, FoldPart::Undefined, MarginType::Symbol);
    assert_eq!(surface.calls, ["draw_rgba_image"]);
}

#[test]
fn utf8_from_utf32_matches_the_original_encoder() {
    let encode = |uch| {
        let (bytes, length) = utf8_from_utf32_character(uch);
        bytes[..length].to_vec()
    };
    assert_eq!(encode(0x41), b"A");
    assert_eq!(encode(0xE9), b"\xC3\xA9");
    assert_eq!(encode(0x20AC), b"\xE2\x82\xAC");
    assert_eq!(encode(0x1F600), b"\xF0\x9F\x98\x80");
}

#[test]
fn view_style_allocates_styles_and_edges() {
    set_platform(Arc::new(DefaultPlatform));
    assert_eq!(Style::new(None).spec.size, 800);
    let mut vs = ViewStyle::new(256);
    assert_eq!(vs.styles.len(), 256);
    assert!(vs.valid_style(255));
    assert!(!vs.valid_style(256));
    let first = vs.allocate_extended_styles(3);
    assert_eq!(first, 256);
    // EnsureStyle(nextExtendedStyle) makes room for one style more than allocated.
    assert_eq!(vs.styles.len(), 260);
    vs.ensure_style(300);
    assert_eq!(vs.styles.len(), 301);

    let red = ColourRGBA::rgb(255, 0, 0);
    let green = ColourRGBA::rgb(0, 255, 0);
    let blue = ColourRGBA::rgb(0, 0, 255);
    vs.add_multi_edge(10, red);
    vs.add_multi_edge(5, blue);
    vs.add_multi_edge(10, green);
    assert_eq!(vs.the_multi_edge, [EdgeProperties::new(5, blue), EdgeProperties::new(10, red), EdgeProperties::new(10, green)]);

    vs.calculate_margin_width_and_mask();
    let widths: i32 = vs.ms.iter().map(|m| m.width).sum();
    let inside = if vs.margin_inside { vs.left_margin_width } else { 0 };
    assert_eq!(vs.fixed_column_width, inside + widths);
}

#[test]
fn view_style_refresh_measures_and_copies() {
    set_platform(Arc::new(DefaultPlatform));
    let mut vs = ViewStyle::new(256);
    vs.extra_ascent = 2;
    let mut surface = CallLog::default();
    vs.refresh(&mut surface, 4);
    assert_eq!(vs.max_ascent, 12.0 + 2.0);
    assert_eq!(vs.max_descent, 3.0);
    assert_eq!(vs.line_height, 12 + 2 + 3);
    assert_eq!(vs.space_width, 10.0);
    assert_eq!(vs.tab_width, 40.0);
    assert!(vs.styles.iter().all(|style| style.font.is_some()));
    // All styles share one realised font: they have the same specification.
    assert_eq!(vs.fonts().len(), 1);

    // Measurements are not copied: a copy has none until it is refreshed itself.
    let mut copy = ViewStyle::new_copy(&vs);
    assert_eq!(copy.styles.len(), vs.styles.len());
    assert_eq!(copy.extra_ascent, 2);
    assert_eq!(copy.line_height, 1);
    copy.refresh(&mut surface, 4);
    assert_eq!(copy.line_height, vs.line_height);
}

#[test]
fn flags_are_set_when_any_of_several_bits_is() {
    assert!(flag_set(0x10, 0x30));
    assert!(!flag_set(0x01, 0x30));
    assert!(!flag_set(0x01, 0));
    let mut vs = ViewStyle::new(256);
    for (style, block) in [(1, false), (2, true), (0x11, true), (0x21, true), (0x101, false)] {
        vs.caret.style = CaretStyle(style);
        assert_eq!(vs.is_block_caret_style(), block, "{style:#x}");
    }
}

#[test]
fn view_style_elements_fall_back_to_their_base() {
    use super::scintilla_types::Element;
    let mut vs = ViewStyle::new(256);
    let colour = ColourRGBA::from_components(1, 2, 3, 4);
    let base = vs.element_colour(Element::SelectionBack);
    assert!(vs.set_element_colour(Element::SelectionBack, colour));
    assert_eq!(vs.element_colour(Element::SelectionBack), Some(colour));
    assert!(vs.element_is_set(Element::SelectionBack));
    vs.reset_element(Element::SelectionBack);
    assert_eq!(vs.element_colour(Element::SelectionBack), base);
}

struct EveryFourth;

impl TabStopProvider for EveryFourth {
    fn next_tabstop_pos(&self, _line: super::Line, x: XYPosition, tab_width: XYPosition) -> XYPosition {
        ((x / tab_width).floor() + 1.0) * tab_width
    }
}

/// A line layout of the first line of `text` with every byte 10 pixels wide.
fn layout_of(doc: &Document, max_line_length: i32) -> LineLayout {
    let line_end = doc.line_start(1);
    let mut ll = LineLayout::new(0, max_line_length);
    ll.num_chars_in_line = line_end as i32;
    ll.num_chars_before_eol = doc.line_end(0) as i32;
    for i in 0..line_end {
        ll.chars[i as usize] = doc.char_at(i);
        ll.styles[i as usize] = doc.style_index_at(i) as u8;
    }
    for i in 0..ll.num_chars_in_line {
        ll.set_value(i, 10.0);
    }
    let mut vs = ViewStyle::new(256);
    vs.tab_width = 40.0;
    ll.calculate_positions(0, &EveryFourth, &vs);
    ll
}

#[test]
fn line_layout_positions_and_wraps_words() {
    let mut doc = Document::new(0);
    doc.insert_string(0, b"abc def ghi\nx").expect("insert");
    let mut ll = layout_of(&doc, 20);
    for i in 0..=12 {
        assert_eq!(ll.get_position(i), 10.0 * i as XYPosition);
    }
    ll.wrap_line(&doc, 0, Wrap::Word, 45.0);
    assert_eq!(ll.lines, 3);
    assert_eq!((ll.line_start(1), ll.line_start(2)), (4, 8));
    assert_eq!(ll.sub_line_from_position(5, PointEnd::start), 1);
    assert_eq!(ll.sub_line_range(2, Scope::VisibleOnly).end, 11);
    assert_eq!(ll.point_from_position(6, 15, PointEnd::start), Point::new(20.0, 15.0));
    // At a wrap the position is the start of the next sub line unless the end is asked for.
    assert_eq!(ll.point_from_position(4, 15, PointEnd::start).y, 15.0);
    assert_eq!(ll.point_from_position(4, 15, PointEnd::subLineEnd).y, 0.0);
    assert_eq!(ll.find_position_from_x(26.0, super::document::Range::new(0, 11), false), 3);
    assert_eq!(ll.find_position_from_x(26.0, super::document::Range::new(0, 11), true), 2);
}

#[test]
fn line_layout_expands_tabs() {
    let mut doc = Document::new(0);
    doc.insert_string(0, b"a\tb").expect("insert");
    let ll = layout_of(&doc, 10);
    // Positions are kept as offsets from the mean width, so they are close, and never
    // below an integer they should reach.
    for (index, expected) in [(1, 10.0), (2, 40.0), (3, 50.0)] {
        let position = ll.get_position(index);
        assert!(position >= expected && position - expected < 1e-4, "{index}: {position}");
    }
}

#[test]
fn brace_highlights_are_restored() {
    let mut doc = Document::new(0);
    doc.insert_string(0, b"(a)\n").expect("insert");
    let mut ll = layout_of(&doc, 10);
    let range = ForwardRange::new(0, 4);
    ll.set_braces_highlight(range, [0, 2], 34, 7, false);
    assert_eq!(&ll.styles[..3], &[34, 0, 34]);
    assert_eq!(ll.x_highlight_guide, 7);
    ll.restore_braces_highlight(range, [0, 2], false);
    assert_eq!(&ll.styles[..3], &[0, 0, 0]);
    assert_eq!(ll.x_highlight_guide, 0);
}

#[test]
fn break_finder_splits_at_representations() {
    let mut doc = Document::new(0);
    doc.insert_string(0, b"ab\tcd").expect("insert");
    let ll = layout_of(&doc, 10);
    let mut reprs = SpecialRepresentations::default();
    reprs.set_default_representations(doc.dbcs_code_page);
    let vs = ViewStyle::new(256);
    let mut bf = BreakFinder::new(&ll, None, ForwardRange::new(0, 5), 0, 0.0, BreakFor::Text, &doc, &reprs, &vs);
    let mut segments = Vec::new();
    while bf.more() {
        let ts = bf.next();
        segments.push((ts.start, ts.length, ts.representation.map(|r| r.string_rep.clone())));
    }
    assert_eq!(segments, [(0, 2, None), (2, 1, Some(b"HT".to_vec())), (3, 2, None)]);
}

#[test]
fn special_representations_track_crlf_and_start_bytes() {
    let mut reprs = SpecialRepresentations::default();
    reprs.set_default_representations(65001);
    assert_eq!(reprs.representation_from_character(b"\x01").map(|r| r.string_rep.clone()), Some(b"SOH".to_vec()));
    assert_eq!(reprs.representation_from_character(b"\xC2\x85").map(|r| r.string_rep.clone()), Some(b"NEL".to_vec()));
    assert!(!reprs.contains_cr_lf());
    reprs.set_representation(b"\r\n", b"CRLF");
    assert!(reprs.contains_cr_lf());
    assert!(reprs.may_contain(b'\r'));
    reprs.clear_representation(b"\r\n");
    assert!(!reprs.contains_cr_lf());
    // Too long a value is ignored.
    reprs.set_representation(b"q", &[b'x'; 201]);
    assert!(reprs.get_representation(b"q").is_none());
    reprs.clear();
    assert!(!reprs.may_contain(1));
}

#[test]
fn position_cache_measures_each_short_string_once() {
    set_platform(Arc::new(DefaultPlatform));
    let mut vs = ViewStyle::new(256);
    let mut surface = CallLog::default();
    vs.refresh(&mut surface, 4);
    let cache = create_position_cache();
    let mut surface = CallLog::default();
    let mut positions = [0.0; 4];
    cache.measure_widths(&mut surface, &vs, 0, false, b"abc", &mut positions, false);
    assert_eq!(&positions[..3], &[10.0, 20.0, 30.0]);
    positions = [0.0; 4];
    cache.measure_widths(&mut surface, &vs, 0, false, b"abc", &mut positions, false);
    assert_eq!(&positions[..3], &[10.0, 20.0, 30.0]);
    assert_eq!(surface.count("measure_widths"), 1);
    // Another style is another entry.
    cache.measure_widths(&mut surface, &vs, 1, false, b"abc", &mut positions, false);
    assert_eq!(surface.count("measure_widths"), 2);
    // Without slots nothing is kept.
    cache.set_size(0);
    cache.measure_widths(&mut surface, &vs, 0, false, b"abc", &mut positions, false);
    cache.measure_widths(&mut surface, &vs, 0, false, b"abc", &mut positions, false);
    assert_eq!(surface.count("measure_widths"), 4);
}

#[test]
fn line_layout_cache_reuses_layouts_per_level() {
    let mut llc = LineLayoutCache::new();
    llc.set_level(LineCache::Document);
    let first = llc.retrieve(3, 0, 20, 1, 10, 10);
    first.lock().unwrap().validity = ValidLevel::Lines;
    let again = llc.retrieve(3, 0, 20, 1, 10, 10);
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(again.lock().unwrap().validity, ValidLevel::Lines);
    // A new style clock invalidates the text and styles of every layout.
    let restyled = llc.retrieve(3, 0, 20, 2, 10, 10);
    assert!(Arc::ptr_eq(&first, &restyled));
    assert_eq!(restyled.lock().unwrap().validity, ValidLevel::CheckTextAndStyle);
    // A longer line needs a new layout.
    let longer = llc.retrieve(3, 0, 40, 2, 10, 10);
    assert!(!Arc::ptr_eq(&first, &longer));
    llc.invalidate(ValidLevel::Invalid);
    assert_eq!(longer.lock().unwrap().validity, ValidLevel::Invalid);
}

#[test]
fn break_finder_passes_over_long_runs_and_starts_at_the_style_break() {
    let mut text = b"x".repeat(1000);
    text.extend(b"ab cd ".repeat(100));
    text.push(b'\t');
    text.extend("é".repeat(50).as_bytes());
    text.extend(b"tail\n");
    let mut doc = Document::new(0);
    doc.set_dbcs_code_page(65001);
    doc.insert_string(0, &text).expect("insert");
    let mut ll = layout_of(&doc, text.len() as i32 + 1);
    ll.styles[1000..text.len()].fill(1);
    ll.edge_column = 1500;
    let mut reprs = SpecialRepresentations::default();
    reprs.set_default_representations(doc.dbcs_code_page);
    let vs = ViewStyle::new(256);
    let last = text.len() - 1;
    let segments = |x_start: XYPosition| {
        let mut bf = BreakFinder::new(&ll, None, ForwardRange::new(0, last as crate::sci::Position), 0, x_start, BreakFor::Text, &doc, &reprs, &vs);
        let mut segments = Vec::new();
        while bf.more() {
            let ts = bf.next();
            segments.push((ts.start as usize, ts.length as usize, ts.representation.is_some()));
        }
        segments
    };
    let all = segments(0.0);
    let mut next = 0;
    for &(start, length, representation) in &all {
        assert_eq!(start, next);
        assert!(length > 0 && length < 300, "{start} {length}");
        let styles = &ll.styles[start..start + length];
        assert!(styles.iter().all(|&style| style == styles[0]), "{start} crosses a style");
        assert_eq!(representation, text[start] == b'\t');
        assert!(representation || !text[start..start + length].contains(&b'\t'));
        next += length;
    }
    assert_eq!(next, last);
    assert!(all.iter().filter(|segment| segment.0 < 1000).count() >= 10);
    // The edge column and the style change end segments.
    assert!(all.iter().any(|segment| segment.0 == 1500));
    assert!(all.iter().any(|segment| segment.0 == 1000));
    // Painting from inside the second style starts where that style starts.
    let from_middle = segments(ll.get_position(1300) as XYPosition);
    let at_style = all.iter().position(|segment| segment.0 == 1000).expect("a segment at the style");
    assert_eq!(from_middle, all[at_style..]);
}
