#ifndef NOTEX_EDITOR_STYLE_MESSAGES_FFI_H
#define NOTEX_EDITOR_STYLE_MESSAGES_FFI_H
extern "C" ptrdiff_t notex_editor_style_message(void *,bool,unsigned,ptrdiff_t,bool(*)(void *,unsigned,ptrdiff_t,ptrdiff_t *)noexcept)noexcept;
#endif
