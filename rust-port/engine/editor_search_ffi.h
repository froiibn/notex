#ifndef NOTEX_EDITOR_SEARCH_FFI_H
#define NOTEX_EDITOR_SEARCH_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C"{
struct NotexEditorSearchFrame{NotexNavigationRange range;const unsigned char*text;size_t length;bool regexError;};
using NotexEditorSearchCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorSearchFrame*,ptrdiff_t*)noexcept;
ptrdiff_t notex_editor_search_find(void*,unsigned int,int,NotexEditorSearchCallback)noexcept;
void notex_editor_case_map(unsigned char*,size_t,int)noexcept;
}
#endif
