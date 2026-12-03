struct NotexIndicatorsValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexIndicatorsRequest{ptrdiff_t line=0,end=0;int x=0,subline=0,minimum=0;unsigned int flags=0;PRectangle rect{};};
struct NotexIndicatorsDraw{ptrdiff_t start=0,end=0,second=0;int indicator=0,state=0,value=0;unsigned int bidi=0;};
static_assert(sizeof(NotexIndicatorsValue)==64&&sizeof(NotexIndicatorsRequest)==64&&sizeof(NotexIndicatorsDraw)==40);
extern "C"{using NotexIndicatorsCall=bool(*)(void *,unsigned int,size_t,NotexIndicatorsValue *)noexcept;bool notex_edit_view_indicators(void *,NotexIndicatorsCall,const NotexIndicatorsRequest *)noexcept;}
namespace{
void DrawIndicator(int,Sci::Position,Sci::Position,Surface *,const ViewStyle &,const LineLayout *,int,PRectangle,Sci::Position,int,Indicator::State,int,bool,int);
void DrawIndicators(Surface *,const EditModel &,const ViewStyle &,const LineLayout *,Sci::Line,int,PRectangle,int,Sci::Position,bool,int);
struct IndicatorsContext{Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;const NotexIndicatorsRequest *request;const IDecoration *current=nullptr;std::exception_ptr error;};
void IndicatorRunArguments(NotexIndicatorsValue *value,Sci::Position start,Sci::Position end){value->integer=start;value->length=end;}
void IndicatorDrawArguments(NotexIndicatorsValue *value,int indicator,bool bidi){value->integer=indicator;value->length=bidi;}
bool IndicatorsCall(void *opaque,unsigned int operation,size_t index,NotexIndicatorsValue *value)noexcept{auto &c=*static_cast<IndicatorsContext *>(opaque);const auto&r=*c.request;try{switch(operation){
 case 0:value->integer=c.model->pdoc->LineStart(r.line);break;
 case 1:value->integer=c.line->LineStart(r.subline);break;
 case 3:{const auto &decorations=c.model->pdoc->decorations->View();value->data=const_cast<const IDecoration **>(decorations.data());value->length=decorations.size();break;}
 case 4:c.current=static_cast<const IDecoration *>(value->data);break;
 case 5:value->integer=c.current->Indicator();break;
 case 6:value->integer=c.view->indicators[index].under;break;
 case 7:IndicatorRunArguments(value,c.current->StartRun(value->integer),c.current->EndRun(value->integer));break;
 case 8:value->integer=c.current->ValueAt(value->integer);break;
 case 9:value->integer=c.view->indicators[index].IsDynamic();break;
 case 10:value->integer=c.model->hoverIndicatorPos;break;
 case 11:value->integer=c.model->pdoc->MovePositionOutsideChar(value->integer,1);break;
 case 12:IndicatorDrawArguments(value,c.current->Indicator(),c.model->BidirectionalEnabled());break;
 case 13:{const auto &draw=*static_cast<const NotexIndicatorsDraw *>(value->data);DrawIndicator(draw.indicator,draw.start,draw.end,c.surface,*c.view,c.line,r.x,r.rect,draw.second,r.subline,static_cast<Indicator::State>(draw.state),draw.value,draw.bidi!=0,r.minimum);break;}
 case 14:value->integer=c.model->BidirectionalEnabled();break;
 case 15:value->integer=c.view->braceHighlightIndicatorSet;break;
 case 16:value->integer=c.model->bracesMatchStyle;break;
 case 17:value->integer=c.view->braceBadLightIndicatorSet;break;
 case 18:value->integer=c.view->braceHighlightIndicator;break;
 case 19:value->integer=c.view->braceBadLightIndicator;break;
 case 20:value->integer=c.model->braces[index];break;
 case 21:value->integer=c.line->numCharsInLine;break;
 case 22:value->integer=static_cast<int>(c.model->changeHistoryOption);break;
 case 23:value->integer=c.model->pdoc->EditionEndRun(value->integer);break;
 case 24:value->integer=c.model->pdoc->EditionAt(value->integer);break;
 case 25:value->integer=c.model->pdoc->EditionDeletesAt(value->integer);break;
 case 26:value->integer=c.model->pdoc->EditionNextDelete(value->integer);break;
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}
