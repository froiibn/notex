struct NotexSelectionPaintValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexSelectionPaintRequest{ptrdiff_t line=0,first=0,last=0;int x=0,subline=0,minimum=0,layer=0;PRectangle rect{};};
static_assert(sizeof(NotexSelectionPaintValue)==64&&sizeof(NotexSelectionPaintRequest)==72);
extern "C"{using NotexSelectionPaintCall=bool(*)(void *,unsigned int,size_t,NotexSelectionPaintValue *)noexcept;bool notex_edit_view_selection_paint(void *,NotexSelectionPaintCall,const NotexSelectionPaintRequest *)noexcept;}
namespace{
ColourRGBA SelectionBackground(const EditModel &,const ViewStyle &,InSelection);
struct SelectionPaintContext{Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;const NotexSelectionPaintRequest *request;Sci::Position start=0;SelectionSegment virtualRange,portion,inLine,inSubline;std::optional<ScreenLine>screen;std::unique_ptr<IScreenLineLayout>layout;std::optional<std::vector<Interval>>intervals;std::exception_ptr error;};
bool SelectionPaintCall(void *opaque,unsigned int operation,size_t index,NotexSelectionPaintValue *value)noexcept{auto &c=*static_cast<SelectionPaintContext *>(opaque);const auto &r=*c.request;try{
 switch(operation){
 case 0:value->integer=static_cast<int>(c.view->selection.layer);break;
 case 1:c.start=c.model->pdoc->LineStart(r.line);break;
 case 2:value->real=c.line->GetPosition(r.first);break;
 case 3:value->integer=c.line->lines;break;
 case 4:value->integer=c.model->VirtualSpaceForLine(r.line);break;
 case 5:c.virtualRange=SelectionSegment(SelectionPosition(c.start+r.first),SelectionPosition(c.start+r.last,value->integer));break;
 case 6:value->length=c.model->sel.Count();break;
 case 7:c.portion=c.model->sel.Range(index).Intersect(c.virtualRange);value->integer=!c.portion.Empty();break;
 case 8:c.inLine=c.portion.Subtract(c.start);break;
 case 9:value->integer=c.model->sel.RangeType(index);break;
 case 10:value->integer=SelectionBackground(*c.model,*c.view,static_cast<InSelection>(value->integer)).AsInteger();break;
 case 11:value->real=c.view->styles[c.line->EndLineStyle()].spaceWidth;break;
 case 12:value->integer=c.portion.start.VirtualSpace();value->length=c.portion.end.VirtualSpace();break;
 case 13:value->integer=c.model->BidirectionalEnabled();break;
 case 14:c.inSubline=c.inLine.Subtract(r.first);c.screen.emplace(c.line,r.subline,*c.view,r.rect.right,r.minimum);c.layout=c.surface->Layout(&*c.screen);value->integer=static_cast<bool>(c.layout);break;
 case 15:c.intervals=c.layout->FindRangeIntervals(c.inSubline.start.Position(),c.inSubline.end.Position());value->length=c.intervals->size();break;
 case 16:value->rect.left=(*c.intervals)[index].left;value->rect.right=(*c.intervals)[index].right;break;
 case 17:c.intervals.reset();break;
 case 18:value->integer=c.portion.end.VirtualSpace();break;
 case 19:value->real=c.line->GetPosition(r.last);break;
 case 20:c.surface->FillRectangleAligned(value->rect,ColourRGBA(static_cast<int>(value->integer)));break;
 case 21:c.layout.reset();c.screen.reset();break;
 case 22:{const Interval interval=c.line->Span(static_cast<int>(c.inLine.start.Position()),static_cast<int>(c.inLine.end.Position()));value->rect.left=interval.left;value->rect.right=interval.right;break;}
 case 23:value->real=c.line->wrapIndent;break;
 case 24:value->integer=c.inLine.start.Position();break;
 case 25:value->integer=c.model->sel.Range(index).ContainsCharacter(c.portion.start.Position()-1);break;
 default:return false;
 }return true;}catch(...){c.error=std::current_exception();return false;}}
}
