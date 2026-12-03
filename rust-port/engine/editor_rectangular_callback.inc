	struct Context {Editor &editor;std::exception_ptr failure;std::optional<AutoSurface> surface;} context{*this,{},std::nullopt};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange *range,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		const auto native=[&](){return SelectionRange(SelectionPosition(range->caret.position,range->caret.virtualSpace),SelectionPosition(range->anchor.position,range->anchor.virtualSpace));};
		const auto copy=[&](const SelectionRange &value){*range={{value.caret.Position(),value.caret.VirtualSpace()},{value.anchor.Position(),value.anchor.VirtualSpace()}};};
		try{
			switch(operation){
			case 0:*output=editor.sel.IsRectangular();break;
			case 1:copy(editor.sel.Rectangular());break;
			case 2:*output=editor.XFromPosition(native().caret);break;
			case 3:*output=static_cast<int>(editor.sel.selType);break;
			case 4:*output=editor.pdoc->SciLineFromPosition(a);break;
			case 5:context.surface.emplace(&editor);break;
			case 6:copy(SelectionRange(editor.view.SPositionFromLineX(*context.surface,editor,a,static_cast<int>(b),editor.vs),editor.view.SPositionFromLineX(*context.surface,editor,a,static_cast<int>(range->anchor.position),editor.vs)));break;
			case 7:*output=static_cast<int>(editor.virtualSpaceOptions);break;
			case 8:editor.sel.SetSelection(native());break;
			case 9:editor.sel.AddSelectionWithoutTrim(native());break;
			case 10:editor.sel.selType=Selection::SelTypes::thin;break;
			case 11:editor.sel.Rectangular()=native();break;
			case 12:editor.SetRectangularRange();break;
			case 13:*output=editor.sel.Count();break;
			case 14:copy(editor.sel.Range(static_cast<size_t>(a)));break;
			default:return false;
			}return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
