#ifndef NOTEX_EDITOR_TEXT_IO_FFI_H
#define NOTEX_EDITOR_TEXT_IO_FFI_H
extern "C"{
struct NotexEditorTextFrame{unsigned char*text;size_t length;};
using NotexEditorTextCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexEditorTextFrame*,ptrdiff_t*)noexcept;
void notex_editor_add_styled(void*,const unsigned char*,ptrdiff_t,NotexEditorTextCallback)noexcept;
ptrdiff_t notex_editor_read_text(void*,unsigned int,unsigned char*,ptrdiff_t,ptrdiff_t,NotexEditorTextCallback)noexcept;
}
#endif
