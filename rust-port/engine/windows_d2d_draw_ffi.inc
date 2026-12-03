struct NotexD2DDrawRequest{PRectangle rect{};Point start{},end{};const Point*points=nullptr;size_t count=0;unsigned stroke=0,fill=0;double width=0,corner=0;int imageWidth=0,imageHeight=0;unsigned options=0,reserved=0;const unsigned char*pixels=nullptr;};
struct NotexD2DDrawValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexD2DDrawRequest)==128&&sizeof(NotexD2DDrawValue)==80);
static_assert(D2D1_FIGURE_BEGIN_FILLED==0&&D2D1_FIGURE_BEGIN_HOLLOW==1&&D2D1_FIGURE_END_OPEN==0&&D2D1_FIGURE_END_CLOSED==1);
static_assert(D2D1_CAP_STYLE_SQUARE==1&&D2D1_CAP_STYLE_ROUND==2&&D2D1_CAP_STYLE_FLAT==0&&D2D1_LINE_JOIN_MITER==0&&D2D1_DASH_STYLE_SOLID==0);
extern "C" bool notex_windows_d2d_draw(void*,unsigned,const NotexD2DDrawRequest*,bool(*)(void*,unsigned,NotexD2DDrawValue*)noexcept)noexcept;
