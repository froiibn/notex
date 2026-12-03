#ifndef NOTEX_EDITOR_CARET_VIEW_FFI_H
#define NOTEX_EDITOR_CARET_VIEW_FFI_H
struct NotexCaretViewValue{ptrdiff_t a=0,b=0,c=0,d=0;double x=0,y=0;PRectangle rect{};};
static_assert(sizeof(NotexCaretViewValue)==80);
extern "C" bool notex_editor_caret_view(void *,unsigned,const NotexCaretViewValue *,NotexCaretViewValue *,bool(*)(void *,unsigned,NotexCaretViewValue *)noexcept)noexcept;
#endif
