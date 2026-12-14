// Rust port of Scintilla's ViewStyle.h and ViewStyle.cxx: how the document is to be
// viewed (styles, markers, indicators, margins, element colours, wrapping, caret).
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Differences that follow from Rust:
// - The original's copy constructor is `ViewStyle::new_copy`; like it, it copies only
//   the fields the original lists. There is no assignment.
// - Fonts are realised in the order of `FontSpecification`'s `Ord`, which orders names
//   by text where the original orders them by address. The fonts realised and every
//   measurement are the same; only the order of the platform calls can differ. The
//   original gives a style without a font name the font that sorts first, so which
//   font that is can differ when several names are in use.
// - Places where the original has undefined behaviour (fewer styles than
//   `STYLE_DEFAULT + 1`, no font name at all, a negative extended style count) leave
//   the state unchanged instead.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::geometry::{cpp_clamp, cpp_max, cpp_min, lround, ColourRGBA, Point, XYPosition, BLACK, MAXIMUM_BYTE, WHITE};
use super::indicator::Indicator;
use super::line_marker::LineMarker;
use super::scintilla_types::{
    flag_set, indicator_numbers, marker_outline, styles_common, AnnotationVisible, CaretStyle, CursorShape, EOLAnnotationVisible, EdgeVisualStyle, Element,
    FontQuality, IndentView, IndicatorStyle, Layer, MarginType, MarkerSymbol, TabDrawMode, Technology, WhiteSpace, Wrap, WrapIndentMode, WrapVisualFlag,
    WrapVisualLocation, FONT_SIZE_MULTIPLIER, MARKER_MAX, MASK_FOLDERS, MAX_MARGIN,
};
use super::style::{CaseForce, FontMeasurements, FontSpecification, Style};
use super::surface::{platform, Font, FontParameters, Surface, LOCALE_NAME_DEFAULT};
use super::unique_string::UniqueStringSet;

// Colour component proportions of maximum 0xffU
const LIGHT: u32 = 0xc0;
// The middle point of 0..0xff is between 0x7fU and 0x80U and both are used
const MID: u32 = 0x80;
const HALF: u32 = 0x7f;
const QUARTER: u32 = 0x3f;

const START_EXTENDED_STYLES: i32 = 0x100;

pub const STYLE_DEFAULT: usize = styles_common::DEFAULT;
pub const STYLE_LINE_NUMBER: usize = styles_common::LINE_NUMBER;
pub const STYLE_BRACE_LIGHT: usize = styles_common::BRACE_LIGHT;
pub const STYLE_BRACE_BAD: usize = styles_common::BRACE_BAD;
pub const STYLE_CONTROL_CHAR: usize = styles_common::CONTROL_CHAR;
pub const STYLE_INDENT_GUIDE: usize = styles_common::INDENT_GUIDE;
pub const STYLE_CALL_TIP: usize = styles_common::CALL_TIP;
pub const STYLE_FOLD_DISPLAY_TEXT: usize = styles_common::FOLD_DISPLAY_TEXT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarginStyle {
    pub style: MarginType,
    pub back: ColourRGBA,
    pub width: i32,
    pub mask: i32,
    pub sensitive: bool,
    pub cursor: CursorShape,
}

impl Default for MarginStyle {
    fn default() -> Self {
        Self::new(MarginType::Symbol, 0, 0)
    }
}

impl MarginStyle {
    pub const fn new(style: MarginType, width: i32, mask: i32) -> Self {
        Self { style, back: ColourRGBA::new(0), width, mask, sensitive: false, cursor: CursorShape::ReverseArrow }
    }

    pub const fn shows_folding(&self) -> bool {
        (self.mask & MASK_FOLDERS) != 0
    }
}

/// A font allocated for one `FontSpecification` and its measurements.
#[derive(Clone, Default)]
pub struct FontRealised {
    pub measurements: FontMeasurements,
    pub font: Option<Arc<dyn Font>>,
}

impl std::fmt::Debug for FontRealised {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontRealised").field("measurements", &self.measurements).field("font", &self.font.is_some()).finish()
    }
}

/// `std::max_element`: the first greatest value by `<`.
fn max_element(values: &[XYPosition]) -> XYPosition {
    let mut largest = values[0];
    for &value in &values[1..] {
        if largest < value {
            largest = value;
        }
    }
    largest
}

/// `std::min_element`: the first smallest value by `<`.
fn min_element(values: &[XYPosition]) -> XYPosition {
    let mut smallest = values[0];
    for &value in &values[1..] {
        if value < smallest {
            smallest = value;
        }
    }
    smallest
}

/// "Ay" is normally strongly kerned and "fi" may be a ligature, followed by every
/// printable ASCII character.
pub const ALL_ASCII_GRAPHIC: &[u8] =
    b"Ayfi !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";

impl FontRealised {
    pub fn realise(&mut self, surface: &mut dyn Surface, zoom_level: i32, technology: Technology, fs: &FontSpecification, locale_name: &[u8]) {
        // If negative zoomLevel, ensure sizeZoomed at least minimum positive size
        self.measurements.size_zoomed = cpp_max(fs.size.wrapping_add(zoom_level.wrapping_mul(FONT_SIZE_MULTIPLIER)), FONT_SIZE_MULTIPLIER);

        let device_height = surface.device_height_font(self.measurements.size_zoomed) as f32;
        let face_name: &[u8] = fs.font_name.as_deref().unwrap_or(&[]);
        let fp = FontParameters {
            face_name,
            size: f64::from(device_height / FONT_SIZE_MULTIPLIER as f32),
            weight: fs.weight,
            italic: fs.italic,
            extra_font_flag: fs.extra_font_flag,
            technology,
            character_set: fs.character_set,
            locale_name,
            stretch: fs.stretch,
        };
        let font = platform().allocate_font(&fp);
        let font_ref = Some(&*font);

        // floor here is historical as platform layers have tweaked their values to match.
        // ceil would likely be better to ensure (nearly) all of the ink of a character is seen
        // but that would require platform layer changes.
        let ascent = surface.ascent(font_ref);
        self.measurements.ascent = ascent.floor();
        self.measurements.descent = surface.descent(font_ref).floor();

        self.measurements.capital_height = ascent - surface.internal_leading(font_ref);
        self.measurements.ave_char_width = surface.average_char_width(font_ref);
        self.measurements.monospace_character_width = self.measurements.ave_char_width;
        self.measurements.space_width = surface.width_text(font_ref, b" ");

        if fs.check_monospaced {
            let mut positions = [0.0; ALL_ASCII_GRAPHIC.len()];
            surface.measure_widths_utf8(font_ref, ALL_ASCII_GRAPHIC, &mut positions);
            // std::adjacent_difference
            for i in (1..positions.len()).rev() {
                positions[i] -= positions[i - 1];
            }
            let max_width = max_element(&positions);
            let min_width = min_element(&positions);
            let variance = max_width - min_width;
            // May need tweaking if monospace fonts vary more
            const MONOSPACE_WIDTH_EPSILON: XYPosition = 0.000001;
            let scaled_variance = MONOSPACE_WIDTH_EPSILON * min_width;
            self.measurements.monospace_ascii = variance < scaled_variance;
            self.measurements.monospace_character_width = min_width;
        } else {
            self.measurements.monospace_ascii = false;
        }
        self.font = Some(font);
    }
}

pub type FontMap = BTreeMap<FontSpecification, FontRealised>;

/// `ColourOptional`.
pub type ColourOptional = Option<ColourRGBA>;

/// `OptionalColour`.
pub fn optional_colour(w_param: usize, l_param: isize) -> ColourOptional {
    if w_param != 0 { Some(ColourRGBA::from_ip_rgb(l_param)) } else { None }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionAppearance {
    /// Is the selection visible?
    pub visible: bool,
    /// Whether to draw on base layer or over text
    pub layer: Layer,
    /// Draw selection past line end characters up to right border
    pub eol_filled: bool,
}

impl Default for SelectionAppearance {
    fn default() -> Self {
        Self { visible: true, layer: Layer::Base, eol_filled: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaretLineAppearance {
    /// Whether to draw on base layer or over text
    pub layer: Layer,
    /// Also show when non-focused
    pub always_show: bool,
    /// highlight sub line instead of whole line
    pub sub_line: bool,
    /// Non-0: draw a rectangle around line instead of filling line. Value is pixel width of frame
    pub frame: i32,
}

impl Default for CaretLineAppearance {
    fn default() -> Self {
        Self { layer: Layer::Base, always_show: false, sub_line: false, frame: 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaretAppearance {
    /// Line, block, over-strike bar ...
    pub style: CaretStyle,
    /// Width in pixels
    pub width: i32,
}

impl Default for CaretAppearance {
    fn default() -> Self {
        Self { style: CaretStyle::Line, width: 1 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrapAppearance {
    /// No wrapping, word, character, whitespace appearance
    pub state: Wrap,
    /// Show indication of wrap at line end, line start, or in margin
    pub visual_flags: WrapVisualFlag,
    /// Show indication near margin or near text
    pub visual_flags_location: WrapVisualLocation,
    /// How much indentation to show wrapping
    pub visual_start_indent: i32,
    /// WrapIndentMode::Fixed, Same, Indent, DeepIndent
    pub indent_mode: WrapIndentMode,
}

impl Default for WrapAppearance {
    fn default() -> Self {
        Self {
            state: Wrap::None,
            visual_flags: WrapVisualFlag::None,
            visual_flags_location: WrapVisualLocation::Default,
            visual_start_indent: 0,
            indent_mode: WrapIndentMode::Fixed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EdgeProperties {
    pub column: i32,
    pub colour: ColourRGBA,
}

impl EdgeProperties {
    pub const fn new(column: i32, colour: ColourRGBA) -> Self {
        Self { column, colour }
    }
}

/// `ViewStyle::CaretShape`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaretShape {
    Invisible,
    Line,
    Block,
    Bar,
}

pub type ElementMap = BTreeMap<Element, ColourOptional>;

#[derive(Debug)]
pub struct ViewStyle {
    font_names: UniqueStringSet,
    fonts: FontMap,
    pub styles: Vec<Style>,
    pub next_extended_style: i32,
    pub markers: Vec<LineMarker>,
    pub largest_marker_height: i32,
    pub indicators: Vec<Indicator>,
    pub indicators_dynamic: bool,
    pub indicators_set_fore: bool,
    pub technology: Technology,
    pub line_height: i32,
    pub line_overlap: i32,
    pub max_ascent: XYPosition,
    pub max_descent: XYPosition,
    pub ave_char_width: XYPosition,
    pub space_width: XYPosition,
    pub tab_width: XYPosition,

    pub selection: SelectionAppearance,

    pub control_char_symbol: i32,
    pub control_char_width: XYPosition,
    pub selbar: ColourRGBA,
    pub selbarlight: ColourRGBA,
    pub foldmargin_colour: ColourOptional,
    pub foldmargin_highlight_colour: ColourOptional,
    pub hotspot_underline: bool,
    /// Margins are ordered: Line Numbers, Selection Margin, Spacing Margin
    /// Spacing margin on left of text
    pub left_margin_width: i32,
    /// Spacing margin on right of text
    pub right_margin_width: i32,
    /// Mask for markers to be put into text because there is nowhere for them to go in margin
    pub mask_in_line: i32,
    /// Mask for markers that always draw in text
    pub mask_draw_in_text: i32,
    /// Mask for markers that draw on wrapped lines
    pub mask_draw_wrapped: i32,
    pub ms: Vec<MarginStyle>,
    /// Total width of margins
    pub fixed_column_width: i32,
    /// true: margin included in text view, false: separate views
    pub margin_inside: bool,
    /// Starting x position of text within the view
    pub text_start: i32,
    pub zoom_level: i32,
    pub view_whitespace: WhiteSpace,
    pub tab_draw_mode: TabDrawMode,
    pub whitespace_size: i32,
    pub view_indentation_guides: IndentView,
    pub view_eol: bool,

    pub caret: CaretAppearance,

    pub caret_line: CaretLineAppearance,

    pub some_styles_protected: bool,
    pub some_styles_force_case: bool,
    pub extra_font_flag: FontQuality,
    pub extra_ascent: i32,
    pub extra_descent: i32,
    pub margin_style_offset: i32,
    pub annotation_visible: AnnotationVisible,
    pub annotation_style_offset: i32,
    pub eol_annotation_visible: EOLAnnotationVisible,
    pub eol_annotation_style_offset: i32,
    pub brace_highlight_indicator_set: bool,
    pub brace_highlight_indicator: i32,
    pub brace_bad_light_indicator_set: bool,
    pub brace_bad_light_indicator: i32,
    pub edge_state: EdgeVisualStyle,
    pub the_edge: EdgeProperties,
    pub the_multi_edge: Vec<EdgeProperties>,
    /// the right-side padding of the number margin
    pub margin_number_padding: i32,
    /// the padding around control character text blobs
    pub ctrl_char_padding: i32,
    /// the offset so as not to clip italic characters at EOLs
    pub last_seg_italics_offset: i32,
    pub autoc_style: i32,

    pub element_colours: ElementMap,
    pub element_base_colours: ElementMap,
    pub element_allows_translucent: BTreeSet<Element>,

    pub wrap: WrapAppearance,

    pub locale_name: Vec<u8>,
}

impl Default for ViewStyle {
    fn default() -> Self {
        Self::new(Self::BASIC_STYLE_SIZE)
    }
}

impl ViewStyle {
    /// One style per possible byte value
    pub const BASIC_STYLE_SIZE: usize = 256;

    pub fn new(styles_size: usize) -> Self {
        let chrome = platform().chrome();
        let chrome_highlight = platform().chrome_highlight();
        let mut vs = Self {
            font_names: UniqueStringSet::new(),
            fonts: FontMap::new(),
            styles: (0..styles_size).map(|_| Style::default()).collect(),
            next_extended_style: START_EXTENDED_STYLES,
            markers: vec![LineMarker::default(); MARKER_MAX as usize + 1],
            // There are no image markers by default, so no need for calling CalcLargestMarkerHeight()
            largest_marker_height: 0,
            indicators: vec![Indicator::default(); indicator_numbers::MAX + 1],
            indicators_dynamic: false,
            indicators_set_fore: false,
            technology: Technology::Default,
            line_height: 1,
            line_overlap: 0,
            max_ascent: 1.0,
            max_descent: 1.0,
            ave_char_width: 0.0,
            space_width: 0.0,
            tab_width: 0.0,
            selection: SelectionAppearance::default(),
            control_char_symbol: 0,
            control_char_width: 0.0,
            selbar: chrome,
            selbarlight: chrome_highlight,
            foldmargin_colour: None,
            foldmargin_highlight_colour: None,
            hotspot_underline: true,
            left_margin_width: 1,
            right_margin_width: 1,
            mask_in_line: 0,
            mask_draw_in_text: 0,
            mask_draw_wrapped: 0,
            ms: vec![MarginStyle::default(); MAX_MARGIN + 1],
            fixed_column_width: 0,
            margin_inside: true,
            text_start: 0,
            zoom_level: 0,
            view_whitespace: WhiteSpace::Invisible,
            tab_draw_mode: TabDrawMode::LongArrow,
            whitespace_size: 1,
            view_indentation_guides: IndentView::None,
            view_eol: false,
            caret: CaretAppearance::default(),
            caret_line: CaretLineAppearance::default(),
            some_styles_protected: false,
            some_styles_force_case: false,
            extra_font_flag: FontQuality::QualityDefault,
            extra_ascent: 0,
            extra_descent: 0,
            margin_style_offset: 0,
            annotation_visible: AnnotationVisible::Hidden,
            annotation_style_offset: 0,
            eol_annotation_visible: EOLAnnotationVisible::Hidden,
            eol_annotation_style_offset: 0,
            brace_highlight_indicator_set: false,
            brace_highlight_indicator: 0,
            brace_bad_light_indicator_set: false,
            brace_bad_light_indicator: 0,
            edge_state: EdgeVisualStyle::None,
            the_edge: EdgeProperties::new(0, ColourRGBA::grey(LIGHT, MAXIMUM_BYTE)),
            the_multi_edge: Vec::new(),
            margin_number_padding: 3,
            // +3 For a blank on front and rounded edge each side
            ctrl_char_padding: 3,
            last_seg_italics_offset: 2,
            autoc_style: STYLE_DEFAULT as i32,
            element_colours: ElementMap::new(),
            element_base_colours: ElementMap::new(),
            element_allows_translucent: BTreeSet::new(),
            wrap: WrapAppearance::default(),
            locale_name: LOCALE_NAME_DEFAULT.to_vec(),
        };
        vs.reset_default_style();

        vs.indicators[0] = Indicator::with_style(IndicatorStyle::Squiggle, ColourRGBA::rgb(0, HALF, 0)); // Green
        vs.indicators[1] = Indicator::with_style(IndicatorStyle::TT, ColourRGBA::rgb(0, 0, MAXIMUM_BYTE)); // Blue
        vs.indicators[2] = Indicator::with_style(IndicatorStyle::Plain, ColourRGBA::rgb(MAXIMUM_BYTE, 0, 0)); // Red

        // Reverted to origin
        let reverted_to_origin = ColourRGBA::rgb(0x40, 0xA0, 0xBF);
        // Saved
        let saved = ColourRGBA::rgb(0x0, 0xA0, 0x0);
        // Modified
        let modified = ColourRGBA::rgb(0xFF, 0x80, 0x0);
        // Reverted to change
        let reverted_to_change = ColourRGBA::rgb(0xA0, 0xC0, 0x0);

        // Edition indicators
        let index_history = indicator_numbers::HISTORY_REVERTED_TO_ORIGIN_INSERTION;

        // Default indicators are moderately intense so they don't overwhelm text
        const ALPHA_FILL: i32 = 30;
        const ALPHA_OUTLINE: i32 = 50;
        vs.indicators[index_history] = Indicator::new(IndicatorStyle::CompositionThick, reverted_to_origin, false, ALPHA_FILL, ALPHA_OUTLINE);
        vs.indicators[index_history + 1] = Indicator::with_style(IndicatorStyle::Point, reverted_to_origin);
        vs.indicators[index_history + 2] = Indicator::new(IndicatorStyle::CompositionThick, saved, false, ALPHA_FILL, ALPHA_OUTLINE);
        vs.indicators[index_history + 3] = Indicator::with_style(IndicatorStyle::Point, saved);
        vs.indicators[index_history + 4] = Indicator::new(IndicatorStyle::CompositionThick, modified, false, ALPHA_FILL, ALPHA_OUTLINE);
        vs.indicators[index_history + 5] = Indicator::with_style(IndicatorStyle::PointTop, modified);
        vs.indicators[index_history + 6] = Indicator::new(IndicatorStyle::CompositionThick, reverted_to_change, false, ALPHA_FILL, ALPHA_OUTLINE);
        vs.indicators[index_history + 7] = Indicator::with_style(IndicatorStyle::Point, reverted_to_change);

        // Edition markers
        let history_markers = [
            (marker_outline::HISTORY_REVERTED_TO_ORIGIN, reverted_to_origin, reverted_to_origin),
            (marker_outline::HISTORY_SAVED, saved, saved),
            (marker_outline::HISTORY_MODIFIED, chrome, modified),
            (marker_outline::HISTORY_REVERTED_TO_MODIFIED, reverted_to_change, reverted_to_change),
        ];
        for (index, back, fore) in history_markers {
            vs.markers[index].back = back;
            vs.markers[index].fore = fore;
            vs.markers[index].mark_type = MarkerSymbol::Bar;
        }

        // Reasonable initial approximation
        const DEFAULT_WIDTH_CHAR: XYPosition = 8.0;
        vs.ave_char_width = DEFAULT_WIDTH_CHAR;
        vs.space_width = DEFAULT_WIDTH_CHAR;
        const DEFAULT_TAB_SPACES: XYPosition = 8.0;
        vs.tab_width = vs.space_width * DEFAULT_TAB_SPACES;

        // Default is for no selection foregrounds
        // Shades of grey for selection backgrounds
        vs.element_base_colours.insert(Element::SelectionBack, Some(ColourRGBA::grey(LIGHT, MAXIMUM_BYTE)));
        const VERY_LIGHT: u32 = 0xd7;
        vs.element_base_colours.insert(Element::SelectionAdditionalBack, Some(ColourRGBA::grey(VERY_LIGHT, MAXIMUM_BYTE)));
        const HALF_LIGHT: u32 = 0xb0;
        vs.element_base_colours.insert(Element::SelectionSecondaryBack, Some(ColourRGBA::grey(HALF_LIGHT, MAXIMUM_BYTE)));
        vs.element_base_colours.insert(Element::SelectionInactiveBack, Some(ColourRGBA::grey(MID, QUARTER)));
        vs.element_allows_translucent.extend([
            Element::SelectionText,
            Element::SelectionBack,
            Element::SelectionAdditionalText,
            Element::SelectionAdditionalBack,
            Element::SelectionSecondaryText,
            Element::SelectionSecondaryBack,
            Element::SelectionInactiveText,
            Element::SelectionInactiveBack,
            Element::SelectionInactiveAdditionalText,
            Element::SelectionInactiveAdditionalBack,
        ]);

        if let Some(style) = vs.styles.get_mut(STYLE_LINE_NUMBER) {
            style.fore = BLACK;
            style.back = chrome;
        }

        vs.element_base_colours.insert(Element::Caret, Some(BLACK));
        vs.element_base_colours.insert(Element::CaretAdditional, Some(ColourRGBA::grey(HALF, MAXIMUM_BYTE)));
        vs.element_allows_translucent.extend([Element::Caret, Element::CaretAdditional]);

        vs.element_allows_translucent.insert(Element::CaretLineBack);

        vs.element_allows_translucent.insert(Element::HotSpotActive);

        vs.ms[0] = MarginStyle::new(MarginType::Number, 0, 0);
        const WIDTH_MARKS: i32 = 16;
        vs.ms[1] = MarginStyle::new(MarginType::Symbol, WIDTH_MARKS, !MASK_FOLDERS);
        vs.ms[2] = MarginStyle::new(MarginType::Symbol, 0, 0);
        vs.calculate_margin_width_and_mask();
        vs.text_start = if vs.margin_inside { vs.fixed_column_width } else { vs.left_margin_width };
        vs.element_allows_translucent.insert(Element::WhiteSpace);
        vs
    }

    /// The copy constructor, used when printing copies the screen view style so it can
    /// be modified for printing styles.
    pub fn new_copy(source: &ViewStyle) -> Self {
        let mut vs = Self::new(source.styles.len());
        vs.styles = source.styles.clone();
        for style in &mut vs.styles {
            // Can't just copy fontName as its lifetime is relative to its owning ViewStyle
            style.spec.font_name = vs.font_names.save(style.spec.font_name.as_deref());
        }
        vs.next_extended_style = source.next_extended_style;
        vs.markers = source.markers.clone();
        vs.calc_largest_marker_height();

        vs.indicators = source.indicators.clone();

        vs.indicators_dynamic = source.indicators_dynamic;
        vs.indicators_set_fore = source.indicators_set_fore;

        vs.selection = source.selection;

        vs.foldmargin_colour = source.foldmargin_colour;
        vs.foldmargin_highlight_colour = source.foldmargin_highlight_colour;

        vs.hotspot_underline = source.hotspot_underline;

        vs.control_char_symbol = source.control_char_symbol;
        vs.control_char_width = source.control_char_width;
        vs.selbar = source.selbar;
        vs.selbarlight = source.selbarlight;
        vs.caret = source.caret;
        vs.caret_line = source.caret_line;
        vs.some_styles_protected = false;
        vs.some_styles_force_case = false;
        vs.left_margin_width = source.left_margin_width;
        vs.right_margin_width = source.right_margin_width;
        vs.ms = source.ms.clone();
        vs.mask_in_line = source.mask_in_line;
        vs.mask_draw_in_text = source.mask_draw_in_text;
        vs.mask_draw_wrapped = source.mask_draw_wrapped;
        vs.fixed_column_width = source.fixed_column_width;
        vs.margin_inside = source.margin_inside;
        vs.text_start = source.text_start;
        vs.zoom_level = source.zoom_level;
        vs.view_whitespace = source.view_whitespace;
        vs.tab_draw_mode = source.tab_draw_mode;
        vs.whitespace_size = source.whitespace_size;
        vs.view_indentation_guides = source.view_indentation_guides;
        vs.view_eol = source.view_eol;
        vs.extra_font_flag = source.extra_font_flag;
        vs.extra_ascent = source.extra_ascent;
        vs.extra_descent = source.extra_descent;
        vs.margin_style_offset = source.margin_style_offset;
        vs.annotation_visible = source.annotation_visible;
        vs.annotation_style_offset = source.annotation_style_offset;
        vs.eol_annotation_visible = source.eol_annotation_visible;
        vs.eol_annotation_style_offset = source.eol_annotation_style_offset;
        vs.brace_highlight_indicator_set = source.brace_highlight_indicator_set;
        vs.brace_highlight_indicator = source.brace_highlight_indicator;
        vs.brace_bad_light_indicator_set = source.brace_bad_light_indicator_set;
        vs.brace_bad_light_indicator = source.brace_bad_light_indicator;

        vs.edge_state = source.edge_state;
        vs.the_edge = source.the_edge;
        vs.the_multi_edge = source.the_multi_edge.clone();

        vs.margin_number_padding = source.margin_number_padding;
        vs.ctrl_char_padding = source.ctrl_char_padding;
        vs.last_seg_italics_offset = source.last_seg_italics_offset;

        vs.wrap = source.wrap;

        vs.locale_name = source.locale_name.clone();
        vs
    }

    /// The realised fonts, ordered by specification.
    pub fn fonts(&self) -> &FontMap {
        &self.fonts
    }

    pub fn calculate_margin_width_and_mask(&mut self) {
        self.fixed_column_width = if self.margin_inside { self.left_margin_width } else { 0 };
        self.mask_in_line = u32::MAX as i32;
        let mut mask_defined_markers = 0;
        for m in &self.ms {
            self.fixed_column_width = self.fixed_column_width.wrapping_add(m.width);
            if m.width > 0 {
                self.mask_in_line &= !m.mask;
            }
            mask_defined_markers |= m.mask;
        }
        self.mask_draw_in_text = 0;
        for mark_bit in 0..=MARKER_MAX {
            let mask_bit = (1u32 << mark_bit) as i32;
            match self.markers[mark_bit as usize].mark_type {
                MarkerSymbol::Empty => {
                    self.mask_in_line &= !mask_bit;
                }
                MarkerSymbol::Background | MarkerSymbol::Underline => {
                    self.mask_in_line &= !mask_bit;
                    self.mask_draw_in_text |= mask_defined_markers & mask_bit;
                }
                // Other marker types do not affect the masks
                _ => {}
            }
        }
        self.mask_draw_wrapped = 0;
        for mark_bit in 0..=MARKER_MAX {
            let mask_bit = (1u32 << mark_bit) as i32;
            if self.markers[mark_bit as usize].mark_type == MarkerSymbol::Bar {
                self.mask_draw_wrapped |= mask_bit;
            }
        }
    }

    pub fn refresh(&mut self, surface: &mut dyn Surface, tab_in_chars: i32) {
        self.fonts.clear();

        self.selbar = platform().chrome();
        self.selbarlight = platform().chrome_highlight();

        // Apply the extra font flag which controls text drawing quality to each style.
        for style in &mut self.styles {
            style.spec.extra_font_flag = self.extra_font_flag;
        }

        // Create a FontRealised object for each unique font in the styles.
        if let Some(style) = self.styles.get(STYLE_DEFAULT) {
            Self::create_and_add_font(&mut self.fonts, &style.spec);
        }
        for style in &self.styles {
            Self::create_and_add_font(&mut self.fonts, &style.spec);
        }

        // Ask platform to allocate each unique font.
        for (spec, realised) in &mut self.fonts {
            realised.realise(surface, self.zoom_level, self.technology, spec, &self.locale_name);
        }

        // Set the platform font handle and measurements for each style.
        for style in &mut self.styles {
            if let Some(fr) = Self::find(&self.fonts, &style.spec) {
                style.copy(fr.font.clone(), &fr.measurements);
            }
        }

        self.indicators_dynamic = self.indicators.iter().any(Indicator::is_dynamic);

        self.indicators_set_fore = self.indicators.iter().any(Indicator::overrides_text_fore);

        self.max_ascent = 1.0;
        self.max_descent = 1.0;
        self.find_max_ascent_descent();
        // Ensure reasonable values: lines less than 1 pixel high will not work
        self.max_ascent = cpp_max(1.0, self.max_ascent + f64::from(self.extra_ascent));
        self.max_descent = cpp_max(0.0, self.max_descent + f64::from(self.extra_descent));
        self.line_height = lround(self.max_ascent + self.max_descent);
        // lineHeight may rarely be less than 2, so can't use std::clamp
        // Allow up to a tenth of a line overlap
        const OVERLAP_FRACTION: i32 = 10;
        self.line_overlap = cpp_min(cpp_max(self.line_height / OVERLAP_FRACTION, 2), self.line_height);

        self.some_styles_protected = self.styles.iter().any(Style::is_protected);

        self.some_styles_force_case = self.styles.iter().any(|style| style.case_force != CaseForce::Mixed);

        if let Some(style) = self.styles.get(STYLE_DEFAULT) {
            self.ave_char_width = style.measurements.ave_char_width;
            self.space_width = style.measurements.space_width;
        }
        self.tab_width = self.space_width * f64::from(tab_in_chars);

        self.control_char_width = 0.0;
        if self.control_char_symbol >= i32::from(b' ') {
            let cc = [self.control_char_symbol as u8];
            // The original passes a NUL terminated string, so a symbol whose low byte
            // is 0 measures as empty.
            let text: &[u8] = if cc[0] == 0 { &[] } else { &cc };
            let font = self.styles.get(STYLE_CONTROL_CHAR).and_then(Style::font_ref);
            self.control_char_width = surface.width_text(font, text);
        }

        self.calculate_margin_width_and_mask();
        self.text_start = if self.margin_inside { self.fixed_column_width } else { self.left_margin_width };
    }

    pub fn release_all_extended_styles(&mut self) {
        self.next_extended_style = START_EXTENDED_STYLES;
    }

    pub fn allocate_extended_styles(&mut self, number_styles: i32) -> i32 {
        let start_range = self.next_extended_style;
        self.next_extended_style = self.next_extended_style.wrapping_add(number_styles);
        if let Ok(index) = usize::try_from(self.next_extended_style) {
            self.ensure_style(index);
        }
        start_range
    }

    pub fn ensure_style(&mut self, index: usize) {
        if index >= self.styles.len() {
            self.alloc_styles(index + 1);
        }
    }

    pub fn reset_default_style(&mut self) {
        let name = self.font_names.save(Some(&platform().default_font()));
        if let Some(style) = self.styles.get_mut(STYLE_DEFAULT) {
            *style = Style::new(name);
        }
    }

    pub fn clear_styles(&mut self) {
        // Reset all styles to be like the default style
        if let Some(default_style) = self.styles.get(STYLE_DEFAULT).cloned() {
            for (i, style) in self.styles.iter_mut().enumerate() {
                if i != STYLE_DEFAULT {
                    *style = default_style.clone();
                }
            }
        }
        if let Some(style) = self.styles.get_mut(STYLE_LINE_NUMBER) {
            style.back = platform().chrome();
        }

        // Set call tip fore/back to match the values previously set for call tips
        if let Some(style) = self.styles.get_mut(STYLE_CALL_TIP) {
            style.back = WHITE;
            style.fore = ColourRGBA::grey(MID, MAXIMUM_BYTE);
        }
    }

    /// `SetStyleFontName`; `None` is the original's null pointer.
    pub fn set_style_font_name(&mut self, style_index: usize, name: Option<&[u8]>) {
        let saved = self.font_names.save(name);
        if let Some(style) = self.styles.get_mut(style_index) {
            style.spec.font_name = saved;
        }
    }

    /// The look of an indicator of a document. An application can fill one that does not
    /// exist, for which the original reads what is behind its array.
    pub fn indicator(&self, number: i32) -> Option<&Indicator> {
        usize::try_from(number).ok().and_then(|number| self.indicators.get(number))
    }

    pub fn set_font_locale_name(&mut self, name: &[u8]) {
        self.locale_name = name.iter().position(|&byte| byte == 0).map_or(name, |nul| &name[..nul]).to_vec();
    }

    pub fn protection_active(&self) -> bool {
        self.some_styles_protected
    }

    pub fn external_margin_width(&self) -> i32 {
        if self.margin_inside { 0 } else { self.fixed_column_width }
    }

    pub fn margin_from_location(&self, pt: Point) -> i32 {
        let mut x: XYPosition = if self.margin_inside { 0.0 } else { -f64::from(self.fixed_column_width) };
        for (i, m) in self.ms.iter().enumerate() {
            if (pt.x >= x) && (pt.x < x + f64::from(m.width)) {
                return i as i32;
            }
            x += f64::from(m.width);
        }
        -1
    }

    pub fn valid_style(&self, style_index: usize) -> bool {
        style_index < self.styles.len()
    }

    pub fn calc_largest_marker_height(&mut self) {
        self.largest_marker_height = 0;
        for marker in &self.markers {
            match marker.mark_type {
                MarkerSymbol::Pixmap => {
                    if let Some(pxpm) = &marker.pxpm
                        && pxpm.get_height() > self.largest_marker_height
                    {
                        self.largest_marker_height = pxpm.get_height();
                    }
                }
                MarkerSymbol::RgbaImage => {
                    if let Some(image) = &marker.image
                        && image.get_height() > self.largest_marker_height
                    {
                        self.largest_marker_height = image.get_height();
                    }
                }
                MarkerSymbol::Bar => {
                    self.largest_marker_height = self.line_height.wrapping_add(2);
                }
                // Only images have their own natural heights
                _ => {}
            }
        }
    }

    pub fn get_frame_width(&self) -> i32 {
        cpp_clamp(self.caret_line.frame, 1, self.line_height / 3)
    }

    pub fn is_line_frame_opaque(&self, caret_active: bool, line_contains_caret: bool) -> bool {
        self.caret_line.frame != 0
            && (caret_active || self.caret_line.always_show)
            && self.element_colour(Element::CaretLineBack).is_some()
            && (self.caret_line.layer == Layer::Base)
            && line_contains_caret
    }

    /// See if something overrides the line background colour: Either if caret is on the
    /// line and background colour is set for that, or if a marker is defined that forces
    /// its background colour onto the line, or if a marker is defined but has no
    /// selection margin in which to display itself (as long as it's not an
    /// MarkerSymbol::Empty marker). These are checked in order with the earlier taking
    /// precedence. When multiple markers cause background override, the colour for the
    /// highest numbered one is used.
    pub fn background(&self, marks_of_line: i32, caret_active: bool, line_contains_caret: bool) -> ColourOptional {
        let mut background = None;
        if self.caret_line.frame == 0 && (caret_active || self.caret_line.always_show) && (self.caret_line.layer == Layer::Base) && line_contains_caret {
            background = self.element_colour(Element::CaretLineBack);
        }
        if background.is_none() && marks_of_line != 0 {
            let mut marks = marks_of_line;
            let mut mark_bit = 0;
            while (mark_bit <= MARKER_MAX) && marks != 0 {
                let marker = &self.markers[mark_bit as usize];
                if (marks & 1) != 0 && (marker.mark_type == MarkerSymbol::Background) && (marker.layer == Layer::Base) {
                    background = Some(marker.back);
                }
                marks >>= 1;
                mark_bit += 1;
            }
        }
        if background.is_none() && self.mask_in_line != 0 {
            let mut marks_masked = marks_of_line & self.mask_in_line;
            if marks_masked != 0 {
                let mut mark_bit = 0;
                while (mark_bit <= MARKER_MAX) && marks_masked != 0 {
                    let marker = &self.markers[mark_bit as usize];
                    if (marks_masked & 1) != 0 && (marker.layer == Layer::Base) {
                        background = Some(marker.back);
                    }
                    marks_masked >>= 1;
                    mark_bit += 1;
                }
            }
        }
        background.map(|colour| colour.opaque())
    }

    pub fn selection_background_drawn(&self) -> bool {
        self.selection.layer == Layer::Base
    }

    pub fn selection_text_drawn(&self) -> bool {
        self.element_is_set(Element::SelectionText)
            || self.element_is_set(Element::SelectionAdditionalText)
            || self.element_is_set(Element::SelectionSecondaryText)
            || self.element_is_set(Element::SelectionInactiveText)
            || self.element_is_set(Element::SelectionInactiveAdditionalText)
    }

    pub fn whitespace_background_drawn(&self) -> bool {
        (self.view_whitespace != WhiteSpace::Invisible) && self.element_is_set(Element::WhiteSpaceBack)
    }

    pub fn white_space_visible(&self, in_indent: bool) -> bool {
        (!in_indent && self.view_whitespace == WhiteSpace::VisibleAfterIndent)
            || (in_indent && self.view_whitespace == WhiteSpace::VisibleOnlyInIndent)
            || self.view_whitespace == WhiteSpace::VisibleAlways
    }

    pub fn wrap_colour(&self) -> ColourRGBA {
        self.element_colour(Element::WhiteSpace).unwrap_or_else(|| self.styles.get(STYLE_DEFAULT).map_or(BLACK, |style| style.fore))
    }

    /// Insert new edge in sorted order.
    pub fn add_multi_edge(&mut self, column: i32, colour: ColourRGBA) {
        let edge_new = EdgeProperties::new(column, colour);
        let position = self.the_multi_edge.partition_point(|edge| edge.column <= column);
        self.the_multi_edge.insert(position, edge_new);
    }

    pub fn element_colour(&self, element: Element) -> ColourOptional {
        if let Some(Some(colour)) = self.element_colours.get(&element) {
            return Some(*colour);
        }
        if let Some(Some(colour)) = self.element_base_colours.get(&element) {
            return Some(*colour);
        }
        None
    }

    /// Like `element_colour` but never empty: when not found return opaque black.
    pub fn element_colour_forced(&self, element: Element) -> ColourRGBA {
        self.element_colour(element).unwrap_or(BLACK)
    }

    pub fn element_allows_translucent(&self, element: Element) -> bool {
        self.element_allows_translucent.contains(&element)
    }

    pub fn reset_element(&mut self, element: Element) -> bool {
        let changed = matches!(self.element_colours.get(&element), Some(Some(_)));
        self.element_colours.remove(&element);
        changed
    }

    fn set_element_map_colour(elements: &mut ElementMap, element: Element, colour: ColourRGBA) -> bool {
        let changed = match elements.get(&element) {
            None => true,
            Some(existing) => existing.is_some_and(|existing| existing != colour),
        };
        elements.insert(element, Some(colour));
        changed
    }

    pub fn set_element_colour(&mut self, element: Element, colour: ColourRGBA) -> bool {
        Self::set_element_map_colour(&mut self.element_colours, element, colour)
    }

    pub fn set_element_colour_optional(&mut self, element: Element, w_param: usize, l_param: isize) -> bool {
        if w_param != 0 {
            return self.set_element_colour(element, ColourRGBA::from_ip_rgb(l_param));
        }
        self.reset_element(element)
    }

    pub fn set_element_rgb(&mut self, element: Element, rgb: i32) {
        let current = self.element_colour(element).unwrap_or(ColourRGBA::from_components(0, 0, 0, 0));
        self.element_colours.insert(element, Some(ColourRGBA::with_alpha(ColourRGBA::new(rgb), u32::from(current.get_alpha()))));
    }

    pub fn set_element_alpha(&mut self, element: Element, alpha: i32) {
        let current = self.element_colour(element).unwrap_or(ColourRGBA::from_components(0, 0, 0, 0));
        self.element_colours.insert(element, Some(ColourRGBA::with_alpha(current, cpp_min(alpha as u32, MAXIMUM_BYTE))));
    }

    pub fn element_is_set(&self, element: Element) -> bool {
        matches!(self.element_colours.get(&element), Some(Some(_)))
    }

    pub fn set_element_base(&mut self, element: Element, colour: ColourRGBA) -> bool {
        Self::set_element_map_colour(&mut self.element_base_colours, element, colour)
    }

    pub fn set_wrap_state(&mut self, wrap_state: Wrap) -> bool {
        let changed = self.wrap.state != wrap_state;
        self.wrap.state = wrap_state;
        changed
    }

    pub fn set_wrap_visual_flags(&mut self, wrap_visual_flags: WrapVisualFlag) -> bool {
        let changed = self.wrap.visual_flags != wrap_visual_flags;
        self.wrap.visual_flags = wrap_visual_flags;
        changed
    }

    pub fn set_wrap_visual_flags_location(&mut self, wrap_visual_flags_location: WrapVisualLocation) -> bool {
        let changed = self.wrap.visual_flags_location != wrap_visual_flags_location;
        self.wrap.visual_flags_location = wrap_visual_flags_location;
        changed
    }

    pub fn set_wrap_visual_start_indent(&mut self, wrap_visual_start_indent: i32) -> bool {
        let changed = self.wrap.visual_start_indent != wrap_visual_start_indent;
        self.wrap.visual_start_indent = wrap_visual_start_indent;
        changed
    }

    pub fn set_wrap_indent_mode(&mut self, wrap_indent_mode: WrapIndentMode) -> bool {
        let changed = self.wrap.indent_mode != wrap_indent_mode;
        self.wrap.indent_mode = wrap_indent_mode;
        changed
    }

    pub fn is_block_caret_style(&self) -> bool {
        ((self.caret.style.0 & CaretStyle::InsMask.0) == CaretStyle::Block.0)
            || flag_set(self.caret.style.0, CaretStyle::OverstrikeBlock.0 | CaretStyle::Curses.0)
    }

    pub fn is_caret_visible(&self, is_main_selection: bool) -> bool {
        self.caret.width > 0
            && ((self.caret.style.0 & CaretStyle::InsMask.0) != CaretStyle::Invisible.0
                // only draw additional selections in curses mode
                || (flag_set(self.caret.style.0, CaretStyle::Curses.0) && !is_main_selection))
    }

    pub fn draw_caret_inside_selection(&self, in_overstrike: bool, ime_caret_block_override: bool) -> bool {
        if flag_set(self.caret.style.0, CaretStyle::BlockAfter.0) {
            return false;
        }
        ((self.caret.style.0 & CaretStyle::InsMask.0) == CaretStyle::Block.0)
            || (in_overstrike && flag_set(self.caret.style.0, CaretStyle::OverstrikeBlock.0))
            || ime_caret_block_override
            || flag_set(self.caret.style.0, CaretStyle::Curses.0)
    }

    pub fn caret_shape_for_mode(&self, in_overstrike: bool, is_main_selection: bool) -> CaretShape {
        if in_overstrike {
            return if flag_set(self.caret.style.0, CaretStyle::OverstrikeBlock.0) { CaretShape::Block } else { CaretShape::Bar };
        }

        if flag_set(self.caret.style.0, CaretStyle::Curses.0) && !is_main_selection {
            return CaretShape::Block;
        }

        match self.caret.style.0 & CaretStyle::InsMask.0 {
            0 => CaretShape::Invisible,
            1 => CaretShape::Line,
            2 => CaretShape::Block,
            _ => CaretShape::Line,
        }
    }

    fn alloc_styles(&mut self, size_new: usize) {
        let mut i = self.styles.len();
        self.styles.resize_with(size_new, Style::default);
        if self.styles.len() > STYLE_DEFAULT {
            let default_style = self.styles[STYLE_DEFAULT].clone();
            while i < size_new {
                if i != STYLE_DEFAULT {
                    self.styles[i] = default_style.clone();
                }
                i += 1;
            }
        }
    }

    fn create_and_add_font(fonts: &mut FontMap, fs: &FontSpecification) {
        if fs.font_name.is_some() && !fonts.contains_key(fs) {
            fonts.insert(fs.clone(), FontRealised::default());
        }
    }

    fn find<'a>(fonts: &'a FontMap, fs: &FontSpecification) -> Option<&'a FontRealised> {
        if fs.font_name.is_none() {
            // Invalid specification so return arbitrary object
            return fonts.values().next();
        }
        fonts.get(fs)
    }

    fn find_max_ascent_descent(&mut self) {
        for (i, style) in self.styles.iter().enumerate() {
            if i == STYLE_CALL_TIP || (self.autoc_style != STYLE_DEFAULT as i32 && i as i64 == i64::from(self.autoc_style)) {
                continue;
            }
            self.max_ascent = cpp_max(style.measurements.ascent, self.max_ascent);
            self.max_descent = cpp_max(style.measurements.descent, self.max_descent);
        }
    }
}
