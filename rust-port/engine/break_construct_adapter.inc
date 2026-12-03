namespace {
using NotexBreakConstructCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
extern "C" void notex_break_construct(void *,NotexBreakConstructCallback,ptrdiff_t,double,unsigned int) noexcept;
extern "C" double notex_layout_x_in_line(const void *,double (*)(const void *,ptrdiff_t)noexcept,ptrdiff_t,int) noexcept;
}
BreakFinder::BreakFinder(const LineLayout *layout,const Selection *selection,ForwardRange range,Sci::Position lineStart,XYPOSITION xStart,BreakFor breakFor,const Document *document,const SpecialRepresentations *representations,const ViewStyle *view):
	ll(layout),lineRange(range),nextBreak(static_cast<int>(range.First())),saeCurrentPos(0),saeNext(0),subBreak(-1),pdoc(document),encodingFamily(document->CodePageFamily()),preprs(representations){
	static_assert(static_cast<int>(BreakFor::Selection)==1&&static_cast<int>(BreakFor::Foreground)==2&&static_cast<int>(CaretStyle::Curses)==0x20);
	std::optional<SelectionSegment> lineSegment,portion;
	const std::vector<const IDecoration*> *decorations=nullptr;
	const IDecoration *decoration=nullptr;
	std::exception_ptr error;
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t second)->ptrdiff_t{
		switch(op){
		case 0:return nextBreak;case 1:nextBreak=static_cast<int>(first);break;
		case 2:return lineRange.First();case 3:return lineRange.Last();
		case 4:return ll->FindBefore(xStart,Range(lineRange));
		case 5:return ll->styles[first];case 6:return selection->Count();
		case 8:lineSegment.emplace(first,second);break;
		case 9:portion=selection->Range(first).Intersect(*lineSegment);break;
		case 10:return portion->Empty();case 11:return portion->start.Position();case 12:return portion->end.Position();
		case 13:Insert(first);break;
		case 14:return static_cast<int>(view->caret.style);case 15:return selection->RangeMain().Empty();
		case 16:return selection->RangeMain().caret.Position();case 17:return selection->RangeMain().anchor.Position();
		case 18:return pdoc->MovePositionOutsideChar(first,static_cast<int>(second));
		case 19:return view->DrawCaretInsideSelection(false,false);case 20:return view->indicatorsSetFore;
		case 21:decorations=&pdoc->decorations->View();return decorations->size();
		case 22:decoration=(*decorations)[first];break;
		case 23:return view->indicators[decoration->Indicator()].OverridesTextFore();
		case 24:return decoration->EndRun(first);case 25:return ll->edgeColumn;
		case 26:return selAndEdge.size();case 27:return selAndEdge[0];case 28:saeNext=static_cast<int>(first);break;
		}return 0;
	};
	struct Context{decltype(native)&callback;std::exception_ptr &error;}context{native,error};
	const auto callback=+[](void *opaque,unsigned int op,ptrdiff_t first,ptrdiff_t second,ptrdiff_t *result)noexcept{
		auto &context=*static_cast<Context *>(opaque);try{*result=context.callback(op,first,second);return true;}catch(...){context.error=std::current_exception();return false;}
	};
	notex_break_construct(&context,callback,lineStart,xStart,static_cast<unsigned int>(breakFor));
	if(error)std::rethrow_exception(error);
}
XYPOSITION LineLayout::XInLine(Sci::Position index)const noexcept{
	const auto reader=+[](const void *opaque,ptrdiff_t position)noexcept{return static_cast<const LineLayout *>(opaque)->GetPosition(position);};
	return notex_layout_x_in_line(this,reader,index,numCharsInLine);
}
