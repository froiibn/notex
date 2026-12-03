#ifndef NOTEX_EDITOR_INDENT_FFI_H
#define NOTEX_EDITOR_INDENT_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C" {
using NotexEditorIndentInsert=bool (*)(void *,ptrdiff_t,const unsigned char *,size_t,ptrdiff_t *) noexcept;
void notex_editor_indent(void *,bool,bool,NotexEditorNavigationCallback,NotexEditorIndentInsert) noexcept;
}
#endif
