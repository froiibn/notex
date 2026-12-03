struct NotexBackgroundValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexBackgroundRequest{ptrdiff_t first=0,last=0,position=0;int x=0,subline=0;unsigned int flags=0,background=0;PRectangle rect{};};
static_assert(sizeof(NotexBackgroundValue)==64&&sizeof(NotexBackgroundRequest)==72);
extern "C"{using NotexBackgroundCall=bool(*)(void *,unsigned int,size_t,NotexBackgroundValue *)noexcept;bool notex_edit_view_background(void *,NotexBackgroundCall,const NotexBackgroundRequest *)noexcept;bool notex_edit_view_curses_selection(void *,NotexBackgroundCall,ptrdiff_t,int *)noexcept;}
namespace{
ColourRGBA TextBackground(const EditModel &,const ViewStyle &,const LineLayout *,ColourOptional,InSelection,bool,int,Sci::Position);
struct BackgroundContext{Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;ForwardRange range;ColourOptional background;std::optional<BreakFinder>finder;const SelectionPosition *caret=nullptr;std::exception_ptr error;};
bool BackgroundCall(void *opaque,unsigned int operation,size_t index,NotexBackgroundValue *value)noexcept{auto &c=*static_cast<BackgroundContext *>(opaque);try{
 switch(operation){
 case 0:value->integer=c.view->SelectionBackgroundDrawn();break;
 case 1:value->real=c.line->GetPosition(value->integer);break;
 case 2:c.finder.emplace(c.line,&c.model->sel,c.range,value->integer,value->real,static_cast<BreakFinder::BreakFor>(index),c.model->pdoc,c.model->reprs.get(),c.view);break;
 case 3:value->integer=c.view->WhitespaceBackgroundDrawn();break;
 case 4:value->integer=c.finder->More();break;
 case 5:{const TextSegment segment=c.finder->Next();value->integer=segment.start;value->length=segment.length;value->real=segment.representation!=nullptr;break;}
 case 6:{const Interval interval=c.line->Span(static_cast<int>(value->integer),static_cast<int>(value->length));value->rect.left=interval.left;value->rect.right=interval.right;break;}
 case 7:value->integer=c.view->selection.visible;break;
 case 8:value->integer=c.model->sel.CharacterInSelection(value->integer);break;
 case 9:value->integer=static_cast<int>(c.view->caret.style);break;
 case 10:value->integer=c.model->hotspot.ContainsCharacter(value->integer);break;
 case 11:value->integer=TextBackground(*c.model,*c.view,c.line,c.background,static_cast<InSelection>(value->integer),value->length!=0,c.line->styles[index],index).AsInteger();break;
 case 12:value->integer=c.line->chars[index];break;
 case 13:value->integer=static_cast<int>(c.view->tabDrawMode);break;
 case 14:value->integer=c.view->WhiteSpaceVisible(value->integer!=0);break;
 case 15:value->integer=c.view->ElementColourForced(Element::WhiteSpaceBack).AsInteger();break;
 case 16:c.surface->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 case 17:value->integer=static_cast<int>(c.view->viewWhitespace);break;
 case 30:c.caret=&c.model->sel.RangeMain().caret;break;
 case 31:value->integer=c.caret->Position();value->length=c.caret->VirtualSpace();break;
 case 32:{const SelectionPosition &anchor=c.model->sel.RangeMain().anchor;value->integer=anchor.Position();value->length=anchor.VirtualSpace();break;}
 case 33:value->integer=c.view->DrawCaretInsideSelection(false,false);break;
 case 34:value->integer=c.model->pdoc->MovePositionOutsideChar(value->integer,-1);break;
 default:return false;
 }return true;}catch(...){c.error=std::current_exception();return false;}}
}
