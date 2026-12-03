#ifndef NOTEX_EDITOR_PAINT_FFI_H
#define NOTEX_EDITOR_PAINT_FFI_H
struct NotexPaintValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexPaintValue)==80);
extern "C" ptrdiff_t notex_editor_paint(void *,unsigned,const NotexPaintValue *,bool(*)(void *,unsigned,NotexPaintValue *)noexcept)noexcept;
#endif
