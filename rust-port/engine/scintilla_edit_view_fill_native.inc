struct NotexFillValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexFillRequest{ptrdiff_t position=0,line=0;double left=0;int selection=0,style=0,subline=0;unsigned int flags=0,background=0,pad=0;PRectangle rect{};};
static_assert(sizeof(NotexFillValue)==64&&sizeof(NotexFillRequest)==80);
extern "C"{using NotexFillCall=bool(*)(void *,unsigned int,size_t,NotexFillValue *)noexcept;bool notex_edit_view_fill(void *,NotexFillCall,unsigned int,const NotexFillRequest *,NotexFillValue *)noexcept;}
namespace{
struct FillContext{Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;std::string_view text;const Font *font=nullptr;std::exception_ptr error;};
void FillColour(NotexFillValue *value,ColourOptional colour){value->length=colour.has_value();value->integer=colour.value_or(ColourRGBA{}).AsInteger();}
bool FillCall(void *opaque,unsigned int operation,size_t index,NotexFillValue *value)noexcept{auto &c=*static_cast<FillContext *>(opaque);try{
 switch(operation){
 case 0:value->integer=c.model->primarySelection;break;
 case 1:value->integer=c.model->hasFocus;break;
 case 2:{constexpr Element elements[]={Element::SelectionBack,Element::SelectionAdditionalBack,Element::SelectionSecondaryBack,Element::SelectionInactiveAdditionalBack,Element::SelectionInactiveBack,Element::SelectionText,Element::SelectionAdditionalText,Element::SelectionSecondaryText,Element::SelectionInactiveAdditionalText,Element::SelectionInactiveText,Element::HotSpotActiveBack};FillColour(value,c.view->ElementColour(elements[index]));break;}
 case 3:value->integer=static_cast<int>(c.view->selection.layer);break;
 case 4:value->integer=static_cast<int>(c.view->edgeState);break;
 case 5:value->integer=c.line->edgeColumn;break;
 case 6:value->integer=c.line->numCharsBeforeEOL;break;
 case 7:value->integer=c.view->theEdge.colour.AsInteger();break;
 case 8:value->integer=c.view->styles[index].back.AsInteger();break;
 case 9:value->integer=c.view->selection.visible;break;
 case 10:value->integer=c.line->lines;break;
 case 11:value->integer=c.model->LineEndInSelection(value->integer);break;
 case 12:value->integer=c.view->selection.eolFilled;break;
 case 13:value->integer=c.model->pdoc->LinesTotal();break;
 case 14:value->integer=c.model->GetMark(value->integer);break;
 case 15:FillColour(value,c.view->Background(static_cast<int>(value->integer),c.model->caret.active,c.line->containsCaret));break;
 case 16:value->integer=c.line->LastStyle();break;
 case 17:value->integer=c.view->styles[index].eolFilled;break;
 case 20:c.font=c.view->styles[StyleControlChar].font.get();value->real=c.view->styles[StyleControlChar].capitalHeight;break;
 case 21:value->real=c.view->maxAscent;break;
 case 22:c.surface->FillRectangleAligned(value->rect,Fill(ColourRGBA(static_cast<int>(value->integer))));break;
 case 23:c.surface->DrawTextClippedUTF8(value->rect,c.font,value->real,c.text,ColourRGBA(static_cast<int>(value->integer)),ColourRGBA(static_cast<int>(value->length)));break;
 default:return false;
 }return true;
 }catch(...){c.error=std::current_exception();return false;}}
NotexFillValue RunFill(FillContext &context,unsigned int operation,const NotexFillRequest &request){NotexFillValue result;if(!notex_edit_view_fill(&context,FillCall,operation,&request,&result)&&context.error)std::rethrow_exception(context.error);return result;}
ColourOptional RunFillColour(FillContext &context,unsigned int operation,const NotexFillRequest &request){const auto result=RunFill(context,operation,request);return result.length?ColourOptional{ColourRGBA(static_cast<int>(result.integer))}:ColourOptional{};}
}
