use std::{fs, path::Path};
pub fn replace(source: &mut String, repository: &Path, output: &Path) {
    let signature = "void Document::ConvertLineEnds(";
    let pristine = fs::read_to_string(repository.join("scintilla/src/Document.cxx"))
        .unwrap()
        .replace("\r\n", "\n");
    let first = pristine.find(signature).unwrap();
    let last = first + pristine[first..].find("\n}\n").unwrap() + 2;
    fs::write(
        output.join("notex_reference_document_eol_controller.inc"),
        &pristine[first..last],
    )
    .unwrap();
    let first = source.find(signature).unwrap();
    let helper_first=source[..source.find("enum class NotexEolEditKind").unwrap()].rfind("namespace {").unwrap();
    fs::write(output.join("notex_document_eol_controller_helpers.inc"), &source[helper_first..first]).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    let body = format!("{DECLARATIONS}\n{BODY}");
    source.replace_range(first..last, &body);
    fs::write(
        output.join("notex_document_eol_controller_adapter.inc"),
        body.replace(
            "Document::ConvertLineEnds(",
            "Document::ConvertLineEndsPort(",
        ),
    )
    .unwrap();
}
const DECLARATIONS: &str = r#"
struct NotexDocumentEolReply{Sci::Position position;unsigned char kind;};
using NotexDocumentEolCall=bool (*)(void *,int,Sci::Position,Sci::Position,NotexDocumentEolReply *)noexcept;
extern "C" void notex_document_eol_controller(void *,NotexDocumentEolCall)noexcept;
static_assert(static_cast<int>(NotexEolEditKind::None)==0&&static_cast<int>(NotexEolEditKind::DeleteFirst)==1&&static_cast<int>(NotexEolEditKind::DeleteSecond)==2&&static_cast<int>(NotexEolEditKind::InsertCr)==3&&static_cast<int>(NotexEolEditKind::AppendLf)==4&&static_cast<int>(NotexEolEditKind::ReplaceCr)==5&&static_cast<int>(NotexEolEditKind::ReplaceLf)==6);
"#;
const BODY: &str = r#"
void Document::ConvertLineEnds(EndOfLine mode){
 UndoGroup ug(this);
 struct Context{Document &d;EndOfLine mode;std::exception_ptr failure;};Context context{*this,mode,{}};
 const auto native=+[](void *opaque,int op,Sci::Position a,Sci::Position b,NotexDocumentEolReply *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
  try{switch(op){
   case 0:{const auto edit=NextEolEdit(c.d.cb.AllView(),a,c.mode);reply->position=edit.position;reply->kind=static_cast<unsigned char>(edit.kind);break;}
   case 1:reply->position=c.d.DeleteChars(a,1);break;
   case 2:reply->position=c.d.InsertString(a,b?"\n":"\r",1);break;
   case 3:reply->position=c.d.LengthNoExcept();break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 notex_document_eol_controller(&context,native);
 if(context.failure)std::rethrow_exception(context.failure);
}
"#;

