use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    let mut methods = Vec::new();
    for (kind, name) in [(0, "Margin"), (1, "Annotation"), (2, "EOLAnnotation")] {
        methods.push((
            format!("void Document::{name}SetText(Sci::Line line, const char *text)"),
            kind,
            0,
        ));
        methods.push((
            format!("void Document::{name}SetStyle(Sci::Line line, int style)"),
            kind,
            1,
        ));
        if kind != 2 {
            methods.push((
                format!(
                    "void Document::{name}SetStyles(Sci::Line line, const unsigned char *styles)"
                ),
                kind,
                2,
            ));
        }
        methods.push((format!("void Document::{name}ClearAll()"), kind, 3));
    }
    methods.push((
        "int SCI_METHOD Document::SetLineState(Sci_Position line, int state)".to_owned(),
        0,
        4,
    ));
    for (signature, kind, operation) in methods {
        let start = source.find(&signature).expect("annotation method");
        let end = start + source[start..].find("\n}\n").expect("annotation end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let args = match operation {
            0 => "text,0,nullptr",
            1 => "nullptr,style,nullptr",
            2 => "nullptr,0,styles",
            _ => "nullptr,0,nullptr",
        };
        let invoke = if operation == 4 {
            "const int previous=notex_document_line_state(&context,native,line,state);".to_owned()
        } else {
            format!(
                "notex_document_annotation(&context,native,{kind},{operation},{});",
                if operation == 3 { "0" } else { "line" }
            )
        };
        let ret = if operation == 4 {
            "return previous;"
        } else {
            ""
        };
        let body = format!(
            "{signature} {{\nstruct Context {{Document &d;int kind;const char *text;int style;const unsigned char *styles;std::exception_ptr failure;}};\nContext context{{*this,{kind},{args},{{}}}};\n{CALLBACK}\n{invoke}\nif(context.failure)std::rethrow_exception(context.failure);\n{ret}\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("int SCI_METHOD Document::SetLineState(")
        .expect("annotation declarations position");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_document_annotations.inc"),
        original,
    )
    .expect("annotation reference");
    fs::write(
        output.join("notex_document_annotations_adapter.inc"),
        ported,
    )
    .expect("annotation adapter");
}
const DECLARATIONS: &str = r#"
using NotexDocumentAnnotationCall=bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" void notex_document_annotation(void *,NotexDocumentAnnotationCall,int,int,Sci::Position) noexcept;
extern "C" int notex_document_line_state(void *,NotexDocumentAnnotationCall,Sci::Position,int) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;
  if(op==0){*reply=d.LinesTotal();return true;}
  if(op==9){*reply=d.States()->SetLineState(a,static_cast<int>(b),d.LinesTotal());return true;}
  if(op==10){d.NotifyModified(DocModification(ModificationFlags::ChangeLineState,d.LineStart(a),0,0,nullptr,a));return true;}
  auto *storage=c.kind==0?d.Margins():(c.kind==1?d.Annotations():d.EOLAnnotations());
  switch(op){
  case 1:*reply=storage->Empty();break;
  case 2:*reply=d.AnnotationLines(a);break;
  case 3:storage->SetText(a,c.text);break;
  case 4:storage->SetStyle(a,c.style);break;
  case 5:storage->SetStyles(a,c.styles);break;
  case 6:{DocModification m(c.kind==0?ModificationFlags::ChangeMargin:(c.kind==1?ModificationFlags::ChangeAnnotation:ModificationFlags::ChangeEOLAnnotation),d.LineStart(a),0,0,nullptr,a);m.annotationLinesAdded=b;d.NotifyModified(m);break;}
  case 7:storage->ClearAll();break;
  case 8:if(c.kind==0)d.MarginSetText(a,nullptr);else if(c.kind==1)d.AnnotationSetText(a,nullptr);else d.EOLAnnotationSetText(a,nullptr);break;
  }return true;
 }catch(...){c.failure=std::current_exception();return false;}
};
"#;
