
struct Context{Editor&editor;NotexFindStructure*query;uptr_t flags;std::exception_ptr failure;bool inTry=false;}context{*this,static_cast<NotexFindStructure*>(PtrFromSPtr(lParam)),wParam,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorSearchFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;try{switch(op){
case 0:*out=strlen(c.query->lpstrText);break;
case 1:*out=e.pdoc->HasCaseFolder();break;
case 2:e.pdoc->SetCaseFolder(e.CaseFolderForEncoding());break;
case 3:c.inTry=true;break;
case 4:f->range.caret.position=c.query->chrg.cpMin;f->range.anchor.position=c.query->chrg.cpMax;break;
case 5:{Sci::Position length=static_cast<Sci::Position>(f->length);*out=e.pdoc->FindText(a,b,c.query->lpstrText,static_cast<FindOption>(c.flags),&length);f->length=static_cast<size_t>(length);break;}
case 8:c.query->chrgText.cpMin=static_cast<decltype(c.query->chrgText.cpMin)>(a);c.query->chrgText.cpMax=static_cast<decltype(c.query->chrgText.cpMax)>(b);break;
case 10:c.inTry=false;break;
case 11:e.errorStatus=Status::RegEx;c.inTry=false;break;
default:return false;}return true;}catch(RegexError&){if(c.inTry){f->regexError=true;return true;}c.failure=std::current_exception();return false;}catch(...){c.failure=std::current_exception();return false;}};
