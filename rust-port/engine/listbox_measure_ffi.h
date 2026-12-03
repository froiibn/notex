#ifndef NOTEX_LISTBOX_MEASURE_FFI_H
#define NOTEX_LISTBOX_MEASURE_FFI_H
#include "notex_listbox_geometry_ffi.h"
struct NotexListMeasureFrame{NotexListRect rect;const char*text;double value;};
using NotexListMeasureCallback=bool(*)(void*,unsigned int,ptrdiff_t,NotexListMeasureFrame*,ptrdiff_t*)noexcept;
extern "C" void notex_listbox_measure(void*,NotexListMeasureCallback,NotexListMeasureFrame*)noexcept;
#endif
