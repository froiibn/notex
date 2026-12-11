#[path = "../upstream.rs"]
mod upstream;

use std::path::Path;

#[test]
fn default_inputs_are_a_versioned_sibling_of_the_checkout() {
    assert_eq!(upstream::resolve(Path::new("E:/Projects/NoteX"), "abc123", None).unwrap(),
        Path::new("E:/Projects/notex-upstream/abc123"));
}

#[test]
fn explicit_external_input_paths_support_spaces_and_unicode() {
    let source = Path::new("E:/원본 코드/NoteX inputs/abc123");
    assert_eq!(upstream::resolve(Path::new("E:/NoteX"), "abc123", Some(source)).unwrap(), source);
}

#[test]
fn ambiguous_and_internal_input_paths_are_rejected() {
    for source in ["relative", "E:/NOTEX", "e:/NOTEX/vendor", "E:/other/../NoteX"] {
        assert!(upstream::resolve(Path::new("E:/NoteX"), "abc123", Some(Path::new(source))).is_err(), "{source}");
    }
}

#[test]
fn current_build_uses_external_inputs_without_checkout_stubs() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = upstream::root(manifest);
    for name in ["PowerEditor", "scintilla", "lexilla", "boostregex"] {
        assert!(root.join(name).is_dir(), "Missing external {name}");
        assert!(!manifest.parent().unwrap().join(name).exists(), "Unexpected checkout stub {name}");
    }
}
