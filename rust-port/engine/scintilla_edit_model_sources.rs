use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, manifest: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/EditModel.cxx");
    let adapter = manifest.join("engine/scintilla_edit_model_policy.inc");
    println!("cargo:rerun-if-changed={}", original.display());
    println!("cargo:rerun-if-changed={}", adapter.display());
    let mut source = fs::read_to_string(original)
        .expect("read EditModel source")
        .replace("\r\n", "\n");
    let mut reference = String::new();
    for signature in [
        "void ModelState::RememberSelectionForUndo(",
        "void ModelState::ForgetSelectionForUndo(",
        "void ModelState::RememberSelectionOntoStack(",
        "void ModelState::RememberSelectionForRedoOntoStack(",
        "SelectionWithScroll ModelState::SelectionFromStack(",
        "void ModelState::TruncateUndo(",
        "bool EditModel::BidirectionalEnabled(",
        "bool EditModel::BidirectionalR2L(",
        "SurfaceMode EditModel::CurrentSurfaceMode(",
        "void EditModel::SetDefaultFoldDisplayText(",
        "const char *EditModel::GetDefaultFoldDisplayText(",
        "const char *EditModel::GetFoldDisplayText(",
        "InSelection EditModel::LineEndInSelection(",
        "Sci::Position EditModel::VirtualSpaceForLine(",
        "int EditModel::GetMark(",
        "void EditModel::EnsureModelState(",
        "void EditModel::ChangeUndoSelectionHistory(",
    ] {
        let start = source.find(signature).expect("original EditModel method");
        assert!(
            !source[start + signature.len()..].contains(signature),
            "unique method"
        );
        let brace = start + source[start..].find('{').expect("method body");
        let mut depth = 0;
        let mut end = None;
        for (offset, byte) in source.as_bytes()[brace..].iter().enumerate() {
            match byte {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(brace + offset + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end.expect("balanced EditModel body");
        reference.push_str(&source[start..end]);
        reference.push('\n');
        source.replace_range(start..end, "");
    }
    fs::write(
        output.join("notex_reference_edit_model_policy.inc"),
        reference,
    )
    .expect("write original model policy fixture");
    source.push_str("\nnamespace Scintilla::Internal {\n");
    source.push_str(&fs::read_to_string(adapter).expect("read EditModel native ownership adapter"));
    source.push_str("\n}\n");
    let destination = output.join("notex_scintilla_edit_model.cxx");
    fs::write(&destination, source).expect("write EditModel ownership and Rust policy source");
    destination
}
