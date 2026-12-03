use std::{fs, path::Path};

// Run after lexer_shared_sources::prepare has checked the upstream fingerprint.
pub fn header(manifest: &Path, directory: &Path) {
    let ffi = manifest.join("engine/lexer_sparse_control_ffi.h");
    let adapter = manifest.join("engine/lexer_sparse_control_adapter.h");
    println!("cargo:rerun-if-changed={}", ffi.display());
    println!("cargo:rerun-if-changed={}", adapter.display());
    fs::copy(ffi, directory.join("notex_lexer_sparse_control_ffi.h")).unwrap();
    let path = directory.join("SparseState.h");
    let mut source = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
    let start = source.find("namespace Lexilla {").unwrap() + "namespace Lexilla {".len();
    let end = source.rfind("\n}\n").unwrap();
    source.replace_range(
        start..end,
        &format!("\n{}\n", fs::read_to_string(adapter).unwrap()),
    );
    source.insert_str(0, "#include \"notex_lexer_sparse_control_ffi.h\"\n");
    fs::write(path, source).unwrap();
}
