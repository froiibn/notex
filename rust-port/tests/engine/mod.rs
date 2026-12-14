//! The editing engine (`src/sci`) against what the original Scintilla answered, and the
//! lexers against the original Lexilla. `recorded.rs` says where the expectations are from.
//! `src/main.rs` includes this in the unit tests of the product.

mod recorded;

mod cell_buffer;
mod document;
mod edit_model;
mod edit_view;
mod editor;
mod lexers;
mod per_line;
mod regex;
mod view;
