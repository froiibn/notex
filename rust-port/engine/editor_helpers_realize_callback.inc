
struct Context{Editor&editor;const SelectionPosition&position;std::exception_ptr failure;}context{*this,position,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange*range,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;try{switch(op){
case 20:range->caret={c.position.Position(),c.position.VirtualSpace()};break;
case 21:*out=e.pdoc->SciLineFromPosition(a);break;
case 22:*out=e.pdoc->GetLineIndentPosition(a);break;
case 23:*out=e.pdoc->GetLineIndentation(a);break;
case 24:*out=e.pdoc->SetLineIndentation(a,static_cast<int>(b));break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
const auto insert=+[](void*opaque,ptrdiff_t at,const unsigned char*text,size_t length,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);try{*out=c.editor.pdoc->InsertString(at,std::string_view(reinterpret_cast<const char*>(text),length));return true;}catch(...){c.failure=std::current_exception();return false;}};
