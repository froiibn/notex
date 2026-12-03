	struct Context {Editor &editor;std::exception_ptr failure;std::optional<UndoGroup> undo;} context{*this,{},std::nullopt};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange *range,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		const auto native=[&](){return SelectionRange(SelectionPosition(range->caret.position,range->caret.virtualSpace),SelectionPosition(range->anchor.position,range->anchor.virtualSpace));};
		const auto copy=[&](const SelectionRange &value){*range={{value.caret.Position(),value.caret.VirtualSpace()},{value.anchor.Position(),value.anchor.VirtualSpace()}};};
		try{
			switch(operation){
			case 0:context.undo.emplace(editor.pdoc);break;
			case 1:*output=static_cast<int>(editor.sel.selType);break;
			case 2:*output=editor.sel.IsRectangular();break;
			case 3:editor.sel.selType=static_cast<Selection::SelTypes>(a);break;
			case 4:*output=editor.sel.Count();break;
			case 5:copy(editor.sel.Range(static_cast<size_t>(a)));break;
			case 6:*output=editor.pdoc->SciLineFromPosition(a);break;
			case 7:*output=editor.pdoc->IndentSize();break;
			case 8:editor.pdoc->DeleteChars(a,b);break;
			case 9:*output=editor.pdoc->GetLineIndentation(a);break;
			case 10:*output=editor.pdoc->GetColumn(a);break;
			case 11:*output=editor.pdoc->tabIndents;break;
			case 12:*output=editor.pdoc->SetLineIndentation(a,static_cast<int>(b));break;
			case 13:*output=editor.pdoc->useTabs;break;
			case 14:*output=editor.pdoc->tabInChars;break;
			case 15:editor.sel.Range(static_cast<size_t>(a))=native();break;
			case 16:*output=editor.pdoc->LineStart(a);break;
			case 17:editor.pdoc->Indent(a!=0,b,range->anchor.position);break;
			case 18:editor.ThinRectangularRange();break;
			case 19:editor.ContainerNeedsUpdate(Update::Selection);break;
			case 20:copy(SelectionRange(editor.pdoc->LineStart(a),editor.pdoc->LineStart(b)));break;
			default:return false;
			}return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
	const auto insert=+[](void *opaque,ptrdiff_t position,const unsigned char *text,size_t length,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);try{*output=context.editor.pdoc->InsertString(position,std::string_view(reinterpret_cast<const char *>(text),length));return true;}catch(...){context.failure=std::current_exception();return false;}
	};
