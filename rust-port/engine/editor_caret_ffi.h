#ifndef NOTEX_EDITOR_CARET_FFI_H
#define NOTEX_EDITOR_CARET_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C" void notex_editor_caret_policy(void *,unsigned int,int,int,NotexEditorNavigationCallback) noexcept;
#endif
