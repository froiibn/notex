// Rust port of the Scintilla document storage layer.
// Ported from Scintilla source code by Neil Hodgson <neilh@scintilla.org>.
// The Scintilla License.txt file (scintilla/License.txt in the pinned upstream
// inputs) describes the conditions under which this software may be distributed.

//! Rust structs that own the state of Scintilla's document layer: the gap buffer
//! (`SplitVector`), partitions (`Partitioning`), run-length styles (`RunStyles`),
//! sparse per-position data (`SparseVector`), the text buffer with line starts and
//! character indexes (`CellBuffer`), undo (`UndoHistory`) and change history
//! (`ChangeHistory`). One file per original unit; behaviour follows the original
//! line for line. Stage 3 of `rust-port/CPP_REMOVAL_PLAN.md`: built and tested,
//! not yet connected to the product.
//!
//! Positions are `isize` (`Sci::Position`), so a large document can address more
//! than 4 GiB on 64-bit Windows.

#![allow(dead_code, reason = "stage 3 of CPP_REMOVAL_PLAN.md: the product does not use the Rust document layer yet")]

pub mod cell_buffer;
pub mod change_history;
pub mod partitioning;
pub mod run_styles;
pub mod sparse_vector;
pub mod split_vector;
pub mod undo_history;
pub mod uni_conversion;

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
