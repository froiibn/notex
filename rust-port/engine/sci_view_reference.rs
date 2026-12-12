use std::path::Path;

/// Compile the original Scintilla view layer (geometry, styles, indicators, markers,
/// images, view style and layout caches) with the document layer it needs, unchanged,
/// as the oracle for the Rust port in `src/sci` (`tests/sci_view_oracle_reference.rs`), and
/// on top of them the original EditView and MarginView with the editor model
/// (`tests/sci_edit_view_oracle_reference.rs`).
/// Defining `Scintilla` renames its namespace so it cannot meet the product's adapted
/// copies or the other reference archives; the document layer is compiled again here
/// under this archive's own names.
pub fn build(repository: &Path, manifest: &Path, native: &cc::Build) {
    // The edit view harness includes the view harness, whose surface and platform it uses.
    let harness = manifest.join("tests/native_sci_edit_view_oracle.cxx");
    let edit_view = manifest.join("tests/native_sci_edit_view_original.cxx");
    let originals = [
        "Geometry.cxx",
        "Style.cxx",
        "Indicator.cxx",
        "LineMarker.cxx",
        "XPM.cxx",
        "ViewStyle.cxx",
        "PositionCache.cxx",
        "UniqueString.cxx",
        "Selection.cxx",
        "DBCS.cxx",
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
        "ContractionState.cxx",
        "EditModel.cxx",
        "MarginView.cxx",
    ]
    .map(|file| repository.join("scintilla/src").join(file));
    println!("cargo:rerun-if-changed={}", harness.display());
    println!("cargo:rerun-if-changed={}", manifest.join("tests/native_sci_view_oracle.cxx").display());
    println!("cargo:rerun-if-changed={}", edit_view.display());
    for source in &originals {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    native
        .clone()
        .define("Scintilla", "NotexViewOracle")
        // CellBuffer.cxx defines these two templates outside the Scintilla namespace and
        // Document.cxx declares BuiltinRegex at global scope; rename them for this archive.
        .define("LineVector", "NotexViewOracleLineVector")
        .define("LineStartIndex", "NotexViewOracleLineStartIndex")
        .define("BuiltinRegex", "NotexViewOracleBuiltinRegex")
        .file(harness)
        .file(edit_view)
        .files(originals)
        .compile("notex_sci_view_oracle");
}
