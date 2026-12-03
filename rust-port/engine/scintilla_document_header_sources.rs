use std::{fs, path::Path};
pub fn generate(_repository: &Path, output: &Path) {
    let mut source = fs::read_to_string(output.join("Document.h"))
        .expect("Document header")
        .replace("\r\n", "\n");
    let original_start = source.find("class Range {").expect("Range class");
    let original_end = source
        .find("class RegexSearchBase")
        .expect("range classes end");
    fs::write(
        output.join("notex_reference_document_ranges.inc"),
        &source[original_start..original_end],
    )
    .expect("range header reference");
    let range_end = source
        .find("class ForwardRange")
        .expect("ForwardRange position");
    let mut range = source[..range_end].to_owned();
    for (signature, query) in [
        (
            "bool Contains(Sci::Position pos) const noexcept",
            "notex_document_range_query(start,end,pos,0,0)",
        ),
        (
            "bool ContainsCharacter(Sci::Position pos) const noexcept",
            "notex_document_range_query(start,end,pos,0,1)",
        ),
        (
            "bool Contains(Range other) const noexcept",
            "notex_document_range_query(start,end,other.start,other.end,2)",
        ),
        (
            "bool Overlaps(Range other) const noexcept",
            "notex_document_range_query(start,end,other.start,other.end,3)",
        ),
    ] {
        replace(&mut range, signature, &format!("return {query};"));
    }
    source.replace_range(..range_end, &range);
    let start = source.find("class ForwardRange").expect("ForwardRange");
    let end = source[start..]
        .find("class RegexSearchBase")
        .expect("regex boundary")
        + start;
    let mut forward = source[start..end].to_owned();
    replace(
        &mut forward,
        "bool ContainsCharacter(Sci::Position pos) const noexcept",
        "return notex_document_range_query(start,end,pos,0,4);",
    );
    source.replace_range(start..end, &forward);
    let port_start = source.find("class Range {").expect("ported Range");
    let port_end = source
        .find("class RegexSearchBase")
        .expect("ported range end");
    fs::write(
        output.join("notex_document_ranges_adapter.inc"),
        format!("{DECLARATIONS}\n{}", &source[port_start..port_end]),
    )
    .expect("range header adapter");
    let start = source
        .find("namespace Scintilla::Internal")
        .expect("Document namespace");
    source.insert_str(start, DECLARATIONS);
    fs::write(output.join("Document.h"), source).expect("write Rust Document header");
}
fn replace(source: &mut String, signature: &str, body: &str) {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("Document header method {signature}"));
    let end = start
        + source[start..]
            .find("\n\t}")
            .expect("Document header method end")
        + 3;
    source.replace_range(start..end, &format!("{signature} {{\n\t\t{body}\n\t}}"));
}
const DECLARATIONS: &str = r#"
extern "C" bool notex_document_range_query(Sci::Position,Sci::Position,Sci::Position,Sci::Position,int) noexcept;
"#;
