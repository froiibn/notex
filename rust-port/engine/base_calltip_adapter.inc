namespace {
struct NotexTipValue {double left,top,right,bottom;};
using NotexTipCallback=bool (*)(void *,unsigned int,int,NotexTipValue,NotexTipValue *) noexcept;
extern "C" void notex_base_calltip(void *,NotexTipCallback,double,double) noexcept;
}
void ScintillaBase::CallTipShow(Point point,const char *definition) {
	static_assert(StyleCallTip==38&&StyleDefault==32);
	std::optional<AutoSurface> surface;
	const Style *style=nullptr;
	std::exception_ptr error;
	auto native=[&](unsigned int op,int index,NotexTipValue input)->NotexTipValue{
		switch(op){
		case 0:ac.Cancel();break;
		case 1:return {static_cast<double>(ct.UseStyleCallTip()),0,0,0};
		case 2:style=&vs.styles[index];break;
		case 3:ct.SetForeBack(style->fore,style->back);break;
		case 4:return {static_cast<double>(wMargin.Created()),0,0,0};
		case 5:{const Point origin=GetVisibleOriginInMain();return {origin.x,origin.y,0,0};}
		case 6:surface.emplace(this);break;
		case 7:{const auto rectangle=ct.CallTipStart(sel.MainCaret(),Point(input.left,input.top),vs.lineHeight,definition,CodePage(),*surface,style->font);return {rectangle.left,rectangle.top,rectangle.right,rectangle.bottom};}
		case 8:{const auto rectangle=GetClientRectangle();return {rectangle.left,rectangle.top,rectangle.right,rectangle.bottom};}
		case 9:return {static_cast<double>(vs.lineHeight),0,0,0};
		case 10:CreateCallTipWindow(PRectangle(input.left,input.top,input.right,input.bottom));break;
		case 11:ct.wCallTip.SetPositionRelative(PRectangle(input.left,input.top,input.right,input.bottom),&wMain);break;
		case 12:ct.wCallTip.Show();break;
		case 13:ct.wCallTip.InvalidateAll();break;
		}return {};
	};
	struct Context{decltype(native) &callback;std::exception_ptr &error;}context{native,error};
	const auto callback=+[](void *opaque,unsigned int op,int index,NotexTipValue input,NotexTipValue *output) noexcept {
		auto &context=*static_cast<Context *>(opaque);
		try{*output=context.callback(op,index,input);return true;}catch(...){context.error=std::current_exception();return false;}
	};
	notex_base_calltip(&context,callback,point.x,point.y);
	if(error)std::rethrow_exception(error);
}
