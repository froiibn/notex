#ifndef NOTEX_LISTBOX_WINDOW_FFI_H
#define NOTEX_LISTBOX_WINDOW_FFI_H
#include <cstddef>
#include <exception>
using NotexListWindowCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t*)noexcept;
extern "C" ptrdiff_t notex_listbox_window(void*,unsigned int,unsigned int,ptrdiff_t,ptrdiff_t,NotexListWindowCallback)noexcept;
#endif
