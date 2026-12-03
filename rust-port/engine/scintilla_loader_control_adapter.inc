struct NotexUtf8LoaderRequest{intptr_t capacity;const char*bytes;intptr_t length;unsigned char eol;bool unstyled;int option,status;void*result;};
extern "C" int notex_utf8_loader_control(int,size_t*,NotexUtf8LoaderRequest*)noexcept;
extern "C" int notex_utf8_loader_failure_status()noexcept;
static_assert(static_cast<int>(Scintilla::DocumentOption::StylesNone)==1&&static_cast<int>(Scintilla::DocumentOption::TextLarge)==0x100&&static_cast<int>(Scintilla::DocumentOption::Default)==0&&static_cast<int>(Scintilla::Status::Failure)==1);
struct NotexUtf8LoaderContext{
 // Native ABI continuation: Rust chooses every operation and termination.
 // Typed calls execute between Rust frames so any C++ exception keeps the
 // original exception object and Document-before-exception destruction order.
 std::unique_ptr<Document>document;ILoader*loader=nullptr;IDocumentEditable*loaded=nullptr;
 static void Call(void*opaque,int op,NotexUtf8LoaderRequest*r){
  auto&c=*static_cast<NotexUtf8LoaderContext*>(opaque);
  switch(op){
  case 0:c.document=std::make_unique<Document>(static_cast<Scintilla::DocumentOption>(r->option));break;
  case 1:c.document->Allocate(r->capacity);break;case 2:c.document->SetUndoCollection(false);break;case 3:c.document->AddRef();break;
  case 4:r->result=static_cast<ILoader*>(c.document.release());break;
  case 5:r->status=c.loader->AddData(r->bytes,r->length);break;
  case 6:static_cast<Document*>(c.loader)->eolMode=static_cast<Scintilla::EndOfLine>(r->eol);break;
  case 7:static_cast<Document*>(c.loader)->SetUndoCollection(true);break;case 8:static_cast<Document*>(c.loader)->DeleteUndoHistory();break;case 9:static_cast<Document*>(c.loader)->SetSavePoint();break;
  case 10:r->result=c.loader->ConvertToDocument();break;case 11:c.loader->Release();break;case 12:c.loaded->Release();break;
  }
 }
 void Run(int method,NotexUtf8LoaderRequest&r){size_t step=0;int operation;while((operation=notex_utf8_loader_control(method,&step,&r))>=0)Call(this,operation,&r);}
};
extern "C" ILoader*notex_utf8_loader_create(Sci::Position capacity,bool unstyled)noexcept{try{NotexUtf8LoaderContext c;NotexUtf8LoaderRequest r{};r.capacity=capacity;r.unstyled=unstyled;c.Run(0,r);return static_cast<ILoader*>(r.result);}catch(...){return nullptr;}}
extern "C" int notex_utf8_loader_append(ILoader*loader,const char*bytes,Sci::Position length)noexcept{try{NotexUtf8LoaderContext c;c.loader=loader;NotexUtf8LoaderRequest r{};r.bytes=bytes;r.length=length;c.Run(1,r);return r.status;}catch(...){return notex_utf8_loader_failure_status();}}
extern "C" void*notex_utf8_loader_finish(ILoader*loader,unsigned char eol)noexcept{try{NotexUtf8LoaderContext c;c.loader=loader;NotexUtf8LoaderRequest r{};r.eol=eol;c.Run(2,r);return r.result;}catch(...){return nullptr;}}
extern "C" void notex_utf8_loader_discard(ILoader*loader)noexcept{try{NotexUtf8LoaderContext c;c.loader=loader;NotexUtf8LoaderRequest r{};c.Run(3,r);}catch(...){}}
extern "C" void notex_utf8_loaded_document_release(IDocumentEditable*loaded)noexcept{try{NotexUtf8LoaderContext c;c.loaded=loaded;NotexUtf8LoaderRequest r{};c.Run(4,r);}catch(...){}}
