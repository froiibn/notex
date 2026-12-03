use std::{fs, path::Path};
fn extract(source: &mut String, signature: &str) -> String {
    let start = source
        .find(signature)
        .expect("original EditView EOL annotation");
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
    let text = source[start..end].to_owned();
    source.replace_range(start..end, "");
    text
}
pub fn strip(source: &mut String, manifest: &Path, output: &Path) {
    extract(source, "void EditView::DrawEOLAnnotationText(");
    let mut original = fs::read_to_string(
        manifest
            .parent()
            .unwrap()
            .join("scintilla/src/EditView.cxx"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    fs::write(
        output.join("notex_reference_edit_view_eol_annotation.inc"),
        extract(&mut original, "void EditView::DrawEOLAnnotationText("),
    )
    .unwrap();
    for name in ["native", "methods"] {
        let file = manifest.join(format!(
            "engine/scintilla_edit_view_eol_annotation_{name}.inc"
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
    source.insert_str(0, "#include <exception>\n");
}
