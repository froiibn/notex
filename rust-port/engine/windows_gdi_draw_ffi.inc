struct NotexGDIDrawRequest{PRectangle rect{};Point start{},end{};const Point*points=nullptr;size_t count=0;unsigned stroke=0,fill=0;double width=1,corner=0;int imageWidth=0,imageHeight=0;unsigned options=0,reserved=0;const unsigned char*pixels=nullptr;};
struct NotexGDIDrawValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexGDIDrawRequest)==128&&sizeof(NotexGDIDrawValue)==80&&sizeof(ColourStop)==16&&offsetof(ColourStop,colour)==8);
extern "C" {
bool notex_windows_gdi_draw(void*,unsigned,const NotexGDIDrawRequest*,bool(*)(void*,unsigned,NotexGDIDrawValue*)noexcept)noexcept;
unsigned notex_windows_gdi_gradient(const void*,size_t,double)noexcept;
void notex_windows_gdi_pixel(unsigned*,int,int,int,unsigned)noexcept;
void notex_windows_gdi_symmetric(unsigned*,int,int,int,int,unsigned)noexcept;
int notex_windows_gdi_bitmap_height(int)noexcept;
bool notex_windows_gdi_dib_valid(bool,uintptr_t)noexcept;
unsigned notex_windows_gdi_pixel_pack(unsigned char,unsigned char,unsigned char,unsigned char)noexcept;
unsigned char notex_windows_gdi_alpha_scaled(unsigned char,unsigned)noexcept;
unsigned notex_windows_gdi_premultiplied(unsigned)noexcept;
}
