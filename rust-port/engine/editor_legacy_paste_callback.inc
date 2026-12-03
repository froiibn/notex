
struct Context{Editor&editor;std::exception_ptr failure;std::optional<UndoGroup>undo;std::string_view eol;}context{*this,{},std::nullopt,{}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorLegacyFrame*frame,ptrdiff_t*output)noexcept{auto&context=*static_cast<Context*>(opaque);auto&editor=context.editor;
const auto position=[&](){return SelectionPosition(frame->range.caret.position,frame->range.caret.virtualSpace);};
try{switch(op){
case 0:context.undo.emplace(editor.pdoc);break;
case 2:editor.sel.RangeMain()=SelectionRange(position());break;
case 4:*output=editor.pdoc->SciLineFromPosition(a);break;
case 9:{const SelectionPosition p=editor.RealizeVirtualSpace(editor.sel.RangeMain().caret);frame->range.caret={p.Position(),p.VirtualSpace()};break;}
case 21:*output=editor.sel.MainCaret();break;
case 30:context.eol=editor.pdoc->EOLString();break;
case 31:frame->second=reinterpret_cast<const unsigned char*>(context.eol.data());frame->secondLength=context.eol.size();break;
case 32:*output=editor.pdoc->LinesTotal();break;
case 42:editor.sel.Clear();break;
case 70:*output=editor.pdoc->IsReadOnly();break;
case 71:*output=editor.SelectionContainsProtected();break;
case 72:editor.sel.RangeMain().caret=position();break;
case 73:*output=editor.XFromPosition(editor.sel.RangeMain().caret);break;
case 74:*output=editor.vs.styles.size();break;
case 75:frame->x=editor.vs.styles[static_cast<size_t>(a)].spaceWidth;break;
case 76:*output=editor.PositionFromLineX(a,static_cast<int>(b));break;
case 77:editor.sel.RangeMain().caret.SetPosition(a);break;
case 78:*output=editor.pdoc->IsLineEndPosition(editor.sel.MainCaret());break;
case 79:editor.sel.RangeMain().caret.Add(a);break;
case 80:*output=editor.pdoc->LengthNoExcept();break;
case 81:editor.SetEmptySelection(position());break;
default:return false;}return true;}catch(...){context.failure=std::current_exception();return false;}};
const auto insert=+[](void*opaque,ptrdiff_t position,const unsigned char*text,size_t length,ptrdiff_t*output)noexcept{auto&context=*static_cast<Context*>(opaque);try{*output=context.editor.pdoc->InsertString(position,std::string_view(reinterpret_cast<const char*>(text),length));return true;}catch(...){context.failure=std::current_exception();return false;}};
