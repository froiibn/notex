use std::path::Path;

/// Compile the original completion list and call tip, unchanged, as the oracle for the
/// Rust port in `src/sci` (`tests/sci_popup_oracle_reference.rs`). Defining `Scintilla`
/// renames its namespace so it cannot meet the product's adapted copies or the other
/// reference archives.
pub fn build(repository: &Path, manifest: &Path, native: &cc::Build) {
    let harness = manifest.join("tests/native_sci_popup_oracle.cxx");
    let originals = ["AutoComplete.cxx", "CallTip.cxx", "CharacterType.cxx", "Geometry.cxx"]
        .map(|file| repository.join("scintilla/src").join(file));
    println!("cargo:rerun-if-changed={}", harness.display());
    for source in &originals {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    native
        .clone()
        .define("Scintilla", "NotexPopupOracle")
        .file(harness)
        .files(originals)
        .compile("notex_sci_popup_oracle");
}
