use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/LineMarker.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla LineMarker")
        .replace("\r\n", "\n");
    let start = source
        .find("\nnamespace {\n\nenum class Expansion")
        .expect("start of Scintilla folding marker implementation");
    let end = start
        + source[start..]
            .find("\nvoid LineMarker::AlignedPolygon(")
            .expect("end of Scintilla folding marker implementation");
    source.replace_range(start..end, "");
    let marker = output.join("notex_scintilla_line_marker.cxx");
    fs::write(&marker, source).expect("write remaining Scintilla line marker source");
    marker
}
