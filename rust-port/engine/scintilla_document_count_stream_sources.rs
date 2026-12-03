use std::{
    fs,
    path::{Path, PathBuf},
};

// Copy the translation unit too: its quoted include must resolve this generated
// header before the older engine header used by the independent reference gate.
pub fn generate(manifest: &Path, output: &Path) -> PathBuf {
    let source = manifest.join("engine/scintilla_document_count.cxx");
    let header = manifest.join("engine/scintilla_document_count_stream.h");
    println!("cargo:rerun-if-changed={}", source.display());
    println!("cargo:rerun-if-changed={}", header.display());
    fs::copy(header, output.join("scintilla_document_count.h")).unwrap();
    let generated = output.join("notex_document_count_stream.cxx");
    fs::copy(source, &generated).unwrap();
    generated
}
