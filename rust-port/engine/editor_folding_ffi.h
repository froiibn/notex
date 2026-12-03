#ifndef NOTEX_EDITOR_FOLDING_FFI_H
#define NOTEX_EDITOR_FOLDING_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C" ptrdiff_t notex_editor_folding(void*,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t,NotexEditorNavigationCallback)noexcept;
#endif
