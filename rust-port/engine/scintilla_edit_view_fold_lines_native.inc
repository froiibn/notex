struct NotexFoldLinesValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexFoldLinesRequest{ptrdiff_t line=0;int subline=0;unsigned int pad=0;PRectangle rect{};};
static_assert(sizeof(NotexFoldLinesValue)==64&&sizeof(NotexFoldLinesRequest)==48);
extern "C"{using NotexFoldLinesCall=bool(*)(void *,unsigned int,size_t,NotexFoldLinesValue *)noexcept;bool notex_edit_view_fold_lines(void *,NotexFoldLinesCall,const NotexFoldLinesRequest *)noexcept;}
namespace{
void DrawFoldLines(Surface *,const EditModel &,const ViewStyle &,const LineLayout *,Sci::Line,PRectangle,int);
struct FoldLinesContext{Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;const NotexFoldLinesRequest *request;std::exception_ptr error;};
bool FoldLinesCall(void *opaque,unsigned int operation,size_t index,NotexFoldLinesValue *value)noexcept{auto &c=*static_cast<FoldLinesContext *>(opaque);try{switch(operation){
 case 0:value->integer=c.line->lines;break;
 case 1:value->integer=c.model->pcs->GetExpanded(c.request->line);break;
 case 2:value->integer=static_cast<int>(c.model->pdoc->GetFoldLevel(c.request->line+index));break;
 case 3:value->integer=c.view->ElementColour(Element::FoldLine).value_or(c.view->styles[StyleDefault].fore).AsInteger();break;
 case 4:value->integer=static_cast<int>(c.model->foldFlags);break;
 case 5:value->integer=c.model->pcs->GetVisible(c.request->line+index);break;
 case 6:c.surface->FillRectangleAligned(value->rect,ColourRGBA(static_cast<int>(value->integer)));break;
 case 7:{const ColourOptional colour=c.view->ElementColour(Element::HiddenLine);value->integer=colour.value_or(ColourRGBA{}).AsInteger();value->length=colour.has_value();break;}
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}
