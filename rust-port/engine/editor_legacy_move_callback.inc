
struct Context{Editor&editor;std::exception_ptr failure;std::optional<UndoGroup>undo;std::string selected;std::string_view eol;}context{*this,{},std::nullopt,{}, {}};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorLegacyFrame*frame,ptrdiff_t*output)noexcept{auto&context=*static_cast<Context*>(opaque);auto&editor=context.editor;
try{switch(op){
case 0:context.undo.emplace(editor.pdoc);break;
case 4:*output=editor.pdoc->SciLineFromPosition(a);break;
case 5:*output=editor.pdoc->LineStart(a);break;
case 22:context.selected=editor.RangeText(a,b);break;
case 24:frame->first=reinterpret_cast<const unsigned char*>(context.selected.data());frame->firstLength=context.selected.size();break;
case 27:*output=editor.SelectionStart().Position();break;
case 28:*output=editor.SelectionEnd().Position();break;
case 29:*output=editor.pdoc->Length();break;
case 30:context.eol=editor.pdoc->EOLString();break;
case 31:frame->second=reinterpret_cast<const unsigned char*>(context.eol.data());frame->secondLength=context.eol.size();break;
case 32:*output=editor.pdoc->LinesTotal();break;
case 33:editor.SetSelection(a,b);break;
case 34:editor.ClearSelection();break;
case 35:*output=editor.CurrentPosition();break;
case 36:*output=editor.pdoc->MovePositionOutsideChar(a,static_cast<int>(b));break;
case 37:{const Point p=editor.LocationFromPosition(editor.CurrentPosition());frame->x=p.x;frame->y=p.y;break;}
case 38:*output=editor.LineFromLocation(Point(frame->x,frame->y));break;
case 39:editor.GoToLine(a);break;
case 40:*output=editor.sel.IsRectangular();break;
case 41:{const SelectionRange r=editor.sel.Rectangular();frame->range={{r.caret.Position(),r.caret.VirtualSpace()},{r.anchor.Position(),r.anchor.VirtualSpace()}};break;}
case 42:editor.sel.Clear();break;
case 43:editor.sel.SetSelection(SelectionRange(SelectionPosition(frame->range.caret.position,frame->range.caret.virtualSpace),SelectionPosition(frame->range.anchor.position,frame->range.anchor.virtualSpace)));break;
case 44:editor.SetSelection(editor.CurrentPosition(),editor.CurrentPosition()+a);break;
default:return false;}return true;}catch(...){context.failure=std::current_exception();return false;}};
const auto insert=+[](void*opaque,ptrdiff_t position,const unsigned char*text,size_t length,ptrdiff_t*output)noexcept{auto&context=*static_cast<Context*>(opaque);try{*output=context.editor.pdoc->InsertString(position,std::string_view(reinterpret_cast<const char*>(text),length));return true;}catch(...){context.failure=std::current_exception();return false;}};
