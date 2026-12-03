use std::{fs, path::Path};
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, operation) in [
        (
            "bool Document::AddWatcher(DocWatcher *watcher, void *userData)",
            -1,
        ),
        (
            "bool Document::RemoveWatcher(DocWatcher *watcher, void *userData) noexcept",
            -2,
        ),
        ("void Document::NotifyModifyAttempt()", 0),
        ("void Document::NotifySavePoint(bool atSavePoint)", 1),
        ("void Document::NotifyGroupCompleted() noexcept", 2),
        ("void Document::NotifyModified(DocModification mh)", 3),
        ("void SCI_METHOD Document::SetErrorStatus(int status)", 4),
        ("Document::~Document()", 5),
    ] {
        let start = source.find(signature).expect("original watcher method");
        let end = start + source[start..].find("\n}\n").expect("watcher method end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        let parameters = match operation {
            -1 | -2 => "watcher,userData,nullptr,0,false",
            1 => "nullptr,nullptr,nullptr,0,atSavePoint",
            3 => "nullptr,nullptr,&mh,0,false",
            4 => "nullptr,nullptr,nullptr,status,false",
            _ => "nullptr,nullptr,nullptr,0,false",
        };
        let mut body = format!(
            "{signature} {{\nstruct Context {{Document &d;DocWatcher *watcher;void *user;DocModification *modification;int status;bool save;std::exception_ptr failure;}};\nContext context{{*this,{parameters},{{}}}};\n{CALLBACK}\n"
        );
        if operation < 0 {
            body.push_str(&format!("const bool result=notex_document_watch_change(&context,native,watcher,userData,{});\n",operation==-2));
            if operation == -1 {
                body.push_str("if(context.failure)std::rethrow_exception(context.failure);\n");
            }
            body.push_str("return result;\n}");
        } else {
            let flags = if operation == 3 {
                "FlagSet(mh.modificationType,ModificationFlags::InsertText),FlagSet(mh.modificationType,ModificationFlags::DeleteText)"
            } else {
                "false,false"
            };
            body.push_str(&format!("notex_document_watch_notify(&context,native,{operation},{flags});\nif(context.failure)std::rethrow_exception(context.failure);\n}}"));
        }
        source.replace_range(start..end, &body);
        ported.push_str(&body);
        ported.push('\n');
    }
    let start = source
        .find("Document::~Document()")
        .expect("watcher declarations position");
    source.insert_str(start, DECLARATIONS);
    if !source.contains("#include <exception>") {
        source.insert_str(0, "#include <exception>\n");
    }
    fs::write(
        output.join("notex_reference_document_watchers.inc"),
        original,
    )
    .expect("watcher reference");
    fs::write(output.join("notex_document_watchers_adapter.inc"), ported).expect("watcher adapter");
}
const DECLARATIONS: &str = r#"
struct NotexDocumentWatchReply {size_t count;void *watcher;void *user;};
using NotexDocumentWatchCall=bool (*)(void *,int,size_t,int,NotexDocumentWatchReply *) noexcept;
extern "C" bool notex_document_watch_change(void *,NotexDocumentWatchCall,void *,void *,bool) noexcept;
extern "C" void notex_document_watch_notify(void *,NotexDocumentWatchCall,int,bool,bool) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,size_t index,int kind,NotexDocumentWatchReply *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{
  auto &d=c.d;
  switch(op){
  case 0:reply->count=d.watchers.size();break;
  case 1:reply->watcher=d.watchers[index].watcher;reply->user=d.watchers[index].userData;break;
  case 2:d.watchers.emplace_back(c.watcher,c.user);break;
  case 3:d.watchers.erase(d.watchers.begin()+static_cast<ptrdiff_t>(index));break;
  case 4:d.decorations->InsertSpace(c.modification->position,c.modification->length);break;
  case 5:d.decorations->DeleteRange(c.modification->position,c.modification->length);break;
  case 10:{const auto &w=d.watchers[index];switch(kind){
   case 0:w.watcher->NotifyModifyAttempt(&d,w.userData);break;
   case 1:w.watcher->NotifySavePoint(&d,w.userData,c.save);break;
   case 2:w.watcher->NotifyGroupCompleted(&d,w.userData);break;
   case 3:w.watcher->NotifyModified(&d,*c.modification,w.userData);break;
   case 4:w.watcher->NotifyErrorOccurred(&d,w.userData,static_cast<Status>(c.status));break;
   case 5:w.watcher->NotifyDeleted(&d,w.userData);break;
  }break;}
  }
  return true;
 }catch(...){c.failure=std::current_exception();return false;}
};
"#;
