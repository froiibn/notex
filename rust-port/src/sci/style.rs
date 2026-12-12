// Rust port of Scintilla's Style.h and Style.cxx: the font and colour style for a class
// of text.
// Copyright 1998-2001 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// The original `Style` inherits `FontSpecification` and `FontMeasurements`; here they are
// the fields `spec` and `measurements`. The original orders font specifications by the
// address of the font name, which only makes sense within one view style where equal
// names share one string. Names are ordered by their text here (and by address only for
// equal text from different sets) so the order of font realisation is deterministic;
// the set of fonts and every measurement are unchanged.

use std::cmp::Ordering;
use std::sync::Arc;

use super::geometry::{ColourRGBA, XYPosition, BLACK, WHITE};
use super::scintilla_types::{sci_enum, CharacterSet, FontQuality, FontStretch, FontWeight, FONT_SIZE_MULTIPLIER};
use super::surface::{platform, Font};
use super::unique_string::UniqueString;

/// A font name that compares by identity like the original's pointer.
fn same_name(a: &Option<UniqueString>, b: &Option<UniqueString>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

fn order_names(a: &Option<UniqueString>, b: &Option<UniqueString>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(x), Some(y)) => {
            if Arc::ptr_eq(x, y) {
                Ordering::Equal
            } else {
                x.as_ref().cmp(y.as_ref()).then_with(|| x.as_ptr().cmp(&y.as_ptr()))
            }
        }
    }
}

/// What distinguishes one font from another.
#[derive(Debug, Clone)]
pub struct FontSpecification {
    /// Allocated by a `ViewStyle` and may be absent.
    pub font_name: Option<UniqueString>,
    pub size: i32,
    pub weight: FontWeight,
    pub stretch: FontStretch,
    pub italic: bool,
    pub character_set: CharacterSet,
    pub extra_font_flag: FontQuality,
    pub check_monospaced: bool,
}

impl FontSpecification {
    pub const SENSIBLE_FONT_SIZE: i32 = 10;
    pub const DEFAULT_FONT_SIZE: i32 = 10 * FONT_SIZE_MULTIPLIER;

    pub fn new(font_name: Option<UniqueString>, size: i32) -> Self {
        Self {
            font_name,
            size,
            weight: FontWeight::Normal,
            stretch: FontStretch::Normal,
            italic: false,
            character_set: CharacterSet::Default,
            extra_font_flag: FontQuality::QualityDefault,
            check_monospaced: false,
        }
    }
}

impl PartialEq for FontSpecification {
    fn eq(&self, other: &Self) -> bool {
        same_name(&self.font_name, &other.font_name)
            && self.weight == other.weight
            && self.italic == other.italic
            && self.size == other.size
            && self.stretch == other.stretch
            && self.character_set == other.character_set
            && self.extra_font_flag == other.extra_font_flag
            && self.check_monospaced == other.check_monospaced
    }
}

impl Eq for FontSpecification {}

impl Ord for FontSpecification {
    fn cmp(&self, other: &Self) -> Ordering {
        order_names(&self.font_name, &other.font_name)
            .then_with(|| self.weight.cmp(&other.weight))
            // Upright before italic.
            .then_with(|| self.italic.cmp(&other.italic))
            .then_with(|| self.size.cmp(&other.size))
            .then_with(|| self.stretch.cmp(&other.stretch))
            .then_with(|| self.character_set.cmp(&other.character_set))
            .then_with(|| self.extra_font_flag.cmp(&other.extra_font_flag))
            .then_with(|| self.check_monospaced.cmp(&other.check_monospaced))
    }
}

impl PartialOrd for FontSpecification {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The measurements of a realised font.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMeasurements {
    pub ascent: XYPosition,
    pub descent: XYPosition,
    /// Top of capital letter to baseline: ascent - internal leading.
    pub capital_height: XYPosition,
    pub ave_char_width: XYPosition,
    pub monospace_character_width: XYPosition,
    pub space_width: XYPosition,
    pub monospace_ascii: bool,
    pub size_zoomed: i32,
}

impl Default for FontMeasurements {
    fn default() -> Self {
        Self {
            ascent: 1.0,
            descent: 1.0,
            capital_height: 1.0,
            ave_char_width: 1.0,
            monospace_character_width: 1.0,
            space_width: 1.0,
            monospace_ascii: false,
            size_zoomed: 2,
        }
    }
}

sci_enum!(
    /// `Style::CaseForce`. An application may set any number, and others are like `Mixed`.
    CaseForce { Mixed = 0, Upper = 1, Lower = 2, Camel = 3 }
);

/// The font and colours of one style.
#[derive(Clone)]
pub struct Style {
    pub spec: FontSpecification,
    pub measurements: FontMeasurements,
    pub fore: ColourRGBA,
    pub back: ColourRGBA,
    pub eol_filled: bool,
    pub underline: bool,
    pub case_force: CaseForce,
    pub visible: bool,
    pub changeable: bool,
    pub hotspot: bool,
    /// UTF-8 text shown instead of invisible text, NUL terminated.
    pub invisible_representation: [u8; Style::MAX_REPRESENTATION_LENGTH],
    pub font: Option<Arc<dyn Font>>,
}

impl std::fmt::Debug for Style {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Style")
            .field("spec", &self.spec)
            .field("measurements", &self.measurements)
            .field("fore", &self.fore)
            .field("back", &self.back)
            .field("visible", &self.visible)
            .field("font", &self.font.is_some())
            .finish_non_exhaustive()
    }
}

impl Default for Style {
    fn default() -> Self {
        Self::new(None)
    }
}

/// `Platform::DefaultFontSize`, which the original guards against exceptions.
fn default_font_size() -> i32 {
    platform().default_font_size()
}

impl Style {
    /// UTF-8 + NUL.
    pub const MAX_REPRESENTATION_LENGTH: usize = 5;

    pub fn new(font_name: Option<UniqueString>) -> Self {
        Self {
            spec: FontSpecification::new(font_name, default_font_size().wrapping_mul(FONT_SIZE_MULTIPLIER)),
            measurements: FontMeasurements::default(),
            fore: BLACK,
            back: WHITE,
            eol_filled: false,
            underline: false,
            case_force: CaseForce::Mixed,
            visible: true,
            changeable: true,
            hotspot: false,
            invisible_representation: [0; Style::MAX_REPRESENTATION_LENGTH],
            font: None,
        }
    }

    pub fn copy(&mut self, font: Option<Arc<dyn Font>>, fm: &FontMeasurements) {
        self.font = font;
        self.measurements = *fm;
    }

    pub fn is_protected(&self) -> bool {
        !(self.changeable && self.visible)
    }

    /// The invisible representation up to its NUL.
    pub fn invisible_representation_text(&self) -> &[u8] {
        let end = self.invisible_representation.iter().position(|&byte| byte == 0).unwrap_or(Style::MAX_REPRESENTATION_LENGTH);
        &self.invisible_representation[..end]
    }

    /// The font as the original's `font.get()`.
    pub fn font_ref(&self) -> Option<&dyn Font> {
        self.font.as_deref()
    }
}
