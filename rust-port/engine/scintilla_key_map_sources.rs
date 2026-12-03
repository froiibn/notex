use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, manifest: &Path, output: &Path) -> (PathBuf, PathBuf) {
    let original = repository.join("scintilla/src/KeyMap.cxx");
    let header = repository.join("scintilla/src/KeyMap.h");
    let base = repository.join("scintilla/src/ScintillaBase.cxx");
    let adapter = manifest.join("engine/scintilla_key_map_adapter.inc");
    for path in [&original, &header, &base, &adapter] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let mut header = fs::read_to_string(header)
        .expect("read native key-map header")
        .replace("\r\n", "\n");
    let start = header
        .find("bool operator<(const KeyModifiers &other) const noexcept {")
        .expect("key ordering signature");
    let end = start + header[start..].find("\n\t}").expect("key ordering end") + "\n\t}".len();
    header.replace_range(start..end, "bool operator<(const KeyModifiers &other) const noexcept { return notex_key_map_less(static_cast<int>(key), static_cast<int>(modifiers), static_cast<int>(other.key), static_cast<int>(other.modifiers)); }");
    let namespace = header
        .find("namespace Scintilla::Internal {")
        .expect("key namespace")
        + "namespace Scintilla::Internal {".len();
    header.insert_str(
        namespace,
        "\nextern \"C\" bool notex_key_map_less(int, int, int, int) noexcept;\n",
    );
    fs::write(output.join("KeyMap.h"), &header).expect("write key-map ABI header");
    fs::write(output.join("notex_key_map.h"), header).expect("write key-map comparison header");
    let mut source = fs::read_to_string(original)
        .expect("read native key-map source")
        .replace("\r\n", "\n");
    let start = source.find("KeyMap::KeyMap() {").expect("key-map methods");
    let end = start
        + source[start..]
            .find("#if PLAT_GTK_MACOSX")
            .expect("key-map constant table");
    source.replace_range(
        start..end,
        &fs::read_to_string(adapter).expect("read key-map storage adapter"),
    );
    source.insert_str(
        0,
        "#include <exception>\n#include \"scintilla_ffi_exceptions.h\"\n",
    );
    fs::copy(
        manifest.join("engine/scintilla_ffi_exceptions.h"),
        output.join("scintilla_ffi_exceptions.h"),
    )
    .expect("copy guarded callback helper");
    let key_map = output.join("notex_scintilla_key_map.cxx");
    fs::write(&key_map, source).expect("write key-map data and storage bindings");
    // This source includes KeyMap.h beside its original location. Copy to the
    // output directory so every product translation unit uses the same class.
    // Its remaining application algorithms are still tracked separately.
    let scintilla_base = output.join("notex_scintilla_base.cxx");
    fs::copy(base, &scintilla_base).expect("copy base to use generated key-map header");
    (key_map, scintilla_base)
}
