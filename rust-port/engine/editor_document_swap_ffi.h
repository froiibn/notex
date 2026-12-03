#ifndef NOTEX_EDITOR_DOCUMENT_SWAP_FFI_H
#define NOTEX_EDITOR_DOCUMENT_SWAP_FFI_H
extern "C" ptrdiff_t notex_editor_document_swap(void *,unsigned,ptrdiff_t,bool(*)(void *,unsigned,ptrdiff_t,ptrdiff_t *)noexcept)noexcept;
#endif
