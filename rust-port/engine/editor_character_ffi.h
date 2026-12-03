#ifndef NOTEX_EDITOR_CHARACTER_FFI_H
#define NOTEX_EDITOR_CHARACTER_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C" {
using NotexEditorCharacterMacro=bool (*)(void *,const unsigned char *,size_t) noexcept;
void notex_editor_insert_character(void *,const unsigned char *,size_t,int,NotexEditorNavigationCallback,NotexEditorCharacterMacro) noexcept;
}
#endif
