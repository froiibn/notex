struct NotexDecorationValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexDecorationRequest{ptrdiff_t line=0,first=0;int x=0,subline=0,layer=0;unsigned int flags=0,background=0,pad=0;PRectangle rect{};};
static_assert(sizeof(NotexDecorationValue)==64&&sizeof(NotexDecorationRequest)==72);
extern "C"{using NotexDecorationCall=bool(*)(void *,unsigned int,size_t,NotexDecorationValue *)noexcept;bool notex_edit_view_decoration(void *,NotexDecorationCall,unsigned int,const NotexDecorationRequest *)noexcept;}
namespace{
struct DecorationContext{Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;DrawWrapMarkerFn custom=nullptr;std::exception_ptr error;};
void DecorationFrameArguments(NotexDecorationValue *value,int width,ColourRGBA colour){value->real=width;value->integer=colour.AsInteger();}
bool DecorationCall(void *opaque,unsigned int operation,size_t index,NotexDecorationValue *value)noexcept{auto &c=*static_cast<DecorationContext *>(opaque);try{
 switch(operation){
 case 0:c.surface->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 case 1:{const ColourOptional colour=c.view->ElementColour(Element::CaretLineBack);value->length=colour.has_value();value->integer=colour.value_or(ColourRGBA{}).AsInteger();break;}
 case 2:value->integer=static_cast<int>(c.view->caretLine.layer);break;
 case 3:value->integer=c.view->GetFrameWidth();break;
 case 4:value->real=c.line->wrapIndent;break;
 case 5:value->integer=c.view->caretLine.subLine;break;
 case 6:value->integer=c.line->lines;break;
 case 7:value->integer=static_cast<int>(c.view->edgeState);break;
 case 8:value->real=static_cast<double>(c.view->theEdge.column);break;
 case 9:value->real=c.view->spaceWidth;break;
 case 10:value->integer=c.view->theEdge.colour.AsInteger();break;
 case 11:value->length=c.view->theMultiEdge.size();break;
 case 12:value->integer=c.view->theMultiEdge[index].column;break;
 case 13:value->integer=c.view->theMultiEdge[index].colour.AsInteger();break;
 case 14:value->integer=c.model->GetMark(value->integer);break;
 case 15:value->integer=static_cast<int>(c.view->markers[index].markType);break;
 case 16:value->integer=static_cast<int>(c.view->markers[index].layer);break;
 case 17:value->integer=c.view->markers[index].back.AsInteger();break;
 case 18:value->integer=c.model->caret.active;break;
 case 19:value->integer=c.view->caretLine.alwaysShow;break;
 case 20:value->integer=c.line->containsCaret;break;
 case 21:value->integer=c.view->caretLine.frame;break;
 case 22:value->integer=c.view->ElementColourForced(Element::CaretLineBack).AsInteger();break;
 case 23:value->integer=c.view->maskDrawInText;break;
 case 24:value->integer=c.view->markers[index].BackWithAlpha().AsInteger();break;
 case 25:value->integer=c.view->maskInLine;break;
 case 26:value->integer=c.view->styles[StyleDefault].back.AsInteger();break;
 case 27:value->integer=c.view->IsLineFrameOpaque(value->integer!=0,c.line->containsCaret);break;
 case 28:value->integer=static_cast<int>(c.view->wrap.visualFlags);break;
 case 29:value->integer=static_cast<int>(c.view->wrap.visualFlagsLocation);break;
 case 30:value->real=c.view->aveCharWidth;break;
 case 31:value->integer=c.view->WrapColour().AsInteger();break;
 case 32:DrawWrapMarker(c.surface,value->rect,false,ColourRGBA(static_cast<int>(value->integer)));break;
 case 33:c.custom(c.surface,value->rect,false,ColourRGBA(static_cast<int>(value->integer)));break;
 case 34:DecorationFrameArguments(value,c.view->GetFrameWidth(),c.view->ElementColourForced(Element::CaretLineBack));break;
 default:return false;
 }return true;}catch(...){c.error=std::current_exception();return false;}}
void RunDecoration(DecorationContext &context,unsigned int operation,const NotexDecorationRequest &request){if(!notex_edit_view_decoration(&context,DecorationCall,operation,&request)&&context.error)std::rethrow_exception(context.error);}
}
