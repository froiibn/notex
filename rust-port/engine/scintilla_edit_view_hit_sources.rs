use std::{fs, path::Path};
fn extract(source: &mut String, signature: &str) -> String {
    let start = source
        .find(signature)
        .expect("original EditView hit method");
    let brace = start + source[start..].find('{').expect("hit method body");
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
    let end = end.expect("balanced hit method");
    let result = source[start..end].to_owned();
    source.replace_range(start..end, "");
    result
}
pub fn strip(source: &mut String, manifest: &Path, output: &Path) {
    let native = manifest.join("engine/scintilla_edit_view_hit_native.inc");
    let methods = manifest.join("engine/scintilla_edit_view_hit_methods.inc");
    for path in [&native, &methods] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let mut reference = String::new();
    for signature in [
        "Point EditView::LocationFromPosition(",
        "Range EditView::RangeDisplayLine(",
        "SelectionPosition EditView::SPositionFromLocation(",
        "SelectionPosition EditView::SPositionFromLineX(",
        "Sci::Line EditView::DisplayFromPosition(",
        "Sci::Position EditView::StartEndDisplayLine(",
    ] {
        reference.push_str(&extract(source, signature));
        reference.push('\n');
    }
    fs::write(output.join("notex_reference_edit_view_hit.inc"), reference)
        .expect("write original hit-test fixture");
    let start = source
        .find("PrintParameters::PrintParameters()")
        .expect("edit-view constructors");
    source.insert_str(
        start,
        &fs::read_to_string(native).expect("read hit-test bindings"),
    );
    source.push_str(&fs::read_to_string(methods).expect("read hit-test methods"));
    source.insert_str(0, "#include <exception>\n");
}
