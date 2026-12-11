use std::path::Path;

/// Compile the original Scintilla document layer, unchanged, as the oracle for the
/// Rust port in `src/sci` (`tests/sci_cell_buffer_reference.rs`). Defining
/// `Scintilla` renames its namespace so it cannot meet the product's adapted
/// copies or the other reference archives.
pub fn build(repository: &Path, manifest: &Path, native: &cc::Build) {
    let harness = manifest.join("tests/native_sci_cell_buffer_reference.cxx");
    let originals = ["CellBuffer.cxx", "UndoHistory.cxx", "ChangeHistory.cxx", "RunStyles.cxx", "UniConversion.cxx"]
        .map(|file| repository.join("scintilla/src").join(file));
    println!("cargo:rerun-if-changed={}", harness.display());
    for source in &originals {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    native
        .clone()
        .define("Scintilla", "NotexDocumentOracle")
        // CellBuffer.cxx defines these two templates outside the Scintilla namespace;
        // the product has its own global LineVector, so rename them too.
        .define("LineVector", "NotexDocumentOracleLineVector")
        .define("LineStartIndex", "NotexDocumentOracleLineStartIndex")
        .file(harness)
        .files(originals)
        .compile("notex_sci_cell_buffer_oracle");
}
