#ifndef NOTEX_EDITOR_CLIPBOARD_FFI_H
#define NOTEX_EDITOR_CLIPBOARD_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C"{
struct NotexEditorClipboardFrame{NotexNavigationRange range;NotexNavigationRange*ranges;size_t count;const unsigned char*bytes;size_t length;};
using NotexEditorClipboardCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorClipboardFrame*,ptrdiff_t*)noexcept;
bool notex_editor_clipboard(void*,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t,NotexEditorClipboardCallback)noexcept;
}
#endif
