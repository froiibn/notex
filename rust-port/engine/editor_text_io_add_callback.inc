
struct Context{Editor&editor;std::exception_ptr failure;std::optional<std::string>text;}context{*this,{},std::nullopt};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexEditorTextFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;try{switch(op){
case 0:c.text.emplace(static_cast<size_t>(a),'\0');f->text=reinterpret_cast<unsigned char*>(c.text->data());f->length=c.text->size();break;
case 1:*out=e.pdoc->InsertString(e.CurrentPosition(),*c.text);break;
case 2:e.pdoc->StartStyling(e.CurrentPosition());break;
case 3:e.pdoc->SetStyles(a,c.text->c_str());break;
case 4:*out=e.sel.MainCaret();break;
case 5:e.SetEmptySelection(a);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
