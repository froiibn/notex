use std::{fs, path::Path};
fn extract(source: &mut String, signature: &str) -> String {
    let start = source
        .find(signature)
        .expect("original EditView annotation method");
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
    let mut original = fs::read_to_string(
        manifest
            .parent()
            .unwrap()
            .join("scintilla/src/EditView.cxx"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    let mut reference = String::from(
        "constexpr ColourRGBA colourBug(0xff,0,0xfe,0xf0);\nconstexpr bool AnnotationBoxedOrIndented(AnnotationVisible mode)noexcept{return mode==AnnotationVisible::Boxed||mode==AnnotationVisible::Indented;}\n",
    );
    for signature in [
        "void EditView::DrawFoldDisplayText(",
        "void EditView::DrawAnnotation(",
    ] {
        extract(source, signature);
        reference.push_str(&extract(&mut original, signature));
        reference.push('\n');
    }
    fs::write(
        output.join("notex_reference_edit_view_annotation.inc"),
        reference,
    )
    .unwrap();
    for name in ["native", "methods"] {
        let file = manifest.join(format!("engine/scintilla_edit_view_annotation_{name}.inc"));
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
