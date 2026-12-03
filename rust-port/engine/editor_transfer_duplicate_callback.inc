struct Context{Editor&editor;std::exception_ptr failure;std::optional<UndoGroup>undo;std::string_view eol;std::optional<std::string>text;}context{*this,{},std::nullopt,{},std::nullopt};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorTransferFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;const auto copy=[&](const SelectionRange&r){f->range={{r.caret.Position(),r.caret.VirtualSpace()},{r.anchor.Position(),r.anchor.VirtualSpace()}};};try{switch(op){
case 0:*out=e.sel.Empty();break;
case 1:c.undo.emplace(e.pdoc);break;
case 2:c.eol=e.pdoc->EOLString();break;
case 3:*out=e.sel.Count();break;
case 4:copy(e.sel.Range(a));break;
case 5:*out=e.pdoc->SciLineFromPosition(a);break;
case 6:*out=e.pdoc->LineStart(a);break;
case 7:*out=e.pdoc->LineEnd(a);break;
case 8:c.text.emplace(e.RangeText(a,b));break;
case 9:if(c.text){f->text=reinterpret_cast<const unsigned char*>(c.text->data());f->length=c.text->size();}f->eol=reinterpret_cast<const unsigned char*>(c.eol.data());f->eolLength=c.eol.size();break;
case 10:c.text.reset();break;
case 11:*out=e.sel.IsRectangular();break;
case 12:{const auto p=e.sel.Last();f->range.caret={p.Position(),p.VirtualSpace()};break;}
case 14:copy(e.sel.Rectangular());break;
case 15:(a?e.sel.Rectangular().anchor:e.sel.Rectangular().caret)=SelectionPosition(f->range.caret.position,f->range.caret.virtualSpace);break;
case 16:e.SetRectangularRange();break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
const auto insert=+[](void*opaque,ptrdiff_t position,const unsigned char*text,size_t length,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);try{*out=c.editor.pdoc->InsertString(position,std::string_view(reinterpret_cast<const char*>(text),length));return true;}catch(...){c.failure=std::current_exception();return false;}};
