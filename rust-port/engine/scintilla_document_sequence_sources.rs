use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        ("void Document::TruncateUndoComments(int action)", 0),
        (
            "Sci::Line Document::LineFromPositionAfter(Sci::Line line, Sci::Position length) const noexcept",
            1,
        ),
        (
            "bool Document::IsWordAt(Sci::Position start, Sci::Position end) const",
            2,
        ),
        (
            "bool Document::MatchesWordOptions(bool word, bool wordStart, Sci::Position pos, Sci::Position length) const",
            3,
        ),
        ("void Document::CheckPosition(Sci::Position pos) const", 4),
    ] {
        let start = source.find(signature).expect("document sequence method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("document sequence end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let body = if kind == 4 {
            format!(
                "{signature} {{\nPLATFORM_ASSERT((pos>=0)&&(pos<=LengthNoExcept()));\nif(!notex_document_position_valid(pos,LengthNoExcept()))throw Failure(Status::OutsideDocument);\n}}"
            )
        } else {
            let me = if kind == 0 {
                "*this"
            } else {
                "*const_cast<Document *>(this)"
            };
            let action = if kind == 0 { "action" } else { "0" };
            let args = match kind {
                0 => "0,0,false,false",
                1 => "line,length,false,false",
                2 => "start,end,false,false",
                _ => "pos,length,word,wordStart",
            };
            let ret = match kind {
                0 => "",
                1 => "return result;",
                _ => "return result!=0;",
            };
            format!(
                "{signature} {{\nstruct Context {{Document &d;decltype(viewData.begin()) current,end;int action;std::exception_ptr failure;}};\nContext context{{{me},{{}},{{}},{action},{{}}}};\n{CALLBACK}\nconst Sci::Position result=notex_document_sequence(&context,native,{kind},{args});\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}\n}}"
            )
        };
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("void Document::CheckPosition(")
        .expect("sequence declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_document_sequence.inc"),
        original,
    )
    .expect("sequence reference");
    fs::write(output.join("notex_document_sequence_adapter.inc"), ported)
        .expect("sequence adapter");
}
const DECLARATIONS: &str = r#"
using NotexDocumentSequenceCall=bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" Sci::Position notex_document_sequence(void *,NotexDocumentSequenceCall,int,Sci::Position,Sci::Position,bool,bool) noexcept;
extern "C" bool notex_document_position_valid(Sci::Position,Sci::Position) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:c.current=d.viewData.begin();c.end=d.viewData.end();break;
 case 1:*reply=c.current!=c.end;break;
 case 2:c.current->second->TruncateUndo(c.action);break;
 case 3:++c.current;break;
 case 4:*reply=d.cb.LineStart(a);break;
 case 5:*reply=d.LengthNoExcept();break;
 case 6:*reply=d.LinesTotal();break;
 case 7:*reply=d.SciLineFromPosition(a);break;
 case 8:*reply=d.IsWordStartAt(a);break;
 case 9:*reply=d.IsWordEndAt(a);break;
 case 10:*reply=d.IsWordAt(a,b);break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
