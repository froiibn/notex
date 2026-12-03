#ifndef NOTEX_EDITOR_REPLACE_FFI_H
#define NOTEX_EDITOR_REPLACE_FFI_H
#include "notex_editor_search_ffi.h"
extern "C"{
ptrdiff_t notex_editor_replace_target(void*,int,NotexEditorSearchCallback)noexcept;
ptrdiff_t notex_editor_capture_tag(void*,int,unsigned char*,NotexEditorSearchCallback)noexcept;
}
#endif
