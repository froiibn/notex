#ifndef NOTEX_EDITOR_REMAINING_STATE_FFI_H
#define NOTEX_EDITOR_REMAINING_STATE_FFI_H
extern "C" bool notex_editor_remaining_state(void *,unsigned,ptrdiff_t,bool(*)(void *,unsigned,ptrdiff_t,ptrdiff_t *)noexcept)noexcept;
#endif
