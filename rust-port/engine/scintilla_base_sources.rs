use std::{fs, path::Path};
pub fn replace(source: &mut String, manifest: &Path, output: &Path) {
    *source = source.replace("\r\n", "\n");
    let mut original = String::new();
    for signature in [
        "int ScintillaBase::KeyCommand(",
        "void ScintillaBase::InsertCharacter(",
        "void ScintillaBase::AutoCompleteCancel(",
        "void ScintillaBase::AutoCompleteCharacterAdded(",
        "void ScintillaBase::AutoCompleteCharacterDeleted(",
        "void ScintillaBase::AutoCompleteMoveToCurrentWord(",
    ] {
        let first = source
            .find(signature)
            .expect("original ScintillaBase method");
        let end = first + source[first..].find("\n}\n").expect("base method end") + 2;
        original.push_str(&source[first..end]);
        original.push('\n');
        source.replace_range(first..end, "");
    }
    let path = manifest.join("engine/scintilla_base_policy.inc");
    println!("cargo:rerun-if-changed={}", path.display());
    let policy = fs::read_to_string(path).expect("read base policy native callbacks");
    fs::write(output.join("notex_reference_base_policy.inc"), original)
        .expect("write original base fixture");
    fs::write(output.join("notex_base_policy_adapter.inc"), &policy)
        .expect("write base policy fixture");
    source.push_str(&policy);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
}
