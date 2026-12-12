use std::path::Path;

/// Compile the original Scintilla document layer and editor model, unchanged, as the
/// oracle for the Rust port in `src/sci` (`tests/sci_cell_buffer_reference.rs`,
/// `tests/sci_document_oracle_reference.rs`, `tests/sci_regex_oracle_reference.rs` and
/// `tests/sci_edit_model_oracle_reference.rs`). The regex harness includes the original
/// Boost engine and the product's bridge from the files that
/// `rust_regex_reference_sources` prepares in the output folder.
/// Defining `Scintilla` renames its namespace so it cannot meet the product's adapted
/// copies or the other reference archives.
pub fn build(repository: &Path, manifest: &Path, native: &cc::Build) {
    let harnesses = [
        "tests/native_sci_cell_buffer_reference.cxx",
        "tests/native_sci_document_oracle.cxx",
        "tests/native_sci_regex_oracle.cxx",
        "tests/native_sci_edit_model_oracle.cxx",
    ]
    .map(|file| manifest.join(file));
    let originals = [
        "CellBuffer.cxx",
        "UndoHistory.cxx",
        "ChangeHistory.cxx",
        "RunStyles.cxx",
        "UniConversion.cxx",
        "Document.cxx",
        "PerLine.cxx",
        "Decoration.cxx",
        "CharClassify.cxx",
        "CaseFolder.cxx",
        "CaseConvert.cxx",
        "CharacterCategoryMap.cxx",
        "CharacterType.cxx",
        "RESearch.cxx",
        // The editor model (stage 4b of CPP_REMOVAL_PLAN.md).
        "Selection.cxx",
        "KeyMap.cxx",
        "ContractionState.cxx",
        "UniqueString.cxx",
        "EditModel.cxx",
    ]
    .map(|file| repository.join("scintilla/src").join(file));
    for source in harnesses.iter().chain(&originals) {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    native
        .clone()
        .define("Scintilla", "NotexDocumentOracle")
        // CellBuffer.cxx defines these two templates outside the Scintilla namespace;
        // the product has its own global LineVector, so rename them too.
        .define("LineVector", "NotexDocumentOracleLineVector")
        .define("LineStartIndex", "NotexDocumentOracleLineStartIndex")
        // Document.cxx declares BuiltinRegex at global scope, as the product's adapted
        // copy does.
        .define("BuiltinRegex", "NotexDocumentOracleBuiltinRegex")
        .files(harnesses)
        .files(originals)
        .compile("notex_sci_cell_buffer_oracle");
}
