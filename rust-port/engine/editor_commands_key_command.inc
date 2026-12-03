	struct Context {Editor &editor;std::exception_ptr failure;} context{*this,{}};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		try {
			switch(operation) {
			case 0:editor.CursorUpOrDown(static_cast<int>(a),static_cast<Selection::SelTypes>(b));break;
			case 1:editor.ParaUpOrDown(static_cast<int>(a),static_cast<Selection::SelTypes>(b));break;
			case 3:editor.MoveCaretInsideView(a!=0);break;
			case 4:*output=editor.HorizontalMove(static_cast<Message>(a));break;
			case 5:editor.MovePositionTo(a,static_cast<Selection::SelTypes>(b));break;
			case 6:editor.SetLastXChosen();break;
			case 7:*output=editor.pdoc->Length();break;
			case 8:editor.PageMove(static_cast<int>(a),static_cast<Selection::SelTypes>(b&3),(b&4)!=0);break;
			case 9:editor.inOverstrike=a!=0;break;
			case 10:*output=editor.inOverstrike;break;
			case 11:editor.ContainerNeedsUpdate(Update::Selection);break;
			case 12:editor.ShowCaretAtCurrentPosition();break;
			case 13:editor.SetIdle(a!=0);break;
			case 14:editor.CancelModes();break;
			case 15:*output=editor.sel.Count();break;
			case 16:*output=editor.sel.IsRectangular();break;
			case 17:editor.InvalidateWholeSelection();break;
			case 18:editor.sel.DropAdditionalRanges();break;
			case 19:editor.DelCharBack(a!=0);break;
			case 20:*output=static_cast<int>(editor.caretSticky);break;
			case 21:editor.EnsureCaretVisible();break;
			case 22:editor.Indent(a!=0,b!=0);break;
			case 23:editor.NewLine();break;
			case 24:editor.AddChar(static_cast<char>(a));break;
			case 25:*output=editor.vs.zoomLevel;break;
			case 26:editor.vs.zoomLevel=static_cast<int>(a);break;
			case 27:editor.InvalidateStyleRedraw();break;
			case 28:editor.NotifyZoom();break;
			case 29:*output=editor.DelWordOrLine(static_cast<Message>(a));break;
			case 30:*output=a?editor.SelectionEnd().Position():editor.SelectionStart().Position();break;
			case 31:*output=editor.pdoc->SciLineFromPosition(a);break;
			case 32:*output=editor.pdoc->LineStart(a);break;
			case 33:editor.CopyRangeToClipboard(a,b);break;
			case 34:editor.SetSelection(a,b);break;
			case 35:editor.Cut();break;
			case 36:editor.LineDelete();break;
			case 37:editor.LineTranspose();break;
			case 38:editor.LineReverse();break;
			case 39:editor.Duplicate(a!=0);break;
			case 40:editor.ChangeCaseOfSelection(static_cast<CaseMapping>(a));break;
			case 41:*output=editor.MaxScrollPos();break;
			case 42:editor.ScrollTo(a);break;
			case 43:*output=editor.topLine;break;
			default:return false;
			}
			return true;
		} catch (...) {context.failure=std::current_exception();return false;}
	};
	const int result=notex_editor_key_command(&context,static_cast<int>(iMessage),callback);
	if(context.failure)std::rethrow_exception(context.failure);
	return result;
