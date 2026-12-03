#ifndef NOTEX_LISTBOX_LIFECYCLE_FFI_H
#define NOTEX_LISTBOX_LIFECYCLE_FFI_H
#include "notex_listbox_geometry_ffi.h"
struct NotexListLifecycleFrame{NotexListRect rect;NotexListPoint point;int integer;bool flag;};
struct NotexListDefaults{int lineHeight,visibleRows;unsigned int averageWidth,maximumWidth,dpi,frameStyle;float deviceScale;};
using NotexListLifecycleCallback=bool(*)(void*,unsigned int,ptrdiff_t,NotexListLifecycleFrame*,ptrdiff_t*)noexcept;
extern "C" ptrdiff_t notex_listbox_lifecycle(void*,unsigned int,ptrdiff_t,NotexListLifecycleCallback,NotexListLifecycleFrame*)noexcept;
extern "C" void notex_listbox_defaults(NotexListDefaults*)noexcept;
#endif
