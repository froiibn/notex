#ifndef NOTEX_EDITOR_SCROLL_FFI_H
#define NOTEX_EDITOR_SCROLL_FFI_H
#include <cstddef>
extern "C" {
using NotexEditorScrollCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
ptrdiff_t notex_editor_scroll_policy(void *,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorScrollCallback) noexcept;
}
#endif
