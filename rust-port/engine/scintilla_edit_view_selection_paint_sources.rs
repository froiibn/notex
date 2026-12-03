use std::{fs, path::Path};
pub fn strip(source: &mut String, manifest: &Path, output: &Path) {
    let start = source
        .find("void DrawTranslucentSelection(")
        .expect("original translucent selection");
    let brace = start + source[start..].find('{').unwrap();
    let mut depth = 0;
    let mut end = 0;
    for (offset, byte) in source.as_bytes()[brace..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    end = brace + offset + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    assert!(end > brace);
    fs::write(
        output.join("notex_reference_edit_view_selection_paint.inc"),
        &source[start..end],
    )
    .unwrap();
    source.replace_range(start..end, "");
    for name in ["native", "methods"] {
        let file = manifest.join(format!(
            "engine/scintilla_edit_view_selection_paint_{name}.inc"
        ));
        println!("cargo:rerun-if-changed={}", file.display());
        let text = fs::read_to_string(file).unwrap();
        if name == "native" {
            let at = source.find("PrintParameters::PrintParameters()").unwrap();
            source.insert_str(at, &text);
        } else {
            source.push_str(&text);
        }
    }
    let at = source.find("void EditView::DrawLine(").unwrap();
    source.insert_str(at,"namespace {void DrawTranslucentSelection(Surface *,const EditModel &,const ViewStyle &,const LineLayout *,Sci::Line,int,PRectangle,int,ForwardRange,int,Layer);}\n");
    source.insert_str(0, "#include <exception>\n");
}
