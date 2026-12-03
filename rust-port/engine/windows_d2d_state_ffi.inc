struct NotexD2DStateValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexD2DStateValue)==80);
static_assert(static_cast<int>(FontQuality::QualityMask)==15);
static_assert(static_cast<int>(Supports::LineDrawsFinal)==0&&static_cast<int>(Supports::FractionalStrokeWidth)==2&&static_cast<int>(Supports::TranslucentStroke)==3&&static_cast<int>(Supports::PixelModification)==4&&static_cast<int>(Supports::ThreadSafeMeasureWidths)==5);
static_assert(D2D1_ALPHA_MODE_IGNORE==3&&D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE==1&&D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE==2&&D2D1_TEXT_ANTIALIAS_MODE_ALIASED==3);
extern "C"{
ptrdiff_t notex_windows_d2d_state(void*,unsigned,const NotexD2DStateValue*,bool(*)(void*,unsigned,NotexD2DStateValue*)noexcept)noexcept;
unsigned notex_windows_d2d_quality(unsigned)noexcept;
int notex_windows_d2d_default(unsigned)noexcept;
}
