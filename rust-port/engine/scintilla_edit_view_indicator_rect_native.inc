struct NotexIndicatorRectValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexIndicatorRectRequest{ptrdiff_t start=0,end=0,second=0;int x=0,subline=0,indicator=0,state=0,value=0,minimum=0;unsigned int flags=0,pad=0;PRectangle rect{};};
static_assert(sizeof(NotexIndicatorRectValue)==64&&sizeof(NotexIndicatorRectRequest)==88);
extern "C"{using NotexIndicatorRectCall=bool(*)(void *,unsigned int,size_t,NotexIndicatorRectValue *)noexcept;bool notex_edit_view_indicator_rect(void *,NotexIndicatorRectCall,const NotexIndicatorRectRequest *)noexcept;}
namespace{
void DrawIndicator(int,Sci::Position,Sci::Position,Surface *,const ViewStyle &,const LineLayout *,int,PRectangle,Sci::Position,int,Indicator::State,int,bool,int);
struct IndicatorRectContext{Surface *surface;const ViewStyle *view;const LineLayout *line;const NotexIndicatorRectRequest *request;std::vector<PRectangle>rectangles;std::optional<ScreenLine>screen;std::unique_ptr<IScreenLineLayout>layout;std::optional<std::vector<Interval>>intervals;std::exception_ptr error;};
bool IndicatorRectCall(void *opaque,unsigned int operation,size_t index,NotexIndicatorRectValue *value)noexcept{auto &c=*static_cast<IndicatorRectContext *>(opaque);const auto&r=*c.request;try{switch(operation){
 case 0:value->integer=c.line->LineStart(r.subline);break;
 case 1:value->real=c.line->GetPosition(value->integer);break;
 case 2:value->real=c.line->XInLine(value->integer);break;
 case 3:value->real=c.view->maxAscent;break;
 case 4:value->real=c.view->maxDescent;break;
 case 5:c.screen.emplace(c.line,r.subline,*c.view,r.rect.right-r.x,r.minimum);break;
 case 6:value->integer=ForwardRange(c.line->SubLineRange(r.subline,LineLayout::Scope::visibleOnly)).First();break;
 case 7:c.layout=c.surface->Layout(&*c.screen);break;
 case 8:c.intervals=c.layout->FindRangeIntervals(static_cast<size_t>(value->integer),value->length);value->length=c.intervals->size();break;
 case 9:c.rectangles.push_back(value->rect);break;
 case 10:value->rect.left=(*c.intervals)[index].left;value->rect.right=(*c.intervals)[index].right;break;
 case 11:c.intervals.reset();c.layout.reset();c.screen.reset();break;
 case 12:value->length=c.rectangles.size();break;
 case 13:value->rect=c.rectangles[index];break;
 case 14:c.view->indicators[r.indicator].Draw(c.surface,c.rectangles[index],r.rect,value->rect,static_cast<Indicator::State>(r.state),r.value);break;
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}
