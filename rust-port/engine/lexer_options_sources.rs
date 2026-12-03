use std::{fs, path::Path};

pub fn prepare(repository: &Path, manifest: &Path, directory: &Path) {
    let original = repository.join("lexilla/lexlib/OptionSet.h");
    println!("cargo:rerun-if-changed={}", original.display());
    let original_text = fs::read_to_string(original).expect("read original OptionSet interface");
    let interface = original_text
        .split("struct OptionSetInterface {")
        .nth(1)
        .and_then(|rest| rest.split("};").next())
        .expect("original OptionSet interface block");
    assert_eq!(
        interface.matches("virtual ").count(),
        5,
        "review changed OptionSet virtual slots"
    );
    // Reject interface drift. The adapter preserves these virtual slots exactly.
    for method in [
        "PropertyNames() const noexcept = 0",
        "PropertyType(const char *name) const = 0",
        "DescribeProperty(const char *name) const = 0",
        "PropertyGet(const char *name) const = 0",
        "DescribeWordListSets() const noexcept = 0",
    ] {
        assert!(
            interface.contains(method),
            "review changed OptionSet interface: {method}"
        );
    }
    let adapter = manifest.join("engine/OptionSet.h");
    println!("cargo:rerun-if-changed={}", adapter.display());
    fs::copy(adapter, directory.join("OptionSet.h")).expect("write OptionSet ABI adapter header");
}
