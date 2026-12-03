#ifndef NOTEX_AUTOCOMPLETE_CONTROLLER_FFI_H
#define NOTEX_AUTOCOMPLETE_CONTROLLER_FFI_H
#include <cstddef>
#include <exception>
struct NotexCompletionFrame{const int*matrix;size_t count;};
struct NotexCompletionDefaults{unsigned char separator,typeSeparator;bool cancelAtStart,autoHide;float imageScale;int width,height,behaviour,ordering,options;};
using NotexCompletionCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexCompletionFrame*,ptrdiff_t*)noexcept;
using NotexCompletionItem=const char*(*)(void*,int)noexcept;
extern "C" void notex_autocomplete_controller(void*,unsigned int,ptrdiff_t,ptrdiff_t,const char*,NotexCompletionCallback,NotexCompletionItem)noexcept;
extern "C" void notex_autocomplete_defaults(NotexCompletionDefaults*)noexcept;
#endif
