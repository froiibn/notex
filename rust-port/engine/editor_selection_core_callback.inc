	struct Context {Editor &editor;std::exception_ptr failure;} context{*this,{}};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange *range,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		const auto native=[&](){return SelectionRange(SelectionPosition(range->caret.position,range->caret.virtualSpace),SelectionPosition(range->anchor.position,range->anchor.virtualSpace));};
		const auto copy=[&](const SelectionRange &value){*range={{value.caret.Position(),value.caret.VirtualSpace()},{value.anchor.Position(),value.anchor.VirtualSpace()}};};
		try{
			switch(operation){
			case 0:{const auto p=editor.ClampPositionIntoDocument(native().caret);range->caret={p.Position(),p.VirtualSpace()};break;}
			case 1:{const auto p=editor.ClampPositionIntoDocument(native().anchor);range->anchor={p.Position(),p.VirtualSpace()};break;}
			case 2:*output=editor.pdoc->SciLineFromPosition(a);break;
			case 3:*output=static_cast<int>(editor.sel.selType);break;
			case 4:copy(editor.LineSelectionRange(native().caret,native().anchor));break;
			case 5:*output=editor.sel.Count();break;
			case 6:copy(editor.sel.RangeMain());break;
			case 7:editor.InvalidateSelection(native(),a!=0);break;
			case 8:editor.sel.RangeMain()=native();break;
			case 9:editor.SetRectangularRange();break;
			case 10:editor.ClaimSelection();break;
			case 11:*output=editor.sel.MainCaret();break;
			case 12:editor.SetHoverIndicatorPosition(a);break;
			case 13:*output=editor.marginView.highlightDelimiter.NeedsDrawing(a);break;
			case 14:editor.RedrawSelMargin();break;
			case 15:editor.QueueIdleWork(WorkItems::updateUI);break;
			case 16:*output=editor.sel.IsRectangular();break;
			case 17:copy(editor.sel.Rectangular());break;
			case 18:editor.sel.Rectangular()=native();break;
			case 19:editor.sel.Clear();break;
			case 20:editor.ContainerNeedsUpdate(Update::Selection);break;
			case 21:editor.InvalidateRange(a,b);break;
			case 22:copy(editor.sel.Range(static_cast<size_t>(a)));break;
			case 23:*output=editor.sel.Empty();break;
			case 24:{const auto p=editor.sel.Last();range->caret={p.Position(),p.VirtualSpace()};break;}
			case 25:{const auto p=editor.MovePositionOutsideChar(native().caret,a);range->caret={p.Position(),p.VirtualSpace()};break;}
			case 26:*output=editor.multipleSelection;break;
			case 27:editor.sel.DropAdditionalRanges();break;
			case 28:editor.sel.selType=static_cast<Selection::SelTypes>(a);break;
			case 29:*output=editor.sel.MoveExtends();break;
			case 30:editor.SetSelection(native().caret);break;
			case 31:editor.SetEmptySelection(native().caret);break;
			case 32:editor.MovedCaret(native().caret,native().anchor,a!=0,editor.caretPolicies);break;
			default:return false;
			}return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
