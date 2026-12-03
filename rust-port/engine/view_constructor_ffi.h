#ifndef NOTEX_VIEW_CONSTRUCTOR_ABI
#define NOTEX_VIEW_CONSTRUCTOR_ABI
#include <cstdint>
#include <cstddef>
struct NotexViewCtorValue{int64_t values[16];double x;};
extern "C" size_t notex_view_constructor_size(unsigned)noexcept;
extern "C" int notex_view_constructor_next(size_t*,NotexViewCtorValue*)noexcept;
#endif
