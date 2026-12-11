// Rust form of Scintilla's editor core, built next to the C++ core and compared with the
// original before it replaces it (stage 3 of rust-port/CPP_REMOVAL_PLAN.md: the document
// layer). Not used by the product yet.

pub(crate) mod case_folder;
pub(crate) mod char_classify;
pub(crate) mod contraction_state;
pub(crate) mod dbcs;
pub(crate) mod decoration;
mod interim_vectors;
pub(crate) mod per_line;

#[cfg(test)]
mod document_layer_tests;
