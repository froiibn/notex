struct Context{Editor&editor;std::exception_ptr failure;std::string converted;std::string_view text,eol;}context{*this,{},{},text,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t,NotexEditorTransferFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;try{switch(op){
case 70:*out=e.convertPastes;break;
case 71:c.converted=Document::TransformLineEnds(c.text,e.pdoc->eolMode);c.text=c.converted;break;
case 72:f->text=reinterpret_cast<const unsigned char*>(c.text.data());f->length=c.text.size();break;
case 73:{const auto p=e.sel.Start();f->range.caret={p.Position(),p.VirtualSpace()};break;}
case 74:e.PasteRectangular(SelectionPosition(f->range.caret.position,f->range.caret.virtualSpace),c.text);break;
case 75:*out=e.pdoc->LineStartPosition(e.sel.MainCaret());break;
case 2:c.eol=e.pdoc->EOLString();break;
case 9:f->eol=reinterpret_cast<const unsigned char*>(c.eol.data());f->eolLength=c.eol.size();break;
case 22:*out=e.sel.MainCaret();break;
case 76:e.SetEmptySelection(a);break;
case 77:e.InsertPaste(c.text);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
const auto insert=+[](void*opaque,ptrdiff_t position,const unsigned char*text,size_t length,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);try{*out=c.editor.pdoc->InsertString(position,std::string_view(reinterpret_cast<const char*>(text),length));return true;}catch(...){c.failure=std::current_exception();return false;}};
