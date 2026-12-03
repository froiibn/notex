use std::{fs, path::Path};

pub fn prepare(repository: &Path, manifest: &Path, directory: &Path) {
    let original = repository.join("lexilla/lexlib/CharacterSet.h");
    let adapter = manifest.join("engine/character_set_adapter.h");
    for path in [&original, &adapter] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let mut source = fs::read_to_string(original)
        .expect("read CharacterSet header")
        .replace("\r\n", "\n");
    let start = source
        .find("template<int N>\nclass CharacterSetArray {")
        .expect("original CharacterSetArray template");
    let end = start + source[start..].find("\n};").expect("template end") + 3;
    // Fail on any upstream template drift, including private layout changes.
    // Remaining constexpr helpers and declarations are retained verbatim.
    let fingerprint = source.as_bytes()[start..end]
        .iter()
        .fold(0xcbf29ce484222325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        });
    assert_eq!(
        fingerprint, 0x51e96ff6908ac125,
        "review changed CharacterSetArray template"
    );
    source.replace_range(
        start..end,
        &fs::read_to_string(adapter).expect("read bit-set ABI adapter"),
    );
    // The original header expects assert/string_view from its including source;
    // the adapter additionally needs size_t for its C ABI buffer lengths.
    source.insert_str(0, "#include <cstddef>\n");
    fs::write(directory.join("CharacterSet.h"), source).expect("write CharacterSet ABI header");
}
