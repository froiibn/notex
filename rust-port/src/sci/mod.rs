// Rust port of Scintilla.
// Ported from Scintilla source code by Neil Hodgson <neilh@scintilla.org>.
// The Scintilla License.txt file (scintilla/License.txt in the pinned upstream
// inputs) describes the conditions under which this software may be distributed.

//! The editing engine of the product, which `editing_engine` connects to its windows. The
//! stages below are those of `rust-port/CPP_REMOVAL_PLAN.md`.
//!
//! The document layer owns the text and its state: the gap buffer
//! (`SplitVector`), partitions (`Partitioning`), run-length styles (`RunStyles`),
//! sparse per-position data (`SparseVector`), the text buffer with line starts and
//! character indexes (`CellBuffer`), undo (`UndoHistory`), change history
//! (`ChangeHistory`), per-line data (`PerLine`), indicators (`Decoration`), folding
//! and wrapping visibility (`ContractionState`), character classes, case folding and
//! double byte encodings, the document itself (`Document`, with its built-in regular
//! expressions `RESearch`). One file per original unit; behaviour follows the original
//! line for line (stage 3).
//!
//! Stage 4 adds the editor model without drawing: the selection (`Selection`), key
//! bindings (`KeyMap`), Unicode case conversion (`CaseConvert`) and the state shared by
//! the editor and its view (`EditModel`).
//!
//! Positions are `isize` (`Sci::Position`), so a large document can address more
//! than 4 GiB on 64-bit Windows.
//!
//! Stage 4a adds the drawing primitives, styles and layout of the view: geometry and
//! colours (`Geometry`), the abstract drawing surface and fonts (`Platform.h`'s
//! `Surface`, `Font`, `IScreenLine`), `Style`, `Indicator`, `LineMarker`, images
//! (`XPM`, `RGBAImage`), `ViewStyle` and the layout caches (`PositionCache`:
//! `LineLayout`, `BreakFinder`, `SpecialRepresentations`, the measurement cache).
//! The surfaces of Windows are in `win32`.
//!
//! Stage 4d adds the views that draw the window from all of the above: the text area
//! (`EditView`: layout, hit testing, drawing, printing) and the margins (`MarginView`).
//!
//! Stage 4e adds the two popups of `ScintillaBase`: the completion list (`AutoComplete`)
//! and the call tip (`CallTip`), over the window and list box contracts of `Platform.h`
//! (`platform_window`). Placing them and reacting to keys belongs to `ScintillaBase`.
//!
//! Stage 4f adds the editor itself (`editor`): the messages of an application, keys, mouse
//! and painting over all of the above. What `ScintillaBase` and the Win32 window override
//! in the original is the trait `EditorHost`.
//!
//! Stage 4g adds `ScintillaBase` (`scintilla_base`), the layer over the editor with the
//! popups, the context menu and the messages for lexers. What the Win32 window overrides of
//! both is the trait `ScintillaBaseHost`.
//!
//! Stage 5 adds the Win32 platform (`win32`): windows, the list box, menus, cursors, DPI
//! and bitmaps, drawing with GDI and Direct2D, drag and drop, the Hanja dictionary and the
//! editor window itself (`win32::scintilla_win`).

#![allow(dead_code, reason = "the API of the original, of which the product and the comparison tests use different parts")]

pub mod auto_complete;
pub mod call_tip;
pub mod case_convert;
pub mod case_folder;
pub mod cell_buffer;
pub mod change_history;
pub mod char_classify;
pub mod character_type;
pub mod contraction_state;
pub mod dbcs;
pub mod decoration;
pub mod document;
pub mod edit_model;
pub mod edit_view;
pub mod editor;
pub mod elapsed_period;
pub mod geometry;
pub mod indicator;
pub mod key_map;
pub mod line_marker;
pub mod margin_view;
pub mod partitioning;
pub mod per_line;
pub mod platform_window;
pub mod position_cache;
pub mod re_search;
pub mod run_styles;
pub mod scintilla_base;
pub mod scintilla_types;
pub mod selection;
pub mod sparse_vector;
pub mod split_vector;
pub mod style;
pub mod surface;
pub mod undo_history;
pub mod uni_conversion;
pub mod unique_string;
pub mod view_style;
pub mod win32;
pub mod xpm;

#[cfg(test)]
mod document_layer_tests;
#[cfg(test)]
mod edit_view_tests;
#[cfg(test)]
mod editor_model_tests;
#[cfg(test)]
mod editor_tests;
#[cfg(test)]
mod popup_tests;
#[cfg(test)]
mod scintilla_base_tests;
#[cfg(test)]
mod view_layer_tests;

use std::fmt;

/// `Sci::Position`: a position between two bytes of the document.
pub type Position = isize;
/// `Sci::Line`: a document line number.
pub type Line = isize;
/// `Sci::invalidPosition`.
pub const INVALID_POSITION: Position = -1;

/// Equivalent of the `std::runtime_error` the original throws. The operation that
/// returns it has the same partial effects as the original had when it threw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeError(pub &'static str);

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for RuntimeError {}
