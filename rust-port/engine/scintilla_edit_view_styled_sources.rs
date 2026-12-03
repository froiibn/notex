use std::{fs, path::Path};
fn extract(source: &mut String, signature: &str) -> String {
    let start = source.find(signature).expect("original styled text method");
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
    let mut reference = String::new();
    for signature in [
        "int WidthStyledText(",
        "int WidestLineWidth(",
        "void DrawStyledText(",
        "void EditView::UpdateMaxWidth(",
    ] {
        let _ = extract(source, signature);
        reference.push_str(&extract(&mut original, signature));
        reference.push('\n');
    }
    fs::write(
        output.join("notex_reference_edit_view_styled.inc"),
        reference,
    )
    .unwrap();
    for name in ["native", "methods"] {
        let file = manifest.join(format!("engine/scintilla_edit_view_styled_{name}.inc"));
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
pub fn header(output: &Path) {
    let path = output.join("Document.h");
    let mut source = fs::read_to_string(&path)
        .expect("generated Document.h before StyledText")
        .replace("\r\n", "\n");
    let class = source
        .find("struct StyledText {")
        .expect("original StyledText");
    let class_end = class + source[class..].find("\n};").unwrap() + 3;
    let original = source[class..class_end].to_owned();
    let fingerprint = original.bytes().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    assert_eq!(fingerprint, 0xfd490ffe02d0e236, "review changed StyledText ABI");
    fs::write(
        output.join("notex_reference_styled_text_header.inc"),
        &original,
    )
    .unwrap();
    let mut changed = original.clone();
    extract(&mut changed, "[[nodiscard]] size_t LineLength(");
    extract(&mut changed, "[[nodiscard]] size_t StyleAt(");
    let end = changed.rfind("\n};").unwrap();
    changed.insert_str(end,"\n [[nodiscard]] size_t LineLength(size_t start)const noexcept{return notex_styled_text_line_length(text,length,start);}\n [[nodiscard]] size_t StyleAt(size_t index)const noexcept{return notex_styled_text_style_at(multipleStyles,style,styles,index);}\n");
    source.replace_range(class..class_end, &changed);
    source.insert_str(class,"extern \"C\" size_t notex_styled_text_line_length(const char *,size_t,size_t)noexcept;\nextern \"C\" size_t notex_styled_text_style_at(bool,size_t,const unsigned char *,size_t)noexcept;\n");
    fs::write(path, source).unwrap();
    fs::write(output.join("notex_styled_text_header_adapter.inc"),format!("extern \"C\" size_t notex_styled_text_line_length(const char *,size_t,size_t)noexcept;\nextern \"C\" size_t notex_styled_text_style_at(bool,size_t,const unsigned char *,size_t)noexcept;\n{changed}")).unwrap();
}
