use std::{fs, path::Path};
fn body(source: &Path, output: &Path, marker: &str) {
    println!("cargo:rerun-if-changed={}", source.display());
    let text = fs::read_to_string(source).expect("read regex reference source");
    let start = text.find(marker).expect("regex reference body marker");
    let notice = text.find("#include").map_or("", |end| &text[..end]);
    fs::write(output, format!("{notice}\n{}", &text[start..]))
        .expect("write independent regex reference body");
}
pub fn prepare(repository: &Path, manifest: &Path, output: &Path) {
    let ffi = manifest.join("engine/rust_regex_ffi.h");
    println!("cargo:rerun-if-changed={}", ffi.display());
    fs::copy(ffi, output.join("rust_regex_ffi.h")).expect("copy regex reference ABI");
    body(
        &repository.join("boostregex/BoostRegExSearch.cxx"),
        &output.join("regex_search_original.inc"),
        "using namespace Scintilla::Internal;",
    );
    body(
        &repository.join("boostregex/UTF8DocumentIterator.cxx"),
        &output.join("regex_search_iterator_original.inc"),
        "using namespace Scintilla::Internal;",
    );
    body(
        &manifest.join("engine/rust_regex_search.cxx"),
        &output.join("regex_search_owned.inc"),
        "using namespace Scintilla::Internal;",
    );
}
