	struct Context {Editor &editor;std::exception_ptr failure;Point point;SelectionPosition position;} context{*this,{},Point{},SelectionPosition{}};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		try {
			switch(operation) {
			case 0:*output=editor.MaxScrollPos();break;
			case 1:*output=editor.topLine;break;
			case 2:*output=editor.paintState==PaintState::notPainting?0:1;break;
			case 3:editor.willRedrawAll=a!=0;break;
			case 4:editor.SetTopLine(a);break;
			case 5:editor.StyleAreaBounded(editor.GetClientRectangle(),true);break;
			case 6:editor.ScrollText(a);break;
			case 7:editor.Redraw();break;
			case 8:editor.SetVerticalScrollPos();break;
			case 9:*output=editor.Wrapping();break;
			case 10:*output=editor.xOffset;break;
			case 11:editor.xOffset=static_cast<int>(a);break;
			case 12:editor.ContainerNeedsUpdate(Update::HScroll);break;
			case 13:editor.SetHorizontalScrollPos();break;
			case 14:editor.RedrawRect(editor.GetClientRectangle());break;
			case 15:*output=editor.sel.IsRectangular();break;
			case 16:*output=a?editor.sel.Rectangular().caret.Position():editor.sel.MainCaret();break;
			case 17:*output=editor.pdoc->SciLineFromPosition(a);break;
			case 18:*output=editor.pcs->DisplayFromDoc(a);break;
			case 19:*output=editor.LinesOnScreen();break;
			case 20:*output=editor.lastXChosen;break;
			case 21:*output=editor.caretPolicies.y.slop;break;
			case 22:*output=editor.vs.lineHeight;break;
			case 23:*output=editor.LinesToScroll();break;
			case 24:*output=editor.PositionFromLocation(Point::FromInts(static_cast<int>(a),static_cast<int>(b)));break;
			case 25:*output=editor.UserVirtualSpace();break;
			case 26:context.point=Point::FromInts(static_cast<int>(a),static_cast<int>(b));break;
			case 27:context.position=editor.SPositionFromLocation(context.point,false,false,a!=0);break;
			case 28:*output=static_cast<int>(editor.LocationFromPosition(a).y);break;
			case 29:editor.MovePositionTo(context.position,static_cast<Selection::SelTypes>(a));break;
			case 30:*output=b>0?editor.pdoc->ParaDown(a):editor.pdoc->ParaUp(a);break;
			case 31:editor.MovePositionTo(SelectionPosition(a),static_cast<Selection::SelTypes>(b));break;
			case 32:*output=editor.pdoc->Length();break;
			case 33:*output=editor.pcs->GetVisible(a);break;
			case 34:*output=editor.pdoc->LineEndPosition(a);break;
			case 35:*output=editor.StartEndDisplayLine(a,b!=0);break;
			case 36:*output=editor.MovePositionSoVisible(a,static_cast<int>(b)).Position();break;
			case 37:*output=editor.pdoc->LineStartPosition(a);break;
			case 38:*output=editor.pdoc->VCHomePosition(a);break;
			default:return false;
			}
			return true;
		} catch (...) {context.failure=std::current_exception();return false;}
	};
