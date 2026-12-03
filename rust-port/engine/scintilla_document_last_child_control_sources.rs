use std::{fs, path::Path};

pub fn postprocess(document: &Path, manifest: &Path, output: &Path) {
    let mut source = fs::read_to_string(document).unwrap().replace("\r\n", "\n");
    replace(&mut source, manifest, output);
    fs::write(document, source).unwrap();
}

// Run after scintilla_document_last_child_sources::replace, retaining the
// independently extracted genuine original method used by both reference gates.
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    for name in [
        "scintilla_document_last_child_control_ffi.h",
        "scintilla_document_last_child_control_body.inc",
    ] {
        let path = manifest.join("engine").join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        fs::copy(path, output.join(format!("notex_{name}"))).unwrap();
    }
    let first = source
        .find("\nnamespace {\n\nusing NotexFoldLevel =")
        .expect("last-child adapter context");
    let method = source[first..]
        .find("\nSci::Line Document::GetLastChild(")
        .unwrap()
        + first;
    let end = source[method..].find("\n}\n").unwrap() + method + 2;
    source.replace_range(first..end, "\nSci::Line Document::GetLastChild(Sci::Line parent, std::optional<FoldLevel> level, Sci::Line lastLine) {\n#include \"notex_scintilla_document_last_child_control_body.inc\"\n}\n");
    source.insert_str(
        0,
        "#include \"notex_scintilla_document_last_child_control_ffi.h\"\n",
    );
}
