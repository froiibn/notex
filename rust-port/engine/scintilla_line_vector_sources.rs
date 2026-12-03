use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    let common_start = source
        .find("struct CountWidths {")
        .expect("original line vector common types");
    let common_end = common_start
        + source[common_start..]
            .find("\n}\n\nusing namespace Scintilla;")
            .expect("end original common types");
    fs::write(
        output.join("notex_reference_line_vector_types.inc"),
        &source[common_start..common_end],
    )
    .expect("write line vector interface reference");
    let start = source
        .find("\ntemplate <typename POS>\nclass LineVector :")
        .expect("original line vector");
    let end = start
        + source[start..]
            .find("\nCellBuffer::CellBuffer(")
            .expect("end original line vector");
    fs::write(
        output.join("notex_reference_line_vector.inc"),
        &source[start..end],
    )
    .expect("write original line vector reference");
    let adapter = manifest.join("engine/line_vector_adapter.h");
    println!("cargo:rerun-if-changed={}", adapter.display());
    let replacement = fs::read_to_string(adapter).expect("read line vector adapter");
    fs::write(output.join("notex_line_vector_adapter.inc"), &replacement)
        .expect("write line vector adapter reference");
    source.replace_range(start..end, &replacement);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
