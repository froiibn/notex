#ifndef NOTEX_EDITOR_VIEWPORT_FFI_H
#define NOTEX_EDITOR_VIEWPORT_FFI_H
struct NotexViewportValue {ptrdiff_t a=0,b=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexViewportValue)==64);
extern "C" bool notex_editor_viewport(void *,unsigned,const NotexViewportValue *,NotexViewportValue *,bool(*)(void *,unsigned,NotexViewportValue *)noexcept)noexcept;
#endif
