#ifndef NOTEX_EDITOR_WRAPPING_FFI_H
#define NOTEX_EDITOR_WRAPPING_FFI_H
struct NotexWrapValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexWrapValue)==80);
using NotexWrapCall=bool(*)(void *,unsigned,NotexWrapValue *)noexcept;
extern "C" bool notex_editor_wrapping(void *,unsigned,const NotexWrapValue *,NotexWrapCall)noexcept;
extern "C" bool notex_editor_wrap_worker(void *,ptrdiff_t,size_t,bool,NotexWrapCall)noexcept;
#endif
