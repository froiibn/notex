use std::{fs, path::Path};
pub fn header(repository: &Path, manifest: &Path, out: &Path) {
    let original_path = repository.join("scintilla/src/Editor.h");
    let ffi_path = manifest.join("engine/selection_text_ffi.h");
    let class_path = manifest.join("engine/selection_text_class.inc");
    for path in [&original_path, &ffi_path, &class_path] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let original = fs::read_to_string(original_path)
        .unwrap()
        .replace("\r\n", "\n");
    let start = original.find("class SelectionText {").unwrap();
    let end = start + original[start..].find("\n};").unwrap() + 3;
    fs::write(
        out.join("notex_reference_selection_text.inc"),
        &original[start..end],
    )
    .unwrap();
    let path = out.join("Editor.h");
    let mut source =
        fs::read_to_string(&path).expect("generated Editor.h from editor policy header pass");
    let start = source.find("class SelectionText {").unwrap();
    let end = start + source[start..].find("\n};").unwrap() + 3;
    let class = fs::read_to_string(class_path).unwrap();
    let ffi = fs::read_to_string(ffi_path).unwrap();
    source.replace_range(start..end, &format!("{ffi}\n{class}"));
    fs::write(path, source).unwrap();
    fs::write(out.join("notex_selection_text_class.inc"), class).unwrap();
    fs::write(out.join("notex_selection_text_ffi.h"), ffi).unwrap();
}
