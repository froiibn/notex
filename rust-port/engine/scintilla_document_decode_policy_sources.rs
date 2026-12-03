use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn prepare(repository: &Path, manifest: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", manifest.join("engine/scintilla_document_decode.cxx").display());
    let mut source = fs::read_to_string(manifest.join("engine/scintilla_document_decode.cxx"))
        .expect("Document decode adapter")
        .replace("\r\n", "\n");
    let original = fs::read_to_string(repository.join("scintilla/src/Document.cxx"))
        .expect("Document decode oracle")
        .replace("\r\n", "\n");
    let mut reference = String::new();
    for signature in [
        "bool Document::IsDBCSLeadByteNoExcept(",
        "bool Document::IsDBCSTrailByteNoExcept(",
    ] {
        let start = original
            .find(signature)
            .expect("decode original DBCS helper");
        let end = start
            + original[start..]
                .find("\n}\n")
                .expect("decode original DBCS end")
            + 2;
        reference.push_str(&original[start..end]);
        reference.push('\n');
    }
    let mut ported = String::from("struct DecodedCharacter {uint32_t value,width;};\n");
    ported.push_str(DECLARATIONS);
    let start = source
        .find("DecodedCharacter DecodeMultibyte(")
        .expect("old decoder collection helper");
    let end = start
        + source[start..]
            .find("\n}\n")
            .expect("old decoder helper end")
        + 2;
    source.replace_range(start..end, "");
    for (prefix, replacement) in [
        ("int Document::LenChar(", LEN),
        ("CharacterExtracted Document::CharacterAfter(", AFTER),
        ("int SCI_METHOD Document::GetCharacterAndWidth(", WIDTH),
    ] {
        let start = original.find(prefix).expect("decode original method");
        let end = start
            + original[start..]
                .find("\n}\n")
                .expect("decode original end")
            + 2;
        reference.push_str(&original[start..end]);
        reference.push('\n');
        let start = source.find(prefix).expect("decode adapter method");
        let end = start + source[start..].find("\n}\n").expect("decode adapter end") + 2;
        source.replace_range(start..end, replacement);
        ported.push_str(replacement);
        ported.push('\n');
    }
    source.insert_str(
        source
            .find("DecodedCharacter DecodeMultibyte(")
            .unwrap_or_else(|| {
                source
                    .find("extern \"C\" DecodedCharacter notex_document_decode(")
                    .expect("decoder ABI declaration")
            }),
        DECLARATIONS,
    );
    fs::write(
        output.join("notex_reference_document_decode_policy.inc"),
        reference,
    )
    .expect("decoder controller oracle");
    fs::write(
        output.join("notex_document_decode_policy_adapter.inc"),
        ported,
    )
    .expect("decoder controller adapter");
    let path = output.join("notex_scintilla_document_decode.cxx");
    fs::write(&path, source).expect("decoder controller source");
    path
}
const DECLARATIONS: &str = r#"
using NotexDocumentDecoderCall=Sci::Position (*)(const void *,int,Sci::Position) noexcept;
extern "C" DecodedCharacter notex_document_decode_policy(const void *,NotexDocumentDecoderCall,int,int,Sci::Position) noexcept;
"#;
const LEN: &str = r#"
int Document::LenChar(Sci::Position position) const noexcept {
 const auto native=[](const void *opaque,int op,Sci::Position p)noexcept->Sci::Position{const auto &d=*static_cast<const Document *>(opaque);switch(op){case 0:return d.cb.UCharAt(p);case 1:return d.LengthNoExcept();case 2:return d.IsCrLf(p);}return 0;};
 return notex_document_decode_policy(this,native,0,dbcsCodePage,position).width;
}
"#;
const AFTER: &str = r#"
CharacterExtracted Document::CharacterAfter(Sci::Position position) const noexcept {
 const auto native=[](const void *opaque,int op,Sci::Position p)noexcept->Sci::Position{const auto &d=*static_cast<const Document *>(opaque);switch(op){case 0:return d.cb.UCharAt(p);case 1:return d.LengthNoExcept();case 2:return d.IsCrLf(p);}return 0;};
 const auto result=notex_document_decode_policy(this,native,1,dbcsCodePage,position);
 return {result.value,result.width};
}
"#;
const WIDTH: &str = r#"
int SCI_METHOD Document::GetCharacterAndWidth(Sci_Position position, Sci_Position *pWidth) const {
 const auto native=[](const void *opaque,int op,Sci::Position p)noexcept->Sci::Position{const auto &d=*static_cast<const Document *>(opaque);switch(op){case 0:return d.cb.UCharAt(p);case 1:return d.LengthNoExcept();case 2:return d.IsCrLf(p);}return 0;};
 const auto result=notex_document_decode_policy(this,native,2,dbcsCodePage,position);
 if(pWidth)*pWidth=result.width;
 return static_cast<int>(result.value);
}
"#;
