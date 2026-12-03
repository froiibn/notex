	struct Context {Editor &editor;bool lineEnd;std::exception_ptr failure;} context{const_cast<Editor &>(*this),notexCheckLineEnd,{}};
	const auto callback=+[](void *opaque,unsigned int operation,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &editor=context.editor;
		try{
			switch(operation){
			case 0:*output=editor.pdoc->Length();break;
			case 1:*output=editor.pdoc->IsLineEndPosition(a);break;
			case 2:*output=editor.pdoc->MovePositionOutsideChar(a,b,context.lineEnd);break;
			case 3:*output=editor.vs.ProtectionActive();break;
			case 4:*output=editor.vs.styles[editor.pdoc->StyleIndexAt(a)].IsProtected();break;
			case 5:*output=editor.pdoc->SciLineFromPosition(a);break;
			case 6:*output=editor.pcs->GetVisible(a);break;
			case 7:*output=editor.pcs->DisplayFromDoc(a);break;
			case 8:*output=editor.pcs->LinesDisplayed();break;
			case 9:*output=editor.pcs->DocFromDisplay(a);break;
			case 10:*output=editor.pdoc->LineStart(a);break;
			case 11:*output=editor.pdoc->LineEnd(a);break;
			case 12:*output=static_cast<int>(editor.PointMainCaret().x);break;
			case 13:*output=editor.xOffset;break;
			case 14:editor.lastXChosen=static_cast<int>(a);break;
			default:return false;
			}return true;
		}catch(...){context.failure=std::current_exception();return false;}
	};
