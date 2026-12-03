#ifndef NOTEX_EDITOR_STYLING_FFI_H
#define NOTEX_EDITOR_STYLING_FFI_H
struct NotexStylingValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexStylingValue)==80);
extern "C" bool notex_editor_styling(void *,unsigned,const NotexStylingValue *,NotexStylingValue *,bool(*)(void *,unsigned,NotexStylingValue *)noexcept)noexcept;
#endif
