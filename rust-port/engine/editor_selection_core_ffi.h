#ifndef NOTEX_EDITOR_SELECTION_CORE_FFI_H
#define NOTEX_EDITOR_SELECTION_CORE_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C" void notex_editor_selection_core(void *,unsigned int,ptrdiff_t,const NotexNavigationRange *,NotexEditorNavigationCallback) noexcept;
#endif
