struct NotexGuideValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexGuideRequest{ptrdiff_t line=0,visible=0;int x=0,subline=0;PRectangle rect{};};
struct NotexGuideCopy{PRectangle rect{};Point from;size_t index;};
static_assert(sizeof(NotexGuideValue)==64&&sizeof(NotexGuideRequest)==56&&sizeof(NotexGuideCopy)==56&&sizeof(Point)==16);
// PRectangle has constructors, so MSVC for ARM64 does not pass it by value the way
// Rust passes a plain struct of four doubles. Pass its address.
extern "C"{using NotexGuideCall=bool(*)(void *,unsigned int,size_t,NotexGuideValue *)noexcept;bool notex_edit_view_guides(void *,NotexGuideCall,const NotexGuideRequest *)noexcept;bool notex_edit_view_tab_arrow(void *,NotexGuideCall,const PRectangle *,int,double)noexcept;unsigned int notex_edit_view_inverted_light(unsigned int)noexcept;void notex_edit_view_guide_copy(double,const PRectangle *,bool,bool,NotexGuideCopy *)noexcept;}
namespace{
ColourRGBA InvertedLight(ColourRGBA)noexcept;
void DrawTabArrow(Surface *,PRectangle,int,const ViewStyle &,Stroke);
struct ArrowContext{Surface *surface;const ViewStyle *view;Stroke stroke;std::exception_ptr error;};
bool ArrowCall(void *opaque,unsigned int operation,size_t,NotexGuideValue *value)noexcept{auto &c=*static_cast<ArrowContext *>(opaque);try{switch(operation){case 20:c.surface->LineDraw(Point(value->rect.left,value->rect.top),Point(value->rect.right,value->rect.bottom),c.stroke);break;case 21:value->integer=static_cast<int>(c.view->tabDrawMode);break;case 22:c.surface->PolyLine(static_cast<const Point *>(value->data),value->length,c.stroke);break;default:return false;}return true;}catch(...){c.error=std::current_exception();return false;}}
}
