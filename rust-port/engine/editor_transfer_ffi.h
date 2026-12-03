#ifndef NOTEX_EDITOR_TRANSFER_FFI_H
#define NOTEX_EDITOR_TRANSFER_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C"{
struct NotexEditorTransferFrame{NotexNavigationRange range;const unsigned char*text;size_t length;const unsigned char*eol;size_t eolLength;};
using NotexEditorTransferCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorTransferFrame*,ptrdiff_t*)noexcept;
using NotexEditorTransferInsert=bool(*)(void*,ptrdiff_t,const unsigned char*,size_t,ptrdiff_t*)noexcept;
void notex_editor_transfer(void*,unsigned int,ptrdiff_t,NotexEditorTransferCallback,NotexEditorTransferInsert)noexcept;
}
#endif
