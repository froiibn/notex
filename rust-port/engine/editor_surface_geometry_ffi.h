#ifndef NOTEX_EDITOR_SURFACE_GEOMETRY_FFI_H
#define NOTEX_EDITOR_SURFACE_GEOMETRY_FFI_H
struct NotexSurfaceGeometryValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexSurfaceGeometryValue)==80);
extern "C" bool notex_editor_surface_geometry(void *,unsigned,const NotexSurfaceGeometryValue *,NotexSurfaceGeometryValue *,bool(*)(void *,unsigned,NotexSurfaceGeometryValue *)noexcept)noexcept;
#endif
