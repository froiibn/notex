use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/PerLine.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let mut source = fs::read_to_string(original)
        .expect("read Scintilla PerLine")
        .replace("\r\n", "\n");
    for (start, end) in [
        (
            "\nvoid LineMarkers::InsertLine(",
            "\nSci::Line LineMarkers::LineFromHandle(",
        ),
        (
            "\nvoid LineMarkers::MergeMarkers(",
            "\nint LineMarkers::MarkValue(",
        ),
        ("\nint LineMarkers::AddMark(", "\nvoid LineLevels::Init("),
    ] {
        let first = source
            .find(start)
            .expect("start of migrated Scintilla marker operations");
        let last = first
            + source[first..]
                .find(end)
                .expect("end of migrated Scintilla marker operations");
        source.replace_range(first..last, "");
    }
    let per_line = output.join("notex_scintilla_per_line.cxx");
    super::scintilla_annotation_sources::strip(&mut source);
    super::scintilla_line_level_sources::strip(&mut source);
    super::scintilla_line_tabs_sources::replace(&mut source, repository, &repository.join("rust-port"), output);
    fs::write(&per_line, source).expect("write remaining Scintilla per-line source");
    per_line
}
