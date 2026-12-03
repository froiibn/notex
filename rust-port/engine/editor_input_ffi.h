#ifndef NOTEX_EDITOR_INPUT_FFI_H
#define NOTEX_EDITOR_INPUT_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C" void notex_editor_input(void *,unsigned int,bool,NotexEditorNavigationCallback) noexcept;
#endif
