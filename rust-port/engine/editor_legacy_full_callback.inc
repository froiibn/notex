
 struct Buffers{std::string first,second;};
 struct Context{Editor &editor;std::exception_ptr failure;std::optional<UndoGroup>undo;std::optional<Buffers>buffers;}context{*this,{},std::nullopt,std::nullopt};
 const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexEditorLegacyFrame*frame,ptrdiff_t*output)noexcept{
 auto&context=*static_cast<Context*>(opaque);auto&editor=context.editor;
 const auto native=[&](){return SelectionRange(SelectionPosition(frame->range.caret.position,frame->range.caret.virtualSpace),SelectionPosition(frame->range.anchor.position,frame->range.anchor.virtualSpace));};
 const auto copy=[&](const SelectionRange&r){frame->range={{r.caret.Position(),r.caret.VirtualSpace()},{r.anchor.Position(),r.anchor.VirtualSpace()}};};
 try{switch(op){
 case 0:context.undo.emplace(editor.pdoc,a!=0);break;
 case 1:copy(a<0?editor.sel.RangeMain():editor.sel.Range(a));break;
 case 2:(a<0?editor.sel.RangeMain():editor.sel.Range(a))=native();break;
 case 3:*output=editor.sel.Count();break;
 case 4:*output=editor.pdoc->SciLineFromPosition(a);break;
 case 5:*output=editor.pdoc->LineStart(a);break;
 case 6:*output=editor.pdoc->LineEnd(a);break;
 case 7:editor.pdoc->DeleteChars(a,b);break;
 case 8:*output=editor.RangeContainsProtected(native());break;
 case 9:*output=editor.RealizeVirtualSpace(editor.sel.Range(a).caret).Position();break;
 case 10:editor.sel.Range(a).ClearVirtualSpace();break;
 case 11:editor.sel.DropAdditionalRanges();break;
 case 12:*output=editor.additionalSelectionTyping;break;
 case 13:editor.InvalidateWholeSelection();break;
 case 14:editor.sel.RemoveDuplicates();break;
 case 15:editor.MovedCaret(editor.sel.RangeMain().caret,SelectionPosition(Sci::invalidPosition),true,editor.caretPolicies);break;
 case 16:editor.SetLastXChosen();break;
 case 17:editor.MovePositionTo(SelectionPosition(a));break;
 case 18:context.buffers.reset();break;
 case 19:switch(b){case 0:*output=editor.pdoc->NextWordStart(a,-1);break;case 1:*output=editor.pdoc->NextWordStart(a,1);break;case 2:*output=editor.pdoc->NextWordEnd(a,1);break;case 3:*output=editor.pdoc->LineStartPosition(a);break;case 4:*output=editor.pdoc->LineEndPosition(a);break;}break;
 case 20:editor.sel.RangeMain()=SelectionRange(editor.pdoc->LineStart(a),editor.pdoc->LineStart(b));break;
 case 21:*output=editor.sel.MainCaret();break;
 case 22:context.buffers.emplace();context.buffers->first=editor.RangeText(a,b);break;
 case 23:context.buffers->second=editor.CaseMapString(context.buffers->first,static_cast<CaseMapping>(a));break;
 case 24:frame->first=reinterpret_cast<const unsigned char*>(context.buffers->first.data());frame->firstLength=context.buffers->first.size();frame->second=reinterpret_cast<const unsigned char*>(context.buffers->second.data());frame->secondLength=context.buffers->second.size();break;
 case 25:context.buffers->second=editor.RangeText(a,b);break;
 case 26:*output=editor.RangeContainsProtected(a,b);break;
 default:return false;
 }return true;}catch(...){context.failure=std::current_exception();return false;}
 };
 const auto insert=+[](void*opaque,ptrdiff_t position,const unsigned char*text,size_t length,ptrdiff_t*output)noexcept{auto&context=*static_cast<Context*>(opaque);try{*output=context.editor.pdoc->InsertString(position,std::string_view(reinterpret_cast<const char*>(text),length));return true;}catch(...){context.failure=std::current_exception();return false;}};
