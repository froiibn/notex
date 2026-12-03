struct NotexEditorHeaderPair{ptrdiff_t a,b;int changed,reserved;};
extern "C" {
void notex_editor_wrap_pending(unsigned,ptrdiff_t,ptrdiff_t,ptrdiff_t,ptrdiff_t,NotexEditorHeaderPair *)noexcept;
void notex_editor_work_needed(bool,int,ptrdiff_t,int,ptrdiff_t,NotexEditorHeaderPair *)noexcept;
bool notex_editor_set_appearance(void *,bool(*)(void *,unsigned,bool *)noexcept)noexcept;
bool notex_editor_optional_fold(intptr_t,int *)noexcept;
bool notex_editor_scroll_equal(int,ptrdiff_t,int,ptrdiff_t)noexcept;
int notex_editor_scroll_or(int,int)noexcept;
void notex_editor_point_parameters(uintptr_t,intptr_t,int,double *)noexcept;
}
