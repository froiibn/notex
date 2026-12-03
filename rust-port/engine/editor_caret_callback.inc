	struct Context {Editor &editor;std::exception_ptr failure;} context{*this,{}};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange *range,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		const auto copy=[&](const SelectionRange &native){*range={{native.caret.Position(),native.caret.VirtualSpace()},{native.anchor.Position(),native.anchor.VirtualSpace()}};};
		const auto native=[&](){return SelectionRange(SelectionPosition(range->caret.position,range->caret.virtualSpace),SelectionPosition(range->anchor.position,range->anchor.virtualSpace));};
		try {
			switch(operation){
			case 0:*output=static_cast<int>(editor.sel.selType);break;
			case 1:*output=editor.sel.MoveExtends();break;
			case 2:*output=editor.multipleSelection;break;
			case 3:*output=editor.sel.IsRectangular();break;
			case 4:copy(editor.sel.RangeMain());break;
			case 5:editor.sel.SetSelection(native());break;
			case 6:editor.InvalidateWholeSelection();break;
			case 7:editor.sel.DropAdditionalRanges();break;
			case 8:copy(editor.sel.Rectangular());break;
			case 9:*output=static_cast<int>(editor.virtualSpaceOptions);break;
			case 10:*output=editor.pdoc->IsLineEndPosition(a);break;
			case 11:*output=editor.pdoc->IsLineStartPosition(a);break;
			case 12:*output=editor.sel.MainCaret();break;
			case 13:*output=editor.pdoc->LineStartPosition(a);break;
			case 14:*output=editor.pdoc->VCHomePosition(a);break;
			case 15:*output=editor.pdoc->LineEndPosition(a);break;
			case 16:{const auto moved=editor.MovePositionSoVisible(native().caret,static_cast<int>(a));range->caret={moved.Position(),moved.VirtualSpace()};break;}
			case 17:editor.sel.selType=static_cast<Selection::SelTypes>(a);break;
			case 18:editor.sel.Rectangular()=native();break;
			case 19:editor.SetRectangularRange();break;
			case 20:{const auto limits=editor.sel.Limits();range->caret={limits.end.Position(),limits.end.VirtualSpace()};range->anchor={limits.start.Position(),limits.start.VirtualSpace()};break;}
			case 21:*output=editor.additionalSelectionTyping;break;
			case 22:*output=editor.sel.Count();break;
			case 23:copy(editor.SelectionMove(static_cast<Message>(a),static_cast<size_t>(b)));break;
			case 24:editor.sel.Range(static_cast<size_t>(a))=native();break;
			case 25:editor.sel.RemoveDuplicates();break;
			case 26:editor.MovedCaret(native().caret,native().anchor,true,editor.caretPolicies);break;
			case 27:editor.SetLastXChosen();break;
			case 28:{const auto moved=editor.PositionUpOrDown(native().caret,static_cast<int>(a),static_cast<int>(b));range->caret={moved.Position(),moved.VirtualSpace()};break;}
			case 29:*output=editor.lastXChosen;break;
			case 30:*output=editor.sel.Main();break;
			case 31:editor.SetSelection(native().caret,native().anchor);break;
			case 32:copy(editor.sel.Range(static_cast<size_t>(a)));break;
			default:return false;
			}
			return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
