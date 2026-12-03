use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, one) in [
        (
            "Sci::Position Document::SetLineIndentation(Sci::Line line, Sci::Position indent)",
            true,
        ),
        (
            "void Document::Indent(bool forwards, Sci::Line lineBottom, Sci::Line lineTop)",
            false,
        ),
    ] {
        let start = source.find(signature).expect("indent control method");
        let end = start + source[start..].find("\n}\n").expect("indent control end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let invoke = if one {
            "const Sci::Position result=notex_document_set_indentation(&context,native,line,indent);"
        } else {
            "notex_document_indent_lines(&context,native,forwards,lineBottom,lineTop);"
        };
        let ret = if one { "return result;" } else { "" };
        let body = format!(
            "{signature} {{\nstruct Context {{Document &d;std::string buffer;std::optional<UndoGroup> guard;std::exception_ptr failure;}};\nContext context{{*this,{{}},{{}},{{}}}};\n{CALLBACK}\n{invoke}\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("Sci::Position Document::SetLineIndentation(")
        .expect("indent control declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    if !source.contains("#include <optional>") {
        source.insert_str(0, "#include <optional>\n");
    }
    fs::write(
        output.join("notex_reference_document_indent_control.inc"),
        original,
    )
    .expect("indent control reference");
    fs::write(
        output.join("notex_document_indent_control_adapter.inc"),
        ported,
    )
    .expect("indent control adapter");
}
const DECLARATIONS: &str = r#"
using NotexDocumentIndentControlCall=bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" Sci::Position notex_document_set_indentation(void *,NotexDocumentIndentControlCall,Sci::Line,Sci::Position) noexcept;
extern "C" void notex_document_indent_lines(void *,NotexDocumentIndentControlCall,bool,Sci::Line,Sci::Line) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:*reply=d.GetLineIndentation(a);break;
 case 1:c.buffer=CreateIndentation(a,d.tabInChars,!d.useTabs);break;
 case 2:*reply=d.LineStart(a);break;
 case 3:*reply=d.GetLineIndentPosition(a);break;
 case 4:c.guard.emplace(&d);break;
 case 5:d.DeleteChars(a,b);break;
 case 6:*reply=d.InsertString(a,c.buffer);break;
 case 7:*reply=d.IndentSize();break;
 case 8:*reply=d.LineEnd(a);break;
 case 9:d.SetLineIndentation(a,b);break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
