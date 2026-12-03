
struct Context{Editor&editor;std::exception_ptr failure;std::optional<UndoGroup>undo;std::string substituted;std::string_view text;}context{*this,{},std::nullopt,{},text};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorSearchFrame*f,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&e=c.editor;const auto position=[](const NotexNavigationPosition&p){return SelectionPosition(p.position,p.virtualSpace);};try{switch(op){
case 0:e.pdoc->CheckPosition(e.targetRange.start.Position());break;
case 1:c.undo.emplace(e.pdoc);break;
case 2:f->range={{e.targetRange.start.Position(),e.targetRange.start.VirtualSpace()},{e.targetRange.end.Position(),e.targetRange.end.VirtualSpace()}};break;
case 3:e.targetRange.start=position(f->range.caret);e.targetRange.end=position(f->range.anchor);break;
case 4:e.pdoc->DeleteChars(a,b);break;
case 5:{const auto p=e.RealizeVirtualSpace(position(f->range.caret));f->range.caret={p.Position(),p.VirtualSpace()};break;}
case 6:*out=e.pdoc->InsertString(a,c.text);break;
case 7:*out=c.text.size();break;
case 10:{Sci::Position length=c.text.size();f->text=reinterpret_cast<const unsigned char*>(e.pdoc->SubstituteByPosition(c.text.data(),&length));f->length=static_cast<size_t>(length);break;}
case 11:c.substituted.assign(reinterpret_cast<const char*>(f->text),f->length);c.text=c.substituted;break;
case 12:{Range range(f->range.caret.position,f->range.anchor.position);e.pdoc->TrimReplacement(c.text,range);f->range.caret={range.start,0};f->range.anchor={range.end,0};break;}
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
