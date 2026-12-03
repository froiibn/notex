use std::{fs, path::Path};
fn extract(source: &mut String, signature: &str) -> String {
    let start = source
        .find(signature)
        .expect("original EditView fill method");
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
    let mut reference = String::from("constexpr ColourRGBA colourBug(0xff,0,0xfe,0xf0);\n");
    for signature in [
        "ColourRGBA SelectionBackground(",
        "ColourOptional SelectionForeground(",
        "ColourRGBA TextBackground(",
        "void DrawTextBlob(",
        "void FillLineRemainder(",
    ] {
        reference.push_str(&extract(source, signature));
        reference.push('\n');
    }
    fs::write(output.join("notex_reference_edit_view_fill.inc"), reference).unwrap();
    for name in ["native", "methods"] {
        let file = manifest.join(format!("engine/scintilla_edit_view_fill_{name}.inc"));
        println!("cargo:rerun-if-changed={}", file.display());
        let text = fs::read_to_string(file).unwrap();
        if name == "native" {
            let at = source.find("PrintParameters::PrintParameters()").unwrap();
            source.insert_str(at, &text);
        } else {
            source.push_str(&text);
        }
    }
    let at = source.find("void EditView::DrawEOL(").unwrap();
    source.insert_str(at,"namespace {ColourRGBA SelectionBackground(const EditModel &,const ViewStyle &,InSelection);ColourOptional SelectionForeground(const EditModel &,const ViewStyle &,InSelection);ColourRGBA TextBackground(const EditModel &,const ViewStyle &,const LineLayout *,ColourOptional,InSelection,bool,int,Sci::Position);void DrawTextBlob(Surface *,const ViewStyle &,PRectangle,std::string_view,ColourRGBA,ColourRGBA,bool);void FillLineRemainder(Surface *,const EditModel &,const ViewStyle &,const LineLayout *,Sci::Line,PRectangle,XYPOSITION,int);}\n");
    source.insert_str(0, "#include <exception>\n");
}
