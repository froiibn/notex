struct NotexBlockCaretValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexBlockCaretRequest{ptrdiff_t offset=0,position=0;int x=0,subline=0;unsigned int colour=0,pad=0;PRectangle rect{};};
static_assert(sizeof(NotexBlockCaretValue)==64&&sizeof(NotexBlockCaretRequest)==64);
extern "C"{using NotexBlockCaretCall=bool(*)(void *,unsigned int,size_t,NotexBlockCaretValue *)noexcept;bool notex_edit_view_block_caret(void *,NotexBlockCaretCall,const NotexBlockCaretRequest *)noexcept;}
namespace{
void DrawBlockCaret(Surface *,const EditModel &,const ViewStyle &,const LineLayout *,int,int,Sci::Position,Sci::Position,PRectangle,ColourRGBA);
struct BlockCaretContext{Surface *surface;const EditModel *model;const ViewStyle *view;const LineLayout *line;int style=0;const Font *font=nullptr;std::string_view text;std::exception_ptr error;};
bool BlockCaretCall(void *opaque,unsigned int operation,size_t,NotexBlockCaretValue *value)noexcept{auto &c=*static_cast<BlockCaretContext *>(opaque);try{switch(operation){
 case 0:value->integer=c.line->LineStart(static_cast<int>(value->integer));break;
 case 1:value->integer=c.model->pdoc->MovePositionOutsideChar(value->integer,value->length?1:-1);break;
 case 2:value->real=c.line->GetWidth(value->integer,static_cast<Sci::Position>(value->length));break;
 case 3:value->integer=c.line->numCharsInLine;break;
 case 4:value->real=c.line->wrapIndent;break;
 case 5:c.style=c.line->styles[value->integer];c.font=c.view->styles[c.style].font.get();c.text=std::string_view(&c.line->chars[value->integer],value->length);break;
 case 6:c.surface->DrawTextClipped(value->rect,c.font,value->rect.top+c.view->maxAscent,c.text,c.view->styles[c.style].back,ColourRGBA(static_cast<int>(value->integer)));break;
 default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}
