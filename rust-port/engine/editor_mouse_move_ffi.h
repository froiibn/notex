#ifndef NOTEX_EDITOR_MOUSE_MOVE_FFI_H
#define NOTEX_EDITOR_MOUSE_MOVE_FFI_H
#include "notex_editor_mouse_ffi.h"
struct NotexEditorMouseRectangle{double left,top,right,bottom;};
struct NotexEditorMouseMoveFrame{NotexEditorMouseFrame mouse;NotexEditorMouseRectangle rectangle;};
extern "C" {
using NotexEditorMouseMoveCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorMouseMoveFrame *) noexcept;
void notex_editor_button_move(void *,int,const NotexEditorPointerPoint *,NotexEditorMouseMoveCallback) noexcept;
}
#endif
