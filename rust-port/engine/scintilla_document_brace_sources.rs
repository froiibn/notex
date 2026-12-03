use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    let start = source
        .find("\nSci::Position Document::ExtendStyleRange(")
        .expect("original style traversal");
    let end = start
        + source[start..]
            .find("\n/**\n * Implementation of RegexSearchBase")
            .expect("brace traversal end");
    fs::write(
        output.join("notex_reference_document_brace.inc"),
        &source[start..end],
    )
    .expect("write original brace/style traversal");
    let adapter = manifest.join("engine/document_brace_adapter.inc");
    println!("cargo:rerun-if-changed={}", adapter.display());
    let adapter = fs::read_to_string(adapter).expect("read document brace ABI adapter");
    fs::write(output.join("notex_document_brace_adapter.inc"), &adapter)
        .expect("write brace adapter fixture");
    source.replace_range(start..end, &adapter);
}
