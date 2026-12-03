namespace {
using NotexLineLayoutCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
using NotexLineLayoutFloatCallback=bool (*)(void *,unsigned int,ptrdiff_t,double,double *) noexcept;
extern "C" {
void notex_line_layout_control(void *,NotexLineLayoutCallback,unsigned int,ptrdiff_t,ptrdiff_t) noexcept;
void notex_line_layout_positions(void *,NotexLineLayoutFloatCallback) noexcept;
int notex_line_layout_query(const int *,int,int,int,int,int,unsigned int) noexcept;
size_t notex_screen_representation_count(const double *,size_t) noexcept;
double notex_screen_tab_after(double,double,double) noexcept;
bool notex_significant_line(ptrdiff_t,ptrdiff_t,ptrdiff_t,ptrdiff_t,int) noexcept;
bool notex_line_layout_can_hold(ptrdiff_t,ptrdiff_t,int,int) noexcept;
}
template<class Function>
void RunNotexLineLayout(Function &function,unsigned int kind,ptrdiff_t first=0,ptrdiff_t second=0) {
	struct Context {Function &function;std::exception_ptr error;}context{function,{}};
	const auto callback=+[](void *opaque,unsigned int op,ptrdiff_t first,ptrdiff_t second,ptrdiff_t *result) noexcept {
		auto &context=*static_cast<Context *>(opaque);
		try{*result=context.function(op,first,second);return true;}catch(...){context.error=std::current_exception();return false;}
	};
	notex_line_layout_control(&context,callback,kind,first,second);
	if(context.error)std::rethrow_exception(context.error);
}
}
void LineLayout::Resize(int requested) {
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t{
		switch(op){
		case 0:return maxLineLength;
		case 1:chars=std::make_unique<char[]>(first);break;
		case 2:styles=std::make_unique<unsigned char[]>(first);break;
		case 3:SetSize(first);break;
		case 4:lineStarts.reset();break;
		case 5:bidiData.reset();break;
		case 6:lenLineStarts=static_cast<int>(first);break;
		case 7:maxLineLength=static_cast<int>(first);break;
		}return 0;
	};RunNotexLineLayout(native,0,requested);
}
void LineLayout::ReSet(Sci::Line number,Sci::Position length) {
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t{
		switch(op){case 8:lineNumber=first;break;case 9:Resize(static_cast<int>(first));break;case 10:lines=static_cast<int>(first);break;case 11:Invalidate(static_cast<ValidLevel>(first));break;}return 0;
	};RunNotexLineLayout(native,1,number,length);
}
void LineLayout::EnsureBidiData() {
	auto native=[&](unsigned int op,ptrdiff_t,ptrdiff_t)->ptrdiff_t{
		switch(op){case 12:return !!bidiData;case 13:bidiData=std::make_unique<BidiData>();break;case 14:bidiData->Resize(maxLineLength);break;}return 0;
	};RunNotexLineLayout(native,2);
}
void LineLayout::AddLineStart(Sci::Position start) {
	std::unique_ptr<int[]> allocated;
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t{
		switch(op){
		case 10:lines=static_cast<int>(first);break;
		case 15:return lines;
		case 16:return lenLineStarts;
		case 17:allocated=std::make_unique<int[]>(first);break;
		case 18:std::copy(lineStarts.get(),lineStarts.get()+lenLineStarts,allocated.get());break;
		case 19:lineStarts=std::move(allocated);break;
		case 20:lenLineStarts=static_cast<int>(first);break;
		case 21:lineStarts[lines]=static_cast<int>(first);break;
		}return 0;
	};RunNotexLineLayout(native,3,start);
}
void LineLayout::Invalidate(ValidLevel level) noexcept {
	validity=static_cast<ValidLevel>(notex_line_layout_query(nullptr,0,0,0,static_cast<int>(validity),static_cast<int>(level),6));
}
bool LineLayout::CanHold(Sci::Line number,int length) const noexcept {
	return notex_line_layout_can_hold(lineNumber,number,length,maxLineLength);
}
int LineLayout::LineStart(int line) const noexcept {return notex_line_layout_query(lineStarts.get(),lines,numCharsInLine,numCharsBeforeEOL,line,0,0);}
int LineLayout::LineLength(int line) const noexcept {return notex_line_layout_query(lineStarts.get(),lines,numCharsInLine,numCharsBeforeEOL,line,0,1);}
int LineLayout::LineLastVisible(int line,Scope scope) const noexcept {return notex_line_layout_query(lineStarts.get(),lines,numCharsInLine,numCharsBeforeEOL,line,0,scope==Scope::visibleOnly?2:3);}
Range LineLayout::SubLineRange(int line,Scope scope) const noexcept {return Range(LineStart(line),LineLastVisible(line,scope));}
bool LineLayout::InLine(int offset,int line) const noexcept {return notex_line_layout_query(lineStarts.get(),lines,numCharsInLine,numCharsBeforeEOL,line,offset,4)!=0;}
int LineLayout::EndLineStyle() const noexcept {return styles[notex_line_layout_query(nullptr,0,0,numCharsBeforeEOL,0,0,5)];}
void LineLayout::CalculatePositions(Sci::Line line,const TabStopProvider &provider,const ViewStyle &view) noexcept {
	static_assert(static_cast<int>(TabDrawMode::ControlChar)==2);
	struct Context {LineLayout *layout;Sci::Line line;const TabStopProvider &provider;const ViewStyle &view;std::exception_ptr error;}context{this,line,provider,view,{}};
	const auto callback=+[](void *opaque,unsigned int op,ptrdiff_t index,double number,double *result) noexcept {
		auto &context=*static_cast<Context *>(opaque);auto &layout=*context.layout;auto &view=context.view;
		try {
			switch(op){
			case 0:*result=layout.numCharsInLine;return true;
			case 1:*result=layout.GetValue(index);return true;
			case 2:*result=static_cast<unsigned char>(layout.chars[index]);return true;
			case 3:*result=static_cast<int>(view.tabDrawMode);return true;
			case 5:*result=context.provider.NextTabstopPos(context.line,number,view.tabWidth);return true;
			case 6:layout.SetWidthMean(number);break;
			case 7:layout.SetPosition(static_cast<int>(index),number);break;
			case 8:*result=layout.numCharsBeforeEOL;return true;
			case 11:*result=view.styles[layout.styles[index]].italic;return true;
			case 12:*result=view.lastSegItalicsOffset;return true;
			}*result=0;return true;
		}catch(...){context.error=std::current_exception();return false;}
	};
	notex_line_layout_positions(&context,callback);
	if(context.error)std::rethrow_exception(context.error);
}
size_t ScreenLine::RepresentationCount() const {return notex_screen_representation_count(&ll->bidiData->widthReprs[start],len);}
XYPOSITION ScreenLine::TabPositionAfter(XYPOSITION x) const {return notex_screen_tab_after(x,TabWidthMinimumPixels(),TabWidth());}
bool SignificantLines::LineMayCache(Sci::Line line) const noexcept {return notex_significant_line(line,lineCaret,lineTop,linesOnScreen,static_cast<int>(level));}
