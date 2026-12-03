use std::{fs, path::Path};
fn end_body(source: &str, start: usize) -> usize {
    let brace = start + source[start..].find('{').expect("method body");
    let mut depth = 0;
    for (offset, byte) in source.as_bytes()[brace..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return brace + offset + 1;
                }
            }
            _ => {}
        }
    }
    panic!("balanced margin body");
}
fn extract(source: &mut String, signature: &str) -> String {
    let start = source.find(signature).expect("original margin method");
    let end = end_body(source, start);
    let result = source[start..end].to_owned();
    source.replace_range(start..end, "");
    result
}
pub fn strip(source: &mut String, manifest: &Path, output: &Path) {
    let header = manifest
        .parent()
        .expect("repository")
        .join("scintilla/src/MarginView.h");
    println!("cargo:rerun-if-changed={}", header.display());
    let header = fs::read_to_string(header)
        .expect("read margin fixture class")
        .replace("\r\n", "\n");
    let start = header
        .find("namespace Scintilla::Internal {")
        .expect("margin header namespace")
        + "namespace Scintilla::Internal {".len();
    let end = header.rfind("\n}").expect("margin header end");
    fs::write(
        output.join("notex_margin_view_fixture_class.inc"),
        &header[start..end],
    )
    .expect("write margin native fixture class");
    let native = manifest.join("engine/scintilla_margin_view_native.inc");
    let methods = manifest.join("engine/scintilla_margin_view_methods.inc");
    for path in [&native, &methods] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let mut reference = String::new();
    for signature in [
        "void MarginView::RefreshPixMaps(",
        "void MarginView::PaintOneMargin(",
        "void MarginView::PaintMargin(",
    ] {
        reference.push_str(&extract(source, signature));
        reference.push('\n');
    }
    let start = source
        .find("namespace {\n\nMarkerOutline SubstituteMarkerIfEmpty(")
        .expect("folding helpers");
    let end = end_body(source, start);
    reference.insert_str(0, &source[start..end]);
    source.replace_range(start..end, "");
    fs::write(
        output.join("notex_reference_margin_view_policy.inc"),
        reference,
    )
    .expect("write original margin policy");
    let start = source
        .find("namespace Scintilla::Internal {")
        .expect("margin namespace")
        + "namespace Scintilla::Internal {".len();
    source.insert_str(
        start,
        &format!(
            "\n{}\n",
            fs::read_to_string(native).expect("read margin native bindings")
        ),
    );
    let end = source.rfind("\n}").expect("margin namespace end");
    source.insert_str(
        end,
        &fs::read_to_string(methods).expect("read margin methods"),
    );
    source.insert_str(0, "#include <exception>\n#include <type_traits>\n");
}
pub fn header(repository: &Path, output: &Path) {
    let path = repository.join("scintilla/src/Document.h");
    println!("cargo:rerun-if-changed={}", path.display());
    let mut source = fs::read_to_string(path)
        .expect("read Document header")
        .replace("\r\n", "\n");
    let start = source
        .find("class HighlightDelimiter {")
        .expect("highlight class");
    let end = start + source[start..].find("\n};").expect("highlight end") + 3;
    let original = source[start..end].to_owned();
    fs::write(
        output.join("notex_reference_highlight_delimiter.inc"),
        &original,
    )
    .expect("write original highlight class");
    let fingerprint = original.bytes().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    assert_eq!(
        fingerprint, 0xe1b4190e3a847bf2_u64,
        "review changed HighlightDelimiter ABI"
    );
    let mut replacement = original;
    for (operation, signature) in [
        "bool NeedsDrawing(",
        "bool IsFoldBlockHighlighted(",
        "bool IsHeadOfFoldBlock(",
        "bool IsBodyOfFoldBlock(",
        "bool IsTailOfFoldBlock(",
    ]
    .iter()
    .enumerate()
    {
        let first = replacement.find(signature).expect("highlight predicate");
        let body = first + replacement[first..].find('{').expect("predicate body");
        let last = end_body(&replacement, first);
        replacement.replace_range(body..last,&format!("{{ return notex_highlight_delimiter({operation},isEnabled,beginFoldBlock,endFoldBlock,firstChangeableLineBefore,firstChangeableLineAfter,line); }}"));
    }
    let declaration = "extern \"C\" bool notex_highlight_delimiter(unsigned int,bool,ptrdiff_t,ptrdiff_t,ptrdiff_t,ptrdiff_t,ptrdiff_t) noexcept;\n";
    let replacement = format!("{declaration}{replacement}");
    fs::write(
        output.join("notex_highlight_delimiter_adapter.inc"),
        &replacement,
    )
    .expect("write highlight adapter fixture");
    source.replace_range(start..end, &replacement);
    source.insert_str(0, "#include <cstddef>\n");
    fs::write(output.join("Document.h"), source).expect("write native highlight ABI header");
}
