	struct Context {Editor &editor;std::exception_ptr failure;std::optional<UndoGroup> undo;std::string_view value;std::string converted;} context{*this,{},std::nullopt,notexDropValue,{}};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,NotexNavigationRange *range,NotexEditorPointerPoint *point,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		const auto native=[&](){return SelectionRange(SelectionPosition(range->caret.position,range->caret.virtualSpace),SelectionPosition(range->anchor.position,range->anchor.virtualSpace));};
		const auto position=[&](SelectionPosition p){range->caret={p.Position(),p.VirtualSpace()};};
		const auto copy=[&](const SelectionRange &r){*range={{r.caret.Position(),r.caret.VirtualSpace()},{r.anchor.Position(),r.anchor.VirtualSpace()}};};
		try{
			switch(operation){
			case 0:*output=static_cast<int>(editor.inDragDrop);break;
			case 1:editor.dropWentOutside=a!=0;break;
			case 3:position(editor.SelectionStart());break;
			case 4:position(editor.SelectionEnd());break;
			case 5:context.undo.emplace(editor.pdoc);break;
			case 6:*output=static_cast<int>(editor.sel.selType);break;
			case 7:*output=editor.sel.Count();break;
			case 8:copy(editor.sel.Range(static_cast<size_t>(a)));break;
			case 9:editor.ClearSelection();break;
			case 10:context.converted=Document::TransformLineEnds(context.value,editor.pdoc->eolMode);break;
			case 11:editor.PasteRectangular(native().caret,context.converted);break;
			case 12:editor.SetEmptySelection(native().caret);break;
			case 13:*output=editor.sel.MainCaret();break;
			case 14:position(editor.MovePositionOutsideChar(native().caret,a));break;
			case 15:position(editor.RealizeVirtualSpace(native().caret));break;
			case 16:*output=editor.pdoc->InsertString(a,context.converted);break;
			case 17:editor.SetSelection(native().caret,native().anchor);break;
			case 18:position(editor.posDrag);break;
			case 19:editor.posDrop=native().caret;break;
			case 20:{const CaretPolicies policies={CaretPolicySlop(CaretPolicy::Slop|CaretPolicy::Strict|CaretPolicy::Even,50),CaretPolicySlop(CaretPolicy::Slop|CaretPolicy::Strict|CaretPolicy::Even,2)};editor.MovedCaret(native().caret,native().anchor,true,policies);break;}
			case 21:editor.caret.on=a!=0;break;
			case 22:editor.FineTickerCancel(TickReason::caret);break;
			case 23:*output=editor.caret.active;break;
			case 24:*output=editor.caret.period;break;
			case 25:editor.FineTickerStart(TickReason::caret,static_cast<int>(a),static_cast<int>(b));break;
			case 26:editor.InvalidateCaret();break;
			case 27:editor.posDrag=native().caret;break;
			case 28:*output=editor.tickerToleranceFraction;break;
			case 29:*output=editor.MovePositionOutsideChar(a,b);break;
			case 30:position(editor.SPositionFromLocation(Point(point->x,point->y),(a&1)!=0,(a&2)!=0));break;
			case 31:{const Point p=editor.LocationFromPosition(native().caret);*point={p.x,p.y};break;}
			case 32:*output=editor.dwellDelay;break;
			case 33:*output=TimeForever;break;
			case 34:editor.ticksToDwell=static_cast<int>(a);break;
			case 35:*output=editor.dwelling;break;
			case 36:editor.dwelling=a!=0;break;
			case 37:editor.NotifyDwelling(editor.ptMouseLast,editor.dwelling);break;
			case 38:editor.FineTickerCancel(TickReason::dwell);break;
			case 39:editor.ClearHotSpotRange();break;
			case 40:editor.SetHoverIndicatorPosition(a);break;
			case 41:*output=editor.HaveMouseCapture();break;
			case 42:editor.ptMouseLast=Point(point->x,point->y);break;
			case 43:editor.SetMouseCapture(a!=0);break;
			case 44:*output=editor.tickerInterval;break;
			case 45:editor.FineTickerStart(TickReason::scroll,static_cast<int>(a),static_cast<int>(b));break;
			case 46:editor.FineTickerCancel(TickReason::scroll);break;
			default:return false;
			}return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
