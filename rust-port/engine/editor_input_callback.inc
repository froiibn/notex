	struct Context {Editor &editor;std::exception_ptr failure;std::optional<UndoGroup> undo;SelectionRange *external;std::string_view text,eol;} context{*this,{},std::nullopt,notexExternalRange,notexInputText,{}};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange *range,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		const auto native=[&](){return SelectionRange(SelectionPosition(range->caret.position,range->caret.virtualSpace),SelectionPosition(range->anchor.position,range->anchor.virtualSpace));};
		const auto copy=[&](const SelectionRange &value){*range={{value.caret.Position(),value.caret.VirtualSpace()},{value.anchor.Position(),value.anchor.VirtualSpace()}};};
		const auto get=[&](ptrdiff_t index)->SelectionRange&{return index==-1?*context.external:index==-2?editor.sel.RangeMain():editor.sel.Range(static_cast<size_t>(index));};
		try{
			switch(operation){
			case 0:*output=editor.additionalSelectionTyping;break;
			case 1:*output=editor.sel.Count();break;
			case 2:*output=editor.sel.IsRectangular();break;
			case 3:*output=editor.sel.Empty();break;
			case 4:*output=editor.inOverstrike;break;
			case 5:copy(get(a));break;
			case 6:get(a)=native();break;
			case 7:editor.FilterSelections();break;
			case 8:editor.InvalidateWholeSelection();break;
			case 9:editor.sel.DropAdditionalRanges();break;
			case 10:context.undo.emplace(editor.pdoc,a!=0);break;
			case 11:context.undo.reset();break;
			case 12:*output=editor.RangeContainsProtected(get(a));break;
			case 13:*output=editor.RangeContainsProtected(a,b);break;
			case 14:editor.ClearSelectionRange(get(a));break;
			case 15:{const auto p=editor.RealizeVirtualSpace(native().caret);range->caret={p.Position(),p.VirtualSpace()};break;}
			case 16:get(a).ClearVirtualSpace();break;
			case 17:*output=get(a).BackSpaceVirtual();break;
			case 18:*output=editor.pdoc->BackSpace(a,b!=0);break;
			case 19:editor.pdoc->DelChar(a);break;
			case 20:*output=editor.pdoc->IsPositionInLineEnd(a);break;
			case 21:editor.ClearSelection();break;
			case 22:editor.ThinRectangularRange();break;
			case 23:editor.sel.RemoveDuplicates();break;
			case 24:editor.ShowCaretAtCurrentPosition();break;
			case 25:editor.ContainerNeedsUpdate(Update::Selection);break;
			case 26:editor.ClaimSelection();break;
			case 27:*output=editor.sel.MainCaret();break;
			case 28:editor.SetHoverIndicatorPosition(a);break;
			case 29:*output=editor.pdoc->Length();break;
			case 30:editor.pdoc->DeleteChars(a,b);break;
			case 31:*output=editor.pdoc->IsReadOnly();break;
			case 32:editor.pcs->Clear();break;
			case 33:editor.pdoc->AnnotationClearAll();break;
			case 34:editor.pdoc->EOLAnnotationClearAll();break;
			case 35:editor.pdoc->MarginClearAll();break;
			case 36:editor.view.ClearAllTabstops();break;
			case 37:editor.sel.Clear();break;
			case 38:editor.SetTopLine(0);break;
			case 39:editor.SetVerticalScrollPos();break;
			case 40:editor.InvalidateStyleRedraw();break;
			case 41:editor.RefreshStyleData();break;
			case 42:{const auto p=editor.sel.Start();range->caret={p.Position(),p.VirtualSpace()};break;}
			case 43:*output=static_cast<int>(editor.multiPasteMode);break;
			case 44:*output=editor.pdoc->InsertString(a,b?context.eol:context.text);break;
			case 45:editor.SetEmptySelection(a);break;
			case 46:context.eol=editor.pdoc->EOLString();*output=context.eol.size();break;
			case 47:*output=static_cast<unsigned char>(context.eol[static_cast<size_t>(a)]);break;
			case 48:editor.NotifyChar(static_cast<char>(a),CharacterSource::DirectInput);break;
			case 49:*output=editor.recordingMacro;break;
			case 50:{const char text[2]={static_cast<char>(a),'\0'};editor.NotifyMacroRecord(Message::ReplaceSel,0,SPtrFromPtr(text));break;}
			case 51:editor.SetLastXChosen();break;
			case 52:editor.SetScrollBars();break;
			case 53:editor.EnsureCaretVisible();break;
			case 55:get(a).MinimizeVirtualSpace();break;
			default:return false;
			}return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
