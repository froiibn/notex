use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "CharacterExtracted Document::CharacterBefore(Sci::Position position) const noexcept",
            0,
        ),
        (
            "int SCI_METHOD Document::GetLineIndentation(Sci_Position line)",
            1,
        ),
        (
            "Sci::Position Document::GetLineIndentPosition(Sci::Line line) const noexcept",
            2,
        ),
        ("bool Document::IsWhiteLine(Sci::Line line) const", 3),
    ] {
        let first = source.find(signature).expect("document guard");
        let last = first + source[first..].find("\n}\n").unwrap() + 2;
        original.push_str(&source[first..last]);
        original.push('\n');
        let parameter = if kind == 0 { "position" } else { "line" };
        let callback = if kind == 0 {
            CHAR_CALLBACK
        } else {
            OTHER_CALLBACK
        };
        let result = if kind == 0 {
            "return {static_cast<unsigned int>(result.value),static_cast<unsigned int>(result.second)};"
        } else if kind == 3 {
            "return result.value!=0;"
        } else {
            "return result.value;"
        };
        let body = format!(
            "{signature}{{\nstruct Context{{const Document &d;std::exception_ptr failure;}};Context context{{*this,{{}}}};\n{callback}\nconst auto result=notex_document_guards(&context,native,{kind},{parameter});if(context.failure)std::rethrow_exception(context.failure);{result}\n}}"
        );
        source.replace_range(first..last, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let first = source
        .find("CharacterExtracted Document::CharacterBefore(")
        .unwrap();
    source.insert_str(first, DECLARATIONS);
    assert!(source.contains("if (start >= buffer.Length())")); // Keep the byte-view ABI, delegate its guard.
    *source = source.replace(
        "if (start >= buffer.Length())",
        "if (notex_document_guard_condition(start,buffer.Length()))",
    );
    fs::write(output.join("notex_reference_document_guards.inc"), original).unwrap();
    fs::write(output.join("notex_document_guards_adapter.inc"), ported).unwrap();
}
const DECLARATIONS: &str = r#"
struct NotexDocumentGuardReply{Sci::Position value,second;};
using NotexDocumentGuardCall=bool (*)(const void *,int,Sci::Position,Sci::Position,NotexDocumentGuardReply *)noexcept;
extern "C" NotexDocumentGuardReply notex_document_guards(const void *,NotexDocumentGuardCall,int,Sci::Position)noexcept;
extern "C" bool notex_document_guard_condition(Sci::Position,Sci::Position)noexcept;
"#;
const CHAR_CALLBACK: &str = r#"
const auto native=+[](const void *opaque,int op,Sci::Position a,Sci::Position,NotexDocumentGuardReply *reply)noexcept{
 auto &c=*static_cast<Context *>(const_cast<void *>(opaque));if(c.failure)return false;try{const auto &d=c.d;switch(op){
 case 0:reply->value=d.cb.UCharAt(a);break;case 1:reply->value=d.dbcsCodePage;break;
 case 2:{const auto decoded=notex_document_character_before(DocumentByteView(d.cb),d.dbcsCodePage,a);reply->value=decoded.value;reply->second=decoded.width;break;}
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
const OTHER_CALLBACK: &str = r#"
const auto native=+[](const void *opaque,int op,Sci::Position a,Sci::Position b,NotexDocumentGuardReply *reply)noexcept{
 auto &c=*static_cast<Context *>(const_cast<void *>(opaque));if(c.failure)return false;try{const auto &d=c.d;switch(op){
 case 3:reply->value=d.LinesTotal();break;case 4:reply->value=d.LineStart(a);break;case 5:reply->value=d.tabInChars;break;
 case 6:{const auto scan=ScanIndentation(d.cb,a,static_cast<int>(b));reply->value=scan.columns;reply->second=scan.bytes;break;}
 case 7:reply->value=d.cb.LineStart(a);break;case 8:reply->value=d.LineEnd(a);break;
 case 9:reply->value=ParagraphLeadingEnd(d.cb.AllView(),{a,b});break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
