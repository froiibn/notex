use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, mode) in [
        ("Sci::Position Document::Undo()", 0),
        ("Sci::Position Document::Redo()", 1),
        ("void Document::TentativeUndo()", 2),
    ] {
        let start = source.find(signature).expect("document replay method");
        let end = start + source[start..].find("\n}\n").expect("document replay end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let invoke = if mode == 2 {
            format!(
                "notex_document_replay(&context,native,{mode});\nif(context.failure)std::rethrow_exception(context.failure);"
            )
        } else {
            format!(
                "const Sci::Position result=notex_document_replay(&context,native,{mode});\nif(context.failure)std::rethrow_exception(context.failure);\nreturn result;"
            )
        };
        let body = format!(
            "{signature} {{\nstruct Context {{Document &d;int mode;Action action;std::exception_ptr failure;}};\nContext context{{*this,{mode},{{}},{{}}}};\n{CALLBACK}\n{invoke}\n}}"
        );
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("void Document::TentativeUndo()")
        .expect("replay declaration position");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(output.join("notex_reference_document_undo.inc"), original)
        .expect("document replay reference");
    fs::write(output.join("notex_document_undo_adapter.inc"), ported)
        .expect("document replay adapter");
}
const DECLARATIONS: &str = r#"
static_assert(static_cast<int>(ActionType::insert)==0&&static_cast<int>(ActionType::remove)==1&&static_cast<int>(ActionType::container)==2);
static_assert(static_cast<int>(ModificationFlags::InsertText)==1&&static_cast<int>(ModificationFlags::DeleteText)==2&&static_cast<int>(ModificationFlags::Undo)==0x20&&static_cast<int>(ModificationFlags::Redo)==0x40&&static_cast<int>(ModificationFlags::MultiStepUndoRedo)==0x80&&static_cast<int>(ModificationFlags::LastStepInUndoRedo)==0x100&&static_cast<int>(ModificationFlags::BeforeInsert)==0x400&&static_cast<int>(ModificationFlags::BeforeDelete)==0x800&&static_cast<int>(ModificationFlags::MultilineUndoRedo)==0x1000&&static_cast<int>(ModificationFlags::Container)==0x40000);
struct NotexDocumentReplayReply {Sci::Position value,position,length;};
using NotexDocumentReplayCall=bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position,NotexDocumentReplayReply *) noexcept;
extern "C" Sci::Position notex_document_replay(void *,NotexDocumentReplayCall,int) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,Sci::Position a,Sci::Position b,Sci::Position n,NotexDocumentReplayReply *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:d.CheckReadOnly();break;
 case 1:reply->value=d.enteredModification;break;
 case 2:d.enteredModification=static_cast<int>(a);break;
 case 3:reply->value=d.cb.IsCollectingUndo();break;
 case 4:reply->value=d.cb.IsReadOnly();break;
 case 5:reply->value=d.cb.IsSavePoint();break;
 case 6:reply->value=c.mode==2?d.cb.TentativeSteps():(c.mode==1?d.cb.StartRedo():d.cb.StartUndo());break;
 case 7:reply->value=d.LinesTotal();break;
 case 8:c.action=c.mode==1?d.cb.GetRedoStep():d.cb.GetUndoStep();reply->value=static_cast<int>(c.action.at);reply->position=c.action.position;reply->length=c.action.lenData;break;
 case 9:if(c.action.at==ActionType::container){DocModification m(static_cast<ModificationFlags>(a));m.token=c.action.position;d.NotifyModified(m);}else{d.NotifyModified(DocModification(static_cast<ModificationFlags>(a),c.action));}break;
 case 10:if(c.mode==1)d.cb.PerformRedoStep();else d.cb.PerformUndoStep();break;
 case 11:reply->value=d.LengthNoExcept();break;
 case 12:reply->value=d.NextPosition(a,-1);break;
 case 13:d.ModifiedAt(a);break;
 case 14:d.NotifyModified(DocModification(static_cast<ModificationFlags>(a),c.action.position,c.action.lenData,n,c.action.data,0,b));break;
 case 15:d.NotifySavePoint(a!=0);break;
 case 17:reply->value=d.TentativeActive();break;
 case 18:d.cb.TentativeCommit();break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;
