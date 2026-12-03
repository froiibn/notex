	struct Context {Editor &editor;std::exception_ptr failure;std::optional<UndoGroup> undo;std::optional<AutoSurface> surface;std::string_view text;} context{*this,{},std::nullopt,std::nullopt,sv};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange *range,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		const auto native=[&](){return SelectionRange(SelectionPosition(range->caret.position,range->caret.virtualSpace),SelectionPosition(range->anchor.position,range->anchor.virtualSpace));};
		const auto copy=[&](const SelectionRange &value){*range={{value.caret.Position(),value.caret.VirtualSpace()},{value.anchor.Position(),value.anchor.VirtualSpace()}};};
		const auto selection=[&]()->SelectionRange&{return *reinterpret_cast<SelectionRange *>(a);};
		try{
			switch(operation){
			case 0:editor.FilterSelections();break;
			case 1:*output=editor.sel.Count();break;
			case 2:*output=editor.sel.Empty();break;
			case 3:*output=editor.inOverstrike;break;
			case 4:context.undo.emplace(editor.pdoc,a!=0);break;
			case 5:context.undo.reset();break;
			case 6:*output=reinterpret_cast<ptrdiff_t>(&editor.sel.Range(static_cast<size_t>(a)));break;
			case 7:copy(selection());break;
			case 8:selection()=native();break;
			case 9:*output=editor.RangeContainsProtected(selection());break;
			case 10:editor.ClearSelectionRange(selection());break;
			case 11:*output=editor.pdoc->Length();break;
			case 12:*output=editor.pdoc->IsPositionInLineEnd(a);break;
			case 13:editor.pdoc->DelChar(a);break;
			case 14:selection().ClearVirtualSpace();break;
			case 15:{const auto p=editor.RealizeVirtualSpace(native().caret);range->caret={p.Position(),p.VirtualSpace()};break;}
			case 16:*output=editor.pdoc->InsertString(a,context.text);break;
			case 17:*output=editor.Wrapping();break;
			case 18:context.surface.emplace(&editor);break;
			case 19:*output=static_cast<Surface *>(*context.surface)!=nullptr;break;
			case 20:*output=editor.pdoc->SciLineFromPosition(a);break;
			case 21:*output=editor.WrapOneLine(*context.surface,a);break;
			case 22:context.surface.reset();break;
			case 23:editor.ThinRectangularRange();break;
			case 24:editor.SetScrollBars();break;
			case 25:editor.SetVerticalScrollPos();break;
			case 26:editor.Redraw();break;
			case 27:editor.EnsureCaretVisible();break;
			case 28:editor.ShowCaretAtCurrentPosition();break;
			case 29:*output=static_cast<int>(editor.caretSticky);break;
			case 30:editor.SetLastXChosen();break;
			case 31:*output=editor.pdoc->dbcsCodePage;break;
			case 32:editor.NotifyChar(static_cast<int>(a),static_cast<CharacterSource>(b));break;
			case 33:*output=editor.recordingMacro;break;
			default:return false;
			}return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
	const auto macro=+[](void *opaque,const unsigned char *text,size_t) noexcept {
		auto &context=*static_cast<Context *>(opaque);try{context.editor.NotifyMacroRecord(Message::ReplaceSel,0,SPtrFromPtr(text));return true;}catch(...){context.failure=std::current_exception();return false;}
	};
