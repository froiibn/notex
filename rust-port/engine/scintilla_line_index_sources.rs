use std::{fs, path::Path};

pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    let start = source
        .find("\ntemplate <typename POS>\nclass LineStartIndex {")
        .expect("original line start index");
    let end = start
        + source[start..]
            .find("\ntemplate <typename POS>\nclass LineVector :")
            .expect("end original line start index");
    let original = &source[start..end];
    fs::write(output.join("notex_reference_line_index.inc"), original)
        .expect("write original line index reference");
    let adapter = manifest.join("engine/line_start_index_adapter.h");
    println!("cargo:rerun-if-changed={}", adapter.display());
    let replacement = fs::read_to_string(adapter).expect("read line index adapter");
    fs::write(output.join("notex_line_index_adapter.inc"), &replacement)
        .expect("write line index adapter reference");
    source.replace_range(start..end, &replacement);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
