struct NotexGDITextValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0;};
static_assert(sizeof(NotexGDITextValue)==40);
static_assert(ETO_OPAQUE==2&&ETO_CLIPPED==4&&TRANSPARENT==1&&OPAQUE==2);
extern "C" double notex_windows_gdi_text(void*,unsigned,const NotexGDITextValue*,const char*,size_t,double*,bool(*)(void*,unsigned,NotexGDITextValue*)noexcept)noexcept;
extern "C" void*notex_windows_gdi_layout()noexcept;
