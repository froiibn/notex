
struct Context{const Editor&editor;char*buffer;std::exception_ptr failure;}context{*this,buffer,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorTextFrame*,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);try{switch(op){
case 0:*out=c.editor.pdoc->CharAt(a);break;
case 1:*out=c.editor.pdoc->StyleAtNoExcept(a);break;
case 10:*out=c.editor.pdoc->Length();break;
case 11:PLATFORM_ASSERT((a+b)<=c.editor.pdoc->Length());c.editor.pdoc->GetCharRange(c.buffer,a,b);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
