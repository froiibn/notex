#ifndef NOTEX_EDITOR_POINTER_FFI_H
#define NOTEX_EDITOR_POINTER_FFI_H
#include "notex_editor_navigation_ffi.h"
struct NotexEditorPointerPoint{double x,y;};
extern "C" {
using NotexEditorPointerCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,NotexNavigationRange *,NotexEditorPointerPoint *,ptrdiff_t *) noexcept;
ptrdiff_t notex_editor_pointer_policy(void *,unsigned int,ptrdiff_t,ptrdiff_t,const NotexNavigationRange *,const NotexEditorPointerPoint *,NotexEditorPointerCallback) noexcept;
bool notex_editor_drag_threshold(double,double,double,double) noexcept;
}
#endif
