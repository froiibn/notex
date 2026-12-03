#ifndef NOTEX_MARKER_DRAWING_ABI
#define NOTEX_MARKER_DRAWING_ABI
#include <cstddef>
#include <cstdint>
struct NotexMarkerValue{intptr_t a,b;double x,y;double rect[4];double points[24];};
extern "C" bool notex_marker_drawing(void*,bool(*)(void*,unsigned,NotexMarkerValue*)noexcept,unsigned,size_t)noexcept;
#endif
