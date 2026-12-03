#ifndef NOTEX_WINDOWS_CURSOR_FFI
#define NOTEX_WINDOWS_CURSOR_FFI
#include <cstdint>
struct NotexCursorValue{intptr_t a,b;float x,y;};
extern "C" intptr_t notex_windows_platform_cursor(void*,bool(*)(void*,unsigned,NotexCursorValue*)noexcept,unsigned)noexcept;
extern "C" float notex_windows_cursor_scale(int)noexcept;
#endif
