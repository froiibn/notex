use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "int Document::GetMark(Sci::Line line, bool includeChangeHistory) const",
            -1,
        ),
        ("int Document::AddMark(Sci::Line line, int markerNum)", 0),
        ("void Document::AddMarkSet(Sci::Line line, int valueSet)", 1),
        (
            "void Document::DeleteMark(Sci::Line line, int markerNum)",
            2,
        ),
        ("void Document::DeleteMarkFromHandle(int markerHandle)", 3),
        ("void Document::DeleteAllMarks(int markerNum)", 4),
        (
            "int SCI_METHOD Document::SetLevel(Sci_Position line, int level)",
            5,
        ),
        (
            "void SCI_METHOD Document::DecorationFillRange(Sci_Position position, int value, Sci_Position fillLength)",
            6,
        ),
    ] {
        let start = source.find(signature).expect("marker method");
        let end = start + source[start..].find("\n}\n").expect("marker end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let me = if kind == -1 {
            "*const_cast<Document *>(this)"
        } else {
            "*this"
        };
        let row = if kind <= 2 || kind == 5 { "line" } else { "0" };
        let val = match kind {
            0 | 2 | 4 => "markerNum",
            1 => "valueSet",
            3 => "markerHandle",
            5 => "level",
            6 => "value",
            _ => "0",
        };
        let pos = if kind == 6 { "position" } else { "0" };
        let len = if kind == 6 { "fillLength" } else { "0" };
        let invoke = if kind == -1 {
            "const int result=notex_document_mark_value(&context,native,line,includeChangeHistory,static_cast<unsigned int>(MarkerOutline::HistoryRevertedToOrigin));".to_owned()
        } else {
            format!(
                "const int result=notex_document_marker_change(&context,native,{kind},{row},{val});"
            )
        };
        let ret = if matches!(kind, -1 | 0 | 5) {
            "return result;"
        } else {
            ""
        };
        let body = format!(
            "{signature} {{\nstruct Context {{Document &d;Sci::Line line;bool all;Sci::Position position,length;int value;std::exception_ptr failure;}};\nContext context{{{me},{row},{},{pos},{len},{val},{{}}}};\n{CALLBACK}\n{invoke}\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}\n}}",
            kind == 4
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("int Document::GetMark(")
        .expect("marker declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_document_markers.inc"),
        original,
    )
    .expect("marker reference");
    fs::write(output.join("notex_document_markers_adapter.inc"), ported).expect("marker adapter");
}
const DECLARATIONS: &str = r#"
struct NotexDocumentMarkerReply {Sci::Position value,position,length;};
using NotexDocumentMarkerCall=bool (*)(void *,int,Sci::Position,Sci::Position,NotexDocumentMarkerReply *) noexcept;
extern "C" int notex_document_mark_value(void *,NotexDocumentMarkerCall,Sci::Line,bool,unsigned int) noexcept;
extern "C" int notex_document_marker_change(void *,NotexDocumentMarkerCall,int,Sci::Line,int) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,NotexDocumentMarkerReply *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 1:reply->value=d.LinesTotal();break;
 case 2:reply->value=d.LineStart(a);break;
 case 3:reply->value=d.LineEnd(a);break;
 case 4:reply->value=d.EditionAt(a);break;
 case 5:reply->value=d.EditionEndRun(a);break;
 case 6:reply->value=d.EditionDeletesAt(a);break;
 case 7:reply->value=d.EditionNextDelete(a);break;
 case 8:reply->value=d.Markers()->MarkValue(a);break;
 case 9:reply->value=d.Markers()->AddMark(a,static_cast<int>(b),d.LinesTotal());break;
 case 10:d.NotifyModified(DocModification(ModificationFlags::ChangeMarker,d.LineStart(a),0,0,nullptr,a));break;
 case 11:reply->value=d.Markers()->DeleteMark(a,static_cast<int>(b),c.all);break;
 case 12:d.Markers()->DeleteMarkFromHandle(static_cast<int>(a));break;
 case 13:{DocModification m(ModificationFlags::ChangeMarker);m.line=-1;d.NotifyModified(m);break;}
 case 14:reply->value=d.Levels()->SetLevel(a,static_cast<int>(b),d.LinesTotal());break;
 case 15:{DocModification m(ModificationFlags::ChangeFold|ModificationFlags::ChangeMarker,d.LineStart(c.line),0,0,nullptr,c.line);m.foldLevelNow=static_cast<FoldLevel>(a);m.foldLevelPrev=static_cast<FoldLevel>(b);d.NotifyModified(m);break;}
 case 16:{const auto result=d.decorations->FillRange(c.position,c.value,c.length);reply->value=result.changed;reply->position=result.position;reply->length=result.fillLength;break;}
 case 17:d.NotifyModified(DocModification(ModificationFlags::ChangeIndicator|ModificationFlags::User,a,b));break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
