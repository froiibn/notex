#ifndef NOTEX_LISTBOX_DRAW_FFI_H
#define NOTEX_LISTBOX_DRAW_FFI_H
#include "notex_listbox_geometry_ffi.h"
struct NotexListDrawFrame{NotexListRect rect;const char*text;double value;unsigned int fore,back;int image,width,height;};
using NotexListDrawCallback=bool(*)(void*,unsigned int,ptrdiff_t,NotexListDrawFrame*,ptrdiff_t*)noexcept;
extern "C" void notex_listbox_draw(void*,unsigned int,NotexListDrawCallback,NotexListDrawFrame*)noexcept;
#endif
