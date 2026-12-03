use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, body) in [
        (
            "CharacterExtracted::CharacterExtracted(const unsigned char *charBytes, size_t widthCharBytes) noexcept",
            "const auto decoded=notex_document_extracted(charBytes,widthCharBytes);character=decoded.value;widthBytes=decoded.width;",
        ),
        (
            "constexpr Sci::Position NextTab(Sci::Position pos, Sci::Position tabSize) noexcept",
            "return notex_document_helper(0,pos,tabSize,0);",
        ),
        (
            "constexpr Sci::Position PreviousTab(Sci::Position pos, Sci::Position tabSize) noexcept",
            "return notex_document_helper(1,pos,tabSize,0);",
        ),
        (
            "Sci::Position Document::VCHomePosition(Sci::Position position) const",
            "const Sci::Line line=SciLineFromPosition(position);const Sci::Position start=LineStart(line);const auto leading=ParagraphLeadingEnd(cb.AllView(),{start,LineEnd(line)});return notex_document_helper(3,position,leading,start);",
        ),
        (
            "Sci::Position Document::ClampPositionIntoDocument(Sci::Position pos) const noexcept",
            "return notex_document_helper(4,pos,LengthNoExcept(),0);",
        ),
        (
            "bool Document::IsLineStartPosition(Sci::Position position) const noexcept",
            "return notex_document_helper(5,LineStartPosition(position),position,0)!=0;",
        ),
        (
            "bool Document::IsLineEndPosition(Sci::Position position) const noexcept",
            "return notex_document_helper(5,LineEndPosition(position),position,0)!=0;",
        ),
        (
            "bool Document::IsPositionInLineEnd(Sci::Position position) const noexcept",
            "return notex_document_helper(6,position,LineEndPosition(position),0)!=0;",
        ),
    ] {
        let start = source.find(signature).expect("document helper");
        let end = start + source[start..].find("\n}\n").expect("document helper end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let signature = signature.strip_prefix("constexpr ").unwrap_or(signature);
        let replacement = format!("{signature} {{\n{body}\n}}");
        source.replace_range(start..end, &replacement);
        ported.push_str(&replacement);
        ported.push('\n');
    }
    let at = source
        .find("CharacterExtracted::CharacterExtracted(")
        .unwrap();
    source.insert_str(at, DECLARATIONS);
    fs::write(
        output.join("notex_reference_document_helpers.inc"),
        original,
    )
    .unwrap();
    fs::write(output.join("notex_document_helpers_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
struct NotexDocumentHelperCharacter{unsigned int value,width;};
extern "C" NotexDocumentHelperCharacter notex_document_extracted(const unsigned char *,size_t)noexcept;
extern "C" ptrdiff_t notex_document_helper(int,ptrdiff_t,ptrdiff_t,ptrdiff_t)noexcept;
static_assert(static_cast<int>(EndOfLine::CrLf)==0&&static_cast<int>(EndOfLine::Cr)==1&&static_cast<int>(EndOfLine::Lf)==2);
"#;

