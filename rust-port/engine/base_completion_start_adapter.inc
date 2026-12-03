namespace {
struct NotexCompletionStartValue {ptrdiff_t integer;double left,top,right,bottom;};
using NotexCompletionStartCallback=bool (*)(void *,unsigned int,NotexCompletionStartValue,NotexCompletionStartValue *) noexcept;
extern "C" void notex_base_completion_start(void *,NotexCompletionStartCallback,ptrdiff_t,const char *) noexcept;
}
void ScintillaBase::AutoCompleteStart(Sci::Position entered,const char *list){
	static_assert(StyleDefault==32);
	std::optional<ListOptions> options;
	std::string_view choice;
	std::optional<std::string> selected;
	std::exception_ptr error;
	auto native=[&](unsigned int op,NotexCompletionStartValue input)->NotexCompletionStartValue{
		switch(op){
		case 0:ct.CallTipCancel();break;
		case 1:return {ac.chooseSingle,0,0,0,0};
		case 2:return {listType,0,0,0,0};
		case 3:return {ac.GetSeparator(),0,0,0,0};
		case 4:return {ac.GetTypesep(),0,0,0,0};
		case 5:choice=std::string_view(list).substr(0,input.integer);break;
		case 6:return {ac.ignoreCase,0,0,0,0};
		case 7:AutoCompleteInsert(sel.MainCaret()-entered,entered,choice);break;
		case 8:AutoCompleteInsert(sel.MainCaret(),0,choice.substr(entered));break;
		case 9:return {sel.MainCaret(),0,0,0,0};
		case 10:selected.emplace(choice);break;
		case 11:AutoCompleteNotifyCompleted('\0',CompletionMethods::SingleChoice,input.integer,selected->c_str());break;
		case 12:ac.Cancel();break;
		case 13:options.emplace(ListOptions{vs.ElementColour(Element::List),vs.ElementColour(Element::ListBack),vs.ElementColour(Element::ListSelected),vs.ElementColour(Element::ListSelectedBack),ac.options,ac.imageScale});break;
		case 14:return {vs.autocStyle,0,0,0,0};
		case 15:{AutoSurface surface(this);return {std::lround(surface->Height(vs.styles[vs.autocStyle].font.get())),0,0,0,0};}
		case 16:return {vs.lineHeight,0,0,0,0};
		case 17:ac.Start(wMain,idAutoComplete,sel.MainCaret(),PointMainCaret(),entered,static_cast<int>(input.integer),IsUnicodeMode(),technology,*options);break;
		case 18:{const auto rectangle=GetClientRectangle();return {0,rectangle.left,rectangle.top,rectangle.right,rectangle.bottom};}
		case 19:{const auto point=LocationFromPosition(sel.MainCaret()-entered);return {0,point.x,point.y,0,0};}
		case 20:{const auto rectangle=wMain.GetMonitorRect(Point(input.left,input.top));return {0,rectangle.left,rectangle.top,rectangle.right,rectangle.bottom};}
		case 21:return {ac.widthLBDefault,0,static_cast<double>(ac.heightLBDefault),0,0};
		case 22:return {xOffset,0,0,0,0};
		case 23:HorizontalScrollTo(static_cast<int>(input.integer));break;
		case 24:Redraw();break;
		case 25:{const auto point=PointMainCaret();return {0,point.x,point.y,0,0};}
		case 26:return {wMargin.Created(),0,0,0,0};
		case 27:{const auto point=GetVisibleOriginInMain();return {0,point.x,point.y,0,0};}
		case 28:return {0,static_cast<double>(ac.lb->CaretFromEdge()),0,0,0};
		case 29:ac.lb->SetPositionRelative(PRectangle(input.left,input.top,input.right,input.bottom),&wMain);break;
		case 30:ac.lb->SetFont(vs.styles[vs.autocStyle].font.get());break;
		case 31:return {0,vs.styles[vs.autocStyle].aveCharWidth,0,0,0};
		case 32:ac.lb->SetAverageCharWidth(static_cast<int>(input.integer));break;
		case 33:ac.lb->SetDelegate(this);break;
		case 34:ac.SetList(reinterpret_cast<const char *>(input.integer));break;
		case 35:{const auto rectangle=ac.lb->GetDesiredRect();return {0,rectangle.left,rectangle.top,rectangle.right,rectangle.bottom};}
		case 36:return {maxListWidth,0,0,0,0};
		case 37:ac.Show(true);break;
		case 38:AutoCompleteMoveToCurrentWord();break;
		}return {};
	};
	struct Context{decltype(native) &callback;std::exception_ptr &error;}context{native,error};
	const auto callback=+[](void *opaque,unsigned int op,NotexCompletionStartValue input,NotexCompletionStartValue *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);try{*output=context.callback(op,input);return true;}catch(...){context.error=std::current_exception();return false;}
	};
	notex_base_completion_start(&context,callback,entered,list);
	if(error)std::rethrow_exception(error);
}
