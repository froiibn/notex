#ifndef NOTEX_EDITOR_LEGACY_FULL_FFI_H
#define NOTEX_EDITOR_LEGACY_FULL_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C" {
struct NotexEditorLegacyFrame{NotexNavigationRange range;const unsigned char *first;size_t firstLength;const unsigned char *second;size_t secondLength;double x,y;};
using NotexEditorLegacyCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorLegacyFrame*,ptrdiff_t*)noexcept;
using NotexEditorLegacyInsert=bool(*)(void*,ptrdiff_t,const unsigned char*,size_t,ptrdiff_t*)noexcept;
void notex_editor_legacy_paste(void*,NotexNavigationPosition,const unsigned char*,size_t,NotexEditorLegacyCallback,NotexEditorLegacyInsert)noexcept;
void notex_editor_legacy_full(void*,unsigned int,ptrdiff_t,NotexEditorLegacyCallback,NotexEditorLegacyInsert)noexcept;
}
#endif
