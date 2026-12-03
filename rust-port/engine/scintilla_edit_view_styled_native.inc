struct NotexStyledValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexStyledRequest{int offset=0,phase=0;size_t start=0,length=0;PRectangle rect{};};
static_assert(sizeof(NotexStyledValue)==64&&sizeof(NotexStyledRequest)==56);
extern "C"{using NotexStyledCall=bool(*)(void *,unsigned int,size_t,NotexStyledValue *)noexcept;bool notex_edit_view_styled(void *,NotexStyledCall,unsigned int,const NotexStyledRequest *,int *)noexcept;int notex_edit_view_max_width(int,double)noexcept;}
namespace{
struct StyledContext{Surface *surface;const ViewStyle *view;const StyledText *styled;DrawPhase phase;std::exception_ptr error;};
bool StyledCall(void *opaque,unsigned int operation,size_t index,NotexStyledValue *value)noexcept{
 auto &c=*static_cast<StyledContext *>(opaque);try{
  switch(operation){
  case 0:value->integer=c.styled->multipleStyles;break;
  case 1:value->length=c.styled->style;break;
  case 2:value->length=c.styled->length;break;
  case 4:value->integer=c.styled->styles[index];break;
  case 5:{const Font *font=c.view->styles[index].font.get();const std::string_view text(c.styled->text+value->integer,value->length);value->real=c.surface->WidthText(font,text);break;}
  case 6:DrawTextNoClipPhase(c.surface,value->rect,c.view->styles[index],value->real+c.view->maxAscent,std::string_view(c.styled->text+value->integer,value->length),c.phase);break;
  case 7:value->data=const_cast<char *>(c.styled->text);value->length=c.styled->length;break;
  default:return false;
  }return true;
 }catch(...){c.error=std::current_exception();return false;}
}
int RunStyled(StyledContext &context,unsigned int operation,const NotexStyledRequest &request){int result=0;if(!notex_edit_view_styled(&context,StyledCall,operation,&request,&result)&&context.error)std::rethrow_exception(context.error);return result;}
}
