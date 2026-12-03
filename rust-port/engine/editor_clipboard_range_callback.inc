
struct Context{const Editor&editor;std::exception_ptr failure;std::optional<std::string>text;}context{*this,{},std::nullopt};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorClipboardFrame*,ptrdiff_t*)noexcept{auto&c=*static_cast<Context*>(opaque);try{switch(op){case 90:c.text.emplace(static_cast<size_t>(a),'\0');break;case 91:c.editor.pdoc->GetCharRange(c.text->data(),a,b);break;default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
