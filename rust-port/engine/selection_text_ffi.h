#ifndef NOTEX_SELECTION_TEXT_FFI_H
#define NOTEX_SELECTION_TEXT_FFI_H
extern "C"{
struct NotexSelectionTextFlags{bool rectangular,lineCopy;int page,characterSet;};
void notex_selection_text_flags(bool,int,int,bool,bool,NotexSelectionTextFlags*)noexcept;
size_t notex_selection_text_terminated_length(size_t)noexcept;
void notex_selection_text_clean(unsigned char*,size_t)noexcept;
}
#endif
