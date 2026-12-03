#ifndef NOTEX_EDITOR_NAVIGATION_FFI_H
#define NOTEX_EDITOR_NAVIGATION_FFI_H
#include <cstddef>
struct NotexNavigationPosition{ptrdiff_t position,virtualSpace;};
struct NotexNavigationRange{NotexNavigationPosition caret,anchor;};
extern "C" {
using NotexEditorNavigationCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,NotexNavigationRange *,ptrdiff_t *) noexcept;
void notex_editor_navigation(void *,unsigned int,int,ptrdiff_t,NotexNavigationRange *,NotexEditorNavigationCallback) noexcept;
int notex_editor_move_message(unsigned int,int,bool) noexcept;
}
#endif
