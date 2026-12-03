#ifndef NOTEX_EDITOR_VISIBILITY_FFI_H
#define NOTEX_EDITOR_VISIBILITY_FFI_H
struct NotexVisibilityRequest{unsigned options;int xPolicy,xSlop,yPolicy,ySlop;unsigned reserved;};
struct NotexVisibilityValue{ptrdiff_t a=0,b=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexVisibilityRequest)==24&&sizeof(NotexVisibilityValue)==64);
extern "C" bool notex_editor_visibility(void *,const NotexVisibilityRequest *,NotexVisibilityValue *,bool(*)(void *,unsigned,NotexVisibilityValue *)noexcept)noexcept;
#endif
