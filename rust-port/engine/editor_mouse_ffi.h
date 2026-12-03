#ifndef NOTEX_EDITOR_MOUSE_FFI_H
#define NOTEX_EDITOR_MOUSE_FFI_H
#include "notex_editor_pointer_ffi.h"
struct NotexEditorMouseFrame{NotexNavigationRange range;NotexEditorPointerPoint point;ptrdiff_t value;};
extern "C" {
using NotexEditorMouseCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorMouseFrame *) noexcept;
void notex_editor_mouse_policy(void *,unsigned int,unsigned int,int,const NotexEditorPointerPoint *,NotexEditorMouseCallback) noexcept;
}
#endif
