use std::{fs, path::Path};

fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

pub fn prepare(repository: &Path, manifest: &Path, directory: &Path) {
    for (header, fragment, expected) in [
        (
            "SparseState.h",
            "sparse_state_adapter.h",
            0x65ae17177a71772c_u64,
        ),
        ("SubStyles.h", "substyles_adapter.h", 0x8b1163a0ccd33eb4_u64),
    ] {
        let path = repository.join("lexilla/lexlib").join(header);
        let adapter = manifest.join("engine").join(fragment);
        println!("cargo:rerun-if-changed={}", path.display());
        println!("cargo:rerun-if-changed={}", adapter.display());
        let source = fs::read_to_string(&path)
            .expect("read native shared header")
            .replace("\r\n", "\n");
        assert_eq!(
            fingerprint(&source),
            expected,
            "review changed shared-header ABI: {header}"
        );
        let start = source
            .find("namespace Lexilla {")
            .expect("Lexilla namespace")
            + "namespace Lexilla {".len();
        let end = source.rfind("\n}\n").expect("namespace end");
        let mut generated = source;
        generated.replace_range(
            start..end,
            &format!(
                "\n{}\n",
                fs::read_to_string(adapter).expect("read native ownership adapter")
            ),
        );
        generated.insert_str(0, "#include <cstddef>\n#include <exception>\n#include <map>\n#include <string>\n#include <string_view>\n#include <type_traits>\n#include <utility>\n#include <vector>\n");
        fs::write(directory.join(header), generated).expect("write shared ABI header");
    }
    // Run after lexer_character_set_sources: preserve its generated bit-array adapter.
    let original = repository.join("lexilla/lexlib/CharacterSet.h");
    let adapter = manifest.join("engine/character_helpers_adapter.h");
    println!("cargo:rerun-if-changed={}", original.display());
    println!("cargo:rerun-if-changed={}", adapter.display());
    let original = fs::read_to_string(original)
        .expect("read character helper ABI")
        .replace("\r\n", "\n");
    assert_eq!(
        fingerprint(&original),
        0xed43a06dbdf9ae4b_u64,
        "review changed character helper ABI"
    );
    let path = directory.join("CharacterSet.h");
    let mut generated = fs::read_to_string(&path).expect("read generated character-set adapter");
    let start = generated
        .find("// Functions for classifying characters")
        .expect("character helpers");
    let end = generated.rfind("\n}\n").expect("namespace end");
    generated.replace_range(
        start..end,
        &fs::read_to_string(adapter).expect("read constexpr ABI adapter"),
    );
    generated.insert_str(0, "#include <type_traits>\n#include <string_view>\n");
    fs::write(path, generated).expect("write runtime/constexpr character adapter");
}
