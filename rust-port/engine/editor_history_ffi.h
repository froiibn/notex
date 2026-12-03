#ifndef NOTEX_EDITOR_HISTORY_FFI_H
#define NOTEX_EDITOR_HISTORY_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C" bool notex_editor_history(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorNavigationCallback)noexcept;
#endif
