#ifndef NOTEX_LISTBOX_ITEMS_FFI_H
#define NOTEX_LISTBOX_ITEMS_FFI_H
#include <exception>
#include <cstddef>
#include <cstdint>
struct NotexListItem {const char*text;int image;};
struct NotexListItemsFrame {const char*text;char*words;int image;};
using NotexListItemsCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexListItemsFrame*,ptrdiff_t*)noexcept;
extern "C" void notex_listbox_items(void*,unsigned int,ptrdiff_t,ptrdiff_t,const char*,const char*,NotexListItemsCallback)noexcept;
extern "C" void notex_listbox_get(const NotexListItem*,size_t,size_t,const char*,NotexListItem*)noexcept;
extern "C" unsigned int notex_listbox_frame_style(unsigned int)noexcept;
#endif
