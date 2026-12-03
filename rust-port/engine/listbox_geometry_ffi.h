#ifndef NOTEX_LISTBOX_GEOMETRY_FFI_H
#define NOTEX_LISTBOX_GEOMETRY_FFI_H
#include <cstddef>
#include <exception>
struct NotexListRect{double left,top,right,bottom;};
struct NotexListPoint{double x,y;};
struct NotexListGeometryFrame{NotexListRect rect;NotexListPoint point;};
using NotexListGeometryCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexListGeometryFrame*,ptrdiff_t*)noexcept;
extern "C" ptrdiff_t notex_listbox_geometry(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexListGeometryCallback,NotexListGeometryFrame*)noexcept;
extern "C" int notex_listbox_scale(float)noexcept;
#endif
