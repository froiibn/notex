#ifndef NOTEX_EDITOR_HELPERS_FFI_H
#define NOTEX_EDITOR_HELPERS_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C"{
using NotexEditorHelperInsert=bool(*)(void*,ptrdiff_t,const unsigned char*,size_t,ptrdiff_t*)noexcept;
bool notex_editor_helper_protected(void*,ptrdiff_t,ptrdiff_t,bool,NotexEditorNavigationCallback)noexcept;
void notex_editor_helper_realize(void*,NotexNavigationRange*,NotexEditorNavigationCallback,NotexEditorHelperInsert)noexcept;
void notex_editor_helper_state(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorNavigationCallback)noexcept;
}
#endif
