
struct Context{Editor&editor;const char*text;Sci::Position length;std::exception_ptr failure;bool inTry=false;}context{*this,text,length,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorSearchFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;try{switch(op){
case 0:*out=c.length;break;
case 1:*out=e.pdoc->HasCaseFolder();break;
case 2:e.pdoc->SetCaseFolder(e.CaseFolderForEncoding());break;
case 3:c.inTry=true;break;
case 4:f->range.caret={e.targetRange.start.Position(),e.targetRange.start.VirtualSpace()};f->range.anchor={e.targetRange.end.Position(),e.targetRange.end.VirtualSpace()};break;
case 5:{Sci::Position length=static_cast<Sci::Position>(f->length);*out=e.pdoc->FindText(a,b,c.text,e.searchFlags,&length);f->length=static_cast<size_t>(length);break;}
case 9:e.targetRange.start.SetPosition(a);e.targetRange.end.SetPosition(b);break;
case 10:c.inTry=false;break;
case 11:e.errorStatus=Status::RegEx;c.inTry=false;break;
default:return false;}return true;}catch(RegexError&){if(c.inTry){f->regexError=true;return true;}c.failure=std::current_exception();return false;}catch(...){c.failure=std::current_exception();return false;}};
