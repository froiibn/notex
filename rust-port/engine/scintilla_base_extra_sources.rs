use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    *source = source.replace("\r\n", "\n");
    let mut original = String::new();
    for signature in [
        "void ScintillaBase::AutoCompleteInsert(",
        "void ScintillaBase::AutoCompleteCompleted(",
        "int ScintillaBase::AutoCompleteGetCurrentText(",
        "int ScintillaBase::AutoCompleteGetCurrent(",
    ] {
        let first = source.find(signature).expect("original completion method");
        let end = first
            + source[first..]
                .find("\n}\n")
                .expect("completion method end")
            + 2;
        original.push_str(&source[first..end]);
        original.push('\n');
        source.replace_range(first..end, "");
    }
    let adapter = manifest.join("engine/scintilla_base_extra.inc");
    println!("cargo:rerun-if-changed={}", adapter.display());
    let adapter = fs::read_to_string(adapter).expect("completion native adapter");
    fs::write(output.join("notex_reference_base_extra.inc"), original)
        .expect("completion original fixture");
    fs::write(output.join("notex_base_extra_adapter.inc"), &adapter)
        .expect("completion native fixture");
    source.push_str(&adapter);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
