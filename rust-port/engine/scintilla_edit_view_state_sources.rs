use std::{fs, path::Path};
fn extract(source: &mut String, signature: &str) -> String {
    let start = source
        .find(signature)
        .expect("original EditView state method");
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
    let end = end.expect("balanced EditView state");
    let method = source[start..end].to_owned();
    source.replace_range(start..end, "");
    method
}
pub fn strip(source: &mut String, manifest: &Path, output: &Path) {
    let native = manifest.join("engine/scintilla_edit_view_state_native.inc");
    let methods = manifest.join("engine/scintilla_edit_view_state_methods.inc");
    for path in [&native, &methods] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let mut reference = String::new();
    for signature in [
        "bool ValidStyledText(",
        "void DrawTextNoClipPhase(",
        "bool EditView::SetTwoPhaseDraw(",
        "bool EditView::SetPhasesDraw(",
        "bool EditView::LinesOverlap(",
        "void EditView::SetLayoutThreads(",
        "XYPOSITION EditView::NextTabstopPos(",
        "bool EditView::ClearTabstops(",
        "bool EditView::AddTabstop(",
        "int EditView::GetNextTabstop(",
        "void EditView::LinesAddedOrRemoved(",
        "void EditView::RefreshPixMaps(",
        "void EditView::CalculateSingles(",
        "std::shared_ptr<LineLayout> EditView::RetrieveLineLayout(",
        "inline char CaseForce(",
    ] {
        reference.push_str(&extract(source, signature));
        reference.push('\n');
    }
    fs::write(
        output.join("notex_reference_edit_view_state.inc"),
        reference,
    )
    .expect("write original EditView state fixture");
    let start = source
        .find("PrintParameters::PrintParameters()")
        .expect("edit-view constructor");
    source.insert_str(
        start,
        &fs::read_to_string(native).expect("read edit-view native bindings"),
    );
    source.push_str(&fs::read_to_string(methods).expect("read edit-view state methods"));
    source.insert_str(0, "#include <exception>\n#include <type_traits>\n");
}
