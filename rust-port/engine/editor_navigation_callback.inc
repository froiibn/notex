	struct Context {Editor &editor;std::exception_ptr failure;} context{*this,{}};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange *range,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		try {
			switch(operation) {
			case 0:*output=static_cast<int>(editor.virtualSpaceOptions);break;
			case 1:*output=editor.pdoc->IsLineStartPosition(a);break;
			case 2:*output=editor.pdoc->IsLineEndPosition(a);break;
			case 3:*output=editor.pdoc->NextWordStart(a,static_cast<int>(b));break;
			case 4:*output=editor.pdoc->NextWordEnd(a,static_cast<int>(b));break;
			case 5:*output=editor.pdoc->WordPartLeft(a);break;
			case 6:*output=editor.pdoc->WordPartRight(a);break;
			case 7:*output=editor.pdoc->LineStartPosition(a);break;
			case 8:*output=editor.StartEndDisplayLine(a,b!=0);break;
			case 9:*output=editor.HomeWrapPosition(a);break;
			case 10:*output=editor.pdoc->VCHomePosition(a);break;
			case 11:*output=editor.VCHomeDisplayPosition(a);break;
			case 12:*output=editor.VCHomeWrapPosition(a);break;
			case 13:*output=editor.pdoc->LineEndPosition(a);break;
			case 14:*output=editor.LineEndWrapPosition(a);break;
			case 15:{const auto &native=editor.sel.Range(static_cast<size_t>(a));*range={{native.caret.Position(),native.caret.VirtualSpace()},{native.anchor.Position(),native.anchor.VirtualSpace()}};break;}
			case 16:{const auto moved=editor.MovePositionSoVisible(SelectionPosition(range->caret.position,range->caret.virtualSpace),static_cast<int>(a));range->caret={moved.Position(),moved.VirtualSpace()};break;}
			case 17:editor.sel.TrimOtherSelections(static_cast<size_t>(a),SelectionRange(SelectionPosition(range->caret.position,range->caret.virtualSpace),SelectionPosition(range->anchor.position,range->anchor.virtualSpace)));break;
			default:return false;
			}
			return true;
		} catch (...) {context.failure=std::current_exception();return false;}
	};
