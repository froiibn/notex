use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, mode) in [
        ("LineEndType Document::LineEndTypesSupported() const", 0),
        ("bool Document::SetDBCSCodePage(int dbcsCodePage_)", 1),
        (
            "bool Document::SetLineEndTypesAllowed(LineEndType lineEndBitSet_)",
            2,
        ),
        ("void Document::Init()", 3),
        ("void Document::InsertLine(Sci::Line line)", 4),
        (
            "void Document::InsertLines(Sci::Line line, Sci::Line lines)",
            5,
        ),
        ("void Document::RemoveLine(Sci::Line line)", 6),
    ] {
        let start = source
            .find(signature)
            .expect("document configuration method");
        let end = start + source[start..].find("\n}\n").expect("configuration end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let me = if mode == 0 {
            "*const_cast<Document *>(this)"
        } else {
            "*this"
        };
        let line = if mode >= 4 { "line" } else { "0" };
        let lines = if mode == 5 { "lines" } else { "0" };
        let value = if mode == 1 {
            "dbcsCodePage_"
        } else if mode == 2 {
            "static_cast<int>(lineEndBitSet_)"
        } else {
            "0"
        };
        let invoke = if mode < 3 {
            format!(
                "const int result=notex_document_configure(&context,native,{mode},{value},CpUtf8);"
            )
        } else {
            "notex_document_per_line(&context,native);".to_owned()
        };
        let ret = if mode == 0 {
            "return static_cast<LineEndType>(result);"
        } else if mode < 3 {
            "return result!=0;"
        } else {
            ""
        };
        let body = format!(
            "{signature} {{\nstruct Context {{Document &d;int mode;Sci::Line line,lines;std::exception_ptr failure;}};\nContext context{{{me},{mode},{line},{lines},{{}}}};\n{CALLBACK}\n{invoke}\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("void Document::Init()")
        .expect("config declarations");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_document_configuration.inc"),
        original,
    )
    .expect("configuration reference");
    fs::write(
        output.join("notex_document_configuration_adapter.inc"),
        ported,
    )
    .expect("configuration adapter");
}
const DECLARATIONS: &str = r#"
using NotexDocumentConfigCall=bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" int notex_document_configure(void *,NotexDocumentConfigCall,int,int,int) noexcept;
extern "C" void notex_document_per_line(void *,NotexDocumentConfigCall) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:*reply=d.dbcsCodePage;break;
 case 1:d.dbcsCodePage=static_cast<int>(a);break;
 case 2:d.SetCaseFolder(nullptr);break;
 case 3:*reply=static_cast<int>(d.lineEndBitSet);break;
 case 4:*reply=static_cast<int>(d.LineEndTypesSupported());break;
 case 5:d.cb.SetLineEndTypes(static_cast<LineEndType>(a));break;
 case 6:d.cb.SetUTF8Substance(a!=0);break;
 case 7:d.ModifiedAt(0);break;
 case 8:*reply=d.pli!=nullptr;break;
 case 9:*reply=static_cast<int>(d.pli->LineEndTypesSupported());break;
 case 10:d.lineEndBitSet=static_cast<LineEndType>(a);break;
 case 11:*reply=static_cast<int>(d.cb.GetLineEndTypes());break;
 case 20:*reply=sizeof(d.perLineData)/sizeof(d.perLineData[0]);break;
 case 21:*reply=d.perLineData[static_cast<size_t>(a)]!=nullptr;break;
 case 22:{auto &data=d.perLineData[static_cast<size_t>(a)];switch(c.mode){case 3:data->Init();break;case 4:data->InsertLine(c.line);break;case 5:data->InsertLines(c.line,c.lines);break;case 6:data->RemoveLine(c.line);break;}break;}
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
