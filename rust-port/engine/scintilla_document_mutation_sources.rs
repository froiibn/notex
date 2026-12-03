use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, kind) in [
        (
            "bool Document::DeleteChars(Sci::Position pos, Sci::Position len)",
            0,
        ),
        (
            "Sci::Position Document::InsertString(Sci::Position position, const char *s, Sci::Position insertLength)",
            1,
        ),
        ("void Document::CheckReadOnly()", 2),
        ("void Document::ModifiedAt(Sci::Position pos) noexcept", 3),
        ("void Document::SetSavePoint()", 4),
        ("void Document::EndUndoAction() noexcept", 5),
    ] {
        let start = source.find(signature).expect("document mutation method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("document mutation end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let body = if kind == 3 {
            format!("{signature} {{endStyled=notex_document_modified_at(endStyled,pos);}}")
        } else {
            let args = match kind {
                0 => "pos,len,nullptr",
                1 => "position,insertLength,s",
                _ => "0,0,nullptr",
            };
            let invoke = match kind {
                0 => "const bool result=notex_document_mutate(&context,native,false,pos,len)!=0;",
                1 => {
                    "const Sci::Position result=notex_document_mutate(&context,native,true,position,insertLength);"
                }
                2 => "notex_document_readonly_check(&context,native);",
                4 => "notex_document_savepoint(&context,native);",
                _ => "notex_document_end_undo(&context,native);",
            };
            let check = if kind == 5 {
                ""
            } else {
                "if(context.failure)std::rethrow_exception(context.failure);"
            };
            let ret = if kind < 2 { "return result;" } else { "" };
            format!(
                "{signature} {{\nstruct Context {{Document &d;Sci::Position position,length;const char *s;const char *text=nullptr;bool sequence=false;std::exception_ptr failure;}};\nContext context{{*this,{args}}};\n{CALLBACK}\n{invoke}\n{check}\n{ret}\n}}"
            )
        };
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("void Document::SetSavePoint()")
        .expect("mutation declarations position");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_document_mutation.inc"),
        original,
    )
    .expect("mutation reference");
    fs::write(output.join("notex_document_mutation_adapter.inc"), ported)
        .expect("mutation adapter");
}
const DECLARATIONS: &str = r#"
using NotexDocumentMutationCall=bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" Sci::Position notex_document_mutate(void *,NotexDocumentMutationCall,bool,Sci::Position,Sci::Position) noexcept;
extern "C" void notex_document_readonly_check(void *,NotexDocumentMutationCall) noexcept;
extern "C" Sci::Position notex_document_modified_at(Sci::Position,Sci::Position) noexcept;
extern "C" void notex_document_savepoint(void *,NotexDocumentMutationCall) noexcept;
extern "C" void notex_document_end_undo(void *,NotexDocumentMutationCall) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,Sci::Position *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:*reply=d.LengthNoExcept();break;
 case 1:d.CheckPosition(c.position);break;
 case 2:d.CheckReadOnly();break;
 case 3:*reply=d.cb.IsReadOnly();break;
 case 4:*reply=d.enteredModification;break;
 case 5:d.enteredModification=static_cast<int>(a);break;
 case 6:*reply=d.cb.IsCollectingUndo();break;
 case 7:*reply=d.cb.CanRedo();break;
 case 8:d.TruncateUndoComments(d.cb.UndoCurrent());break;
 case 11:*reply=d.LinesTotal();break;
 case 12:*reply=d.cb.IsSavePoint();break;
 case 13:c.text=d.cb.DeleteChars(c.position,c.length,c.sequence);break;
 case 14:d.NotifySavePoint(false);break;
 case 16:d.ModifiedAt(a);break;
 case 17:*reply=d.NextPosition(a,-1);break;
 case 20:d.NotifyModified(DocModification(ModificationFlags::InsertCheck,c.position,c.length,0,c.s));break;
 case 21:d.NotifyModified(DocModification(ModificationFlags::BeforeInsert|ModificationFlags::User,c.position,c.length,0,c.s));break;
 case 22:d.NotifyModified(DocModification(ModificationFlags::BeforeDelete|ModificationFlags::User,c.position,c.length,0,nullptr));break;
 case 23:d.NotifyModified(DocModification(ModificationFlags::InsertText|ModificationFlags::User|(c.sequence?ModificationFlags::StartAction:ModificationFlags::None),c.position,c.length,b,c.text));break;
 case 24:d.NotifyModified(DocModification(ModificationFlags::DeleteText|ModificationFlags::User|(c.sequence?ModificationFlags::StartAction:ModificationFlags::None),c.position,c.length,b,c.text));break;
 case 25:d.insertionSet=false;d.insertion.clear();break;
 case 26:*reply=d.insertionSet;break;
 case 27:*reply=d.insertion.empty();break;
 case 28:c.s=d.insertion.c_str();c.length=d.insertion.length();*reply=c.length;break;
 case 29:std::string().swap(d.insertion);break;
 case 30:c.text=d.cb.InsertString(c.position,c.s,c.length,c.sequence);break;
 case 31:d.NotifySavePoint(true);break;
 case 32:d.cb.SetSavePoint();break;
 case 33:*reply=d.enteredReadOnlyCount;break;
 case 34:d.enteredReadOnlyCount=static_cast<int>(a);break;
 case 35:d.NotifyModifyAttempt();break;
 case 36:d.cb.EndUndoAction();break;
 case 37:*reply=d.UndoSequenceDepth();break;
 case 38:d.NotifyGroupCompleted();break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
