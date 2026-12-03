
struct Context{Editor&editor;std::exception_ptr failure;}context{*this,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t,ptrdiff_t,NotexEditorSearchFrame*f,ptrdiff_t*)noexcept{auto&c=*static_cast<Context*>(opaque);try{if(op!=20)return false;Sci::Position length=f->length;f->text=reinterpret_cast<const unsigned char*>(c.editor.pdoc->SubstituteByPosition(reinterpret_cast<const char*>(f->text),&length));f->length=static_cast<size_t>(length);return true;}catch(...){c.failure=std::current_exception();return false;}};
