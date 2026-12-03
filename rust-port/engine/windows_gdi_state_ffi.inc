struct NotexGDIStateValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0;};
struct NotexGDILogFont{int height,weight;unsigned charset,quality,italic;};
static_assert(sizeof(NotexGDIStateValue)==40&&sizeof(NotexGDILogFont)==20);
extern "C" {
ptrdiff_t notex_windows_gdi_state(void*,unsigned,const NotexGDIStateValue*,bool(*)(void*,unsigned,NotexGDIStateValue*)noexcept)noexcept;
unsigned notex_windows_gdi_font_quality(unsigned)noexcept;
void notex_windows_gdi_log_font(int,int,int,bool,unsigned,NotexGDILogFont*)noexcept;
int notex_windows_gdi_default_dpi()noexcept;
bool notex_windows_gdi_font_owned(uintptr_t)noexcept;
bool notex_windows_gdi_font_copy(void*,bool(*)(void*,unsigned,ptrdiff_t*)noexcept)noexcept;
}
