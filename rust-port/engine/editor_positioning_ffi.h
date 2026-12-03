#ifndef NOTEX_EDITOR_POSITIONING_FFI_H
#define NOTEX_EDITOR_POSITIONING_FFI_H
#include "notex_editor_navigation_ffi.h"
extern "C" {
using NotexEditorPositioningCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
void notex_editor_positioning(void *,unsigned int,ptrdiff_t,bool,NotexNavigationRange *,NotexEditorPositioningCallback) noexcept;
}
#endif
