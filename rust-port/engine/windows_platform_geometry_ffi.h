#include <cstdint>
struct NotexPlatformGeometryValue{double left,top,right,bottom;intptr_t a,b;};
using NotexPlatformGeometryNative=bool(*)(void*,unsigned int,NotexPlatformGeometryValue*)noexcept;
extern "C" void notex_windows_platform_geometry(void*,NotexPlatformGeometryNative,unsigned int,NotexPlatformGeometryValue*)noexcept;
