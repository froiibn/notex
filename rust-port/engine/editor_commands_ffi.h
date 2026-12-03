#ifndef NOTEX_EDITOR_COMMANDS_FFI_H
#define NOTEX_EDITOR_COMMANDS_FFI_H
#include <cstddef>
extern "C" {
using NotexEditorCommandCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
int notex_editor_key_command(void *,int,NotexEditorCommandCallback) noexcept;
int notex_editor_key_down(void *,int,int,bool *,NotexEditorCommandCallback) noexcept;
}
#endif
